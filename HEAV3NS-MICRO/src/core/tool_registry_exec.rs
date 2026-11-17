// [LAYER: CORE]
use super::*;

impl ToolRegistry {
    pub async fn execute_batch(
        &self,
        calls: &[ScheduledToolCall],
        cwd: &Path,
        authority: ExecutionAuthorityLevel,
        cancel_token: Option<&CancellationToken>,
    ) -> Vec<ToolExecutionRecord> {
        let waves = self.partition_waves(calls, cwd);
        let mut results = Vec::with_capacity(calls.len());
        let mut cancelled = false;
        for wave in waves {
            if cancelled || cancel_token.map(|t| t.is_cancelled()).unwrap_or(false) {
                cancelled = true;
                let now = Instant::now();
                for call in &wave {
                    results.push(Self::failed_record(
                        call,
                        call.args.clone(),
                        "Tool execution cancelled by user before dispatch".to_string(),
                        None,
                        now,
                    ));
                }
                continue;
            }
            if wave.len() == 1 {
                results.push(
                    self.execute_single(&wave[0], cwd, authority, cancel_token)
                        .await,
                );
            } else {
                let futs = wave
                    .iter()
                    .map(|call| self.execute_single(call, cwd, authority, cancel_token));
                results.extend(join_all(futs).await);
            }
        }
        results
    }

    pub async fn execute_single(
        &self,
        call: &ScheduledToolCall,
        cwd: &Path,
        authority: ExecutionAuthorityLevel,
        cancel_token: Option<&CancellationToken>,
    ) -> ToolExecutionRecord {
        let started = Instant::now();
        let canonical = canonical_tool_name(&call.name);
        let Some(spec) = self.get_spec(canonical) else {
            let err_msg = format!("Tool '{}' not found in registry", call.name);
            return Self::failed_record(call, call.args.clone(), err_msg, None, started);
        };
        self.unlock_tool_by_name(spec.name);

        let (prepared_args, validation) =
            self.parser.prepare_arguments(&call.args, &spec.parameters);
        let prepared_val = Value::Object(prepared_args.clone());
        if !validation.valid {
            let err_msg = format!(
                "Tool '{}' argument schema validation failed: {}",
                canonical,
                validation.errors.join("; ")
            );
            return ToolExecutionRecord {
                name: call.name.clone(),
                call_id: Some(call.id.clone()),
                args: Some(prepared_val),
                output: json!({ "error": err_msg, "suggestions": validation.suggestions }),
                success: false,
                denied: None,
                output_limited: None,
                error: Some(err_msg),
                duration_ms: started.elapsed().as_millis() as u64,
            };
        }

        // Monotonic 9-layer authorization reducer (`ExecutionPosture` + `RepoLaw` + Credential Guard + Session Allowlist)
        let posture = self.effective_posture_for(authority);
        if canonical != "execute_tools" {
            let eval = {
                let law = lock_unpoison(&self.constitution).clone();
                let allowed = lock_unpoison(&self.session_allowlist).clone();
                evaluate_tool_posture(
                    posture,
                    canonical,
                    &prepared_val,
                    spec.is_mutating,
                    law.as_ref(),
                    &allowed,
                )
            };
            match eval.verdict {
                AuthorizationVerdict::Deny => {
                    return Self::failed_record(
                        call,
                        prepared_val,
                        eval.reason,
                        Some(true),
                        started,
                    );
                }
                AuthorizationVerdict::AskUser => {
                    let gate = lock_unpoison(&self.approval_gate).clone();
                    let choice = if let Some(cb) = gate {
                        cb(canonical, &eval.reason, &eval.session_rule_key)
                    } else {
                        UserApprovalChoice::Deny
                    };
                    match choice {
                        UserApprovalChoice::AllowOnce => {
                            lock_unpoison(&self.turn_approvals)
                                .push(format!("{canonical}: allow_once ({})", eval.layer));
                        }
                        UserApprovalChoice::AllowSession => {
                            let mut allow = lock_unpoison(&self.session_allowlist);
                            if !allow.contains(&eval.session_rule_key) {
                                allow.push(eval.session_rule_key.clone());
                            }
                            lock_unpoison(&self.turn_approvals).push(format!(
                                "{canonical}: allow_session ({})",
                                eval.session_rule_key
                            ));
                        }
                        UserApprovalChoice::Deny => {
                            let msg = format!(
                                "Approval required ({}) — denied: {}",
                                posture.display_label(),
                                eval.reason
                            );
                            return Self::failed_record(
                                call,
                                prepared_val,
                                msg,
                                Some(true),
                                started,
                            );
                        }
                    }
                }
                AuthorizationVerdict::Allow => {}
            }
        }

        // Read-Before-Write & External Staleness Guard (`FileReadTracker`)
        if let Some(p_str) = prepared_args
            .get("path")
            .or_else(|| prepared_args.get("source"))
            .and_then(Value::as_str)
        {
            let resolved = resolve_workspace_path(cwd, p_str);
            if let Err(stale_err) = lock_unpoison(&self.read_tracker)
                .verify_before_mutation(canonical, &resolved, posture)
            {
                return Self::failed_record(call, prepared_val, stale_err, None, started);
            }
        }
        if canonical == "move_file" {
            if let Some(dst_str) = prepared_args.get("target").and_then(Value::as_str) {
                let resolved = resolve_workspace_path(cwd, dst_str);
                if let Err(stale_err) = lock_unpoison(&self.read_tracker)
                    .verify_before_mutation(canonical, &resolved, posture)
                {
                    return Self::failed_record(call, prepared_val, stale_err, None, started);
                }
            }
        }
        if canonical == "apply_unified_diff" {
            if let Some(diff_text) = prepared_args
                .get("diff")
                .or_else(|| prepared_args.get("patch"))
                .and_then(Value::as_str)
            {
                for op in crate::plumbing::fuzzy_patch::DeterministicPatchEngine::parse(diff_text) {
                    let resolved = resolve_workspace_path(cwd, &op.file_path);
                    if let Err(stale_err) = lock_unpoison(&self.read_tracker)
                        .verify_before_mutation(canonical, &resolved, posture)
                    {
                        return Self::failed_record(call, prepared_val, stale_err, None, started);
                    }
                }
            }
        }

        let soft_loop = authority.is_autonomous() || !spec.is_mutating;
        if let Ok(mut lb) = self.loop_breaker.lock() {
            if let Err(loop_err) = lb.record_and_check(canonical, &prepared_args, soft_loop) {
                return Self::failed_record(call, prepared_val, loop_err, None, started);
            }
        }

        let cacheable = !spec.is_mutating && ToolExecutionCache::is_cacheable(canonical);
        let cache_key = if cacheable {
            let key = ToolExecutionCache::compute_key(canonical, &prepared_args, cwd);
            if let Ok(mut c) = self.cache.lock() {
                if let Some(cached_val) = c.lookup(&key) {
                    let disk_stale = canonical == "view_file"
                        && prepared_args
                            .get("path")
                            .and_then(Value::as_str)
                            .is_some_and(|p_str| {
                                let resolved = crate::core::tool_governor::normalize_tracker_key(
                                    &resolve_workspace_path(cwd, p_str),
                                );
                                if !lock_unpoison(&self.read_tracker).is_disk_fresh(&resolved) {
                                    c.invalidate_paths(&[resolved]);
                                    true
                                } else {
                                    false
                                }
                            });
                    if !disk_stale {
                        return ToolExecutionRecord {
                            name: call.name.clone(),
                            call_id: Some(call.id.clone()),
                            args: Some(prepared_val),
                            output: cached_val,
                            success: true,
                            denied: None,
                            output_limited: None,
                            error: None,
                            duration_ms: started.elapsed().as_millis() as u64,
                        };
                    }
                }
            }
            Some(key)
        } else {
            None
        };

        let target_resources =
            self.extract_target_resources_from_map(canonical, &prepared_args, cwd);

        match self
            .dispatch_builtin(
                canonical,
                &prepared_args,
                cwd,
                authority,
                posture,
                cancel_token,
            )
            .await
        {
            Ok((val, denied)) => {
                if spec.is_mutating {
                    if let Ok(mut c) = self.cache.lock() {
                        c.invalidate_paths(&target_resources);
                    }
                    if !denied {
                        let mut rt = lock_unpoison(&self.read_tracker);
                        if canonical == "delete_file" {
                            for p in &target_resources {
                                rt.remove_path(p);
                            }
                        } else if canonical == "move_file" {
                            if let Some(src_str) =
                                prepared_args.get("source").and_then(Value::as_str)
                            {
                                rt.remove_path(&resolve_workspace_path(cwd, src_str));
                            }
                            if let Some(dst_str) =
                                prepared_args.get("target").and_then(Value::as_str)
                            {
                                rt.record_disk_file(&resolve_workspace_path(cwd, dst_str), true);
                            }
                        } else if matches!(
                            canonical,
                            "write_file"
                                | "replace_file_content"
                                | "multi_replace_file_content"
                                | "edit_file_anchored"
                                | "apply_unified_diff"
                        ) {
                            for p in &target_resources {
                                if p.exists() {
                                    rt.record_disk_file(p, true);
                                } else {
                                    rt.remove_path(p);
                                }
                            }
                        }
                    }
                } else {
                    if canonical == "view_file" && !denied {
                        let full = prepared_args.get("startLine").is_none()
                            && prepared_args.get("endLine").is_none()
                            && prepared_args.get("contentOffset").is_none();
                        for p in &target_resources {
                            lock_unpoison(&self.read_tracker).record_disk_file(p, full);
                        }
                    }
                    if let Some(key) = cache_key {
                        if let Ok(mut c) = self.cache.lock() {
                            c.store(key, target_resources, val.clone());
                        }
                    }
                }
                let tool_ok =
                    !denied && val.get("success").and_then(Value::as_bool).unwrap_or(true);
                ToolExecutionRecord {
                    name: call.name.clone(),
                    call_id: Some(call.id.clone()),
                    args: Some(prepared_val),
                    output: val,
                    success: tool_ok,
                    denied: if denied { Some(true) } else { None },
                    output_limited: None,
                    error: if denied {
                        Some("Permission denied for this operation".to_string())
                    } else {
                        None
                    },
                    duration_ms: started.elapsed().as_millis() as u64,
                }
            }
            Err(err_msg) => Self::failed_record(call, prepared_val, err_msg, None, started),
        }
    }

    fn failed_record(
        call: &ScheduledToolCall,
        args: Value,
        err_msg: String,
        denied: Option<bool>,
        started: Instant,
    ) -> ToolExecutionRecord {
        ToolExecutionRecord {
            name: call.name.clone(),
            call_id: Some(call.id.clone()),
            args: Some(args),
            output: json!({ "error": err_msg }),
            success: false,
            denied,
            output_limited: None,
            error: Some(err_msg),
            duration_ms: started.elapsed().as_millis() as u64,
        }
    }

    async fn dispatch_builtin(
        &self,
        canonical: &str,
        args: &Map<String, Value>,
        cwd: &Path,
        authority: ExecutionAuthorityLevel,
        posture: ExecutionPosture,
        cancel_token: Option<&CancellationToken>,
    ) -> Result<(Value, bool), String> {
        match canonical {
            "tool_search" => {
                let query = args.get("query").and_then(Value::as_str).unwrap_or("");
                let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(4) as usize;
                let forbid = self.forbid_swarm.load(std::sync::atomic::Ordering::Relaxed);
                Ok((self.search_and_unlock_tools(query, limit, forbid), false))
            }
            "execute_tools" => {
                let calls = args.get("calls").ok_or("Missing 'calls' array")?;
                let stop_on_error = args
                    .get("stopOnError")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                self.execute_declarative_batch(calls, stop_on_error, cwd, authority, cancel_token)
                    .await
            }
            "get_workspace_diff" => {
                let turn_id = args.get("turnId").and_then(|v| v.as_str());
                let report = self
                    .journal
                    .lock()
                    .map_err(|_| "Journal lock poisoned")?
                    .generate_session_diff(cwd, turn_id);
                Ok((report, false))
            }
            "run_command" => {
                if self.forbid_shell.load(std::sync::atomic::Ordering::Relaxed) {
                    return Err(
                        "Shell execution ('run_command') is disabled in multi-tenant agent mode"
                            .to_string(),
                    );
                }
                let cmd_str = args
                    .get("command")
                    .and_then(|v| v.as_str())
                    .ok_or("Missing 'command'")?;
                SafetyPolicy::check_command(cmd_str)?;
                let advisory = SafetyPolicy::detect_heredoc_file_redirection(cmd_str)
                    .or_else(|| SafetyPolicy::detect_terminal_file_read(cmd_str));
                let cmd_cwd = args
                    .get("cwd")
                    .and_then(|v| v.as_str())
                    .map(|s| resolve_workspace_path(cwd, s))
                    .unwrap_or_else(|| cwd.to_path_buf());
                let (Ok(cr), Ok(cc)) = (cwd.canonicalize(), cmd_cwd.canonicalize()) else {
                    return Err(format!("Invalid cwd '{}'", cmd_cwd.display()));
                };
                if !cc.starts_with(&cr) {
                    return Err(format!(
                        "Command cwd '{}' escapes workspace root",
                        cmd_cwd.display()
                    ));
                }
                let timeout_ms = args
                    .get("timeoutMs")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(30_000)
                    .clamp(100, 300_000);
                let (mut out, denied) = execute_shell_command_sandboxed(
                    cmd_str,
                    &cmd_cwd,
                    timeout_ms,
                    posture.sandbox_mode(),
                    cancel_token,
                )
                .await?;
                if let (Some(adv), Some(obj)) = (advisory, out.as_object_mut()) {
                    obj.insert("shellGuardAdvisory".to_string(), Value::String(adv));
                }
                Ok((out, denied))
            }
            "rollback_last_mutation" => {
                let all_turn = args
                    .get("allInCurrentTurn")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let mut journal = self.journal.lock().map_err(|_| "Journal lock poisoned")?;
                let res = if all_turn {
                    journal.rollback_turn(None)
                } else {
                    journal.rollback_last()
                };
                if let Ok(mut c) = self.cache.lock() {
                    c.clear();
                }
                if let Ok(mut rt) = self.read_tracker.lock() {
                    rt.reset_stamps();
                }
                Ok((serde_json::to_value(res).unwrap_or(Value::Null), false))
            }
            "save_memory" => {
                let key = args
                    .get("key")
                    .and_then(|v| v.as_str())
                    .ok_or("Missing 'key'")?;
                let value = args
                    .get("value")
                    .and_then(|v| v.as_str())
                    .ok_or("Missing 'value'")?;
                let category = args
                    .get("category")
                    .and_then(|v| v.as_str())
                    .unwrap_or("fact");
                let mut threats = SafetyPolicy::scan_for_threats(value, "all");
                threats.extend(SafetyPolicy::scan_for_threats(key, "all"));
                threats.extend(SafetyPolicy::scan_for_threats(category, "all"));
                if !threats.is_empty() {
                    return Err(format!(
                        "Blocked memory write containing security threats: {:?}",
                        threats
                    ));
                }
                let mut mem = self
                    .memory_store
                    .lock()
                    .map_err(|_| "Memory lock poisoned")?;
                let entry = mem.save_memory(key, value, category);
                Ok((json!({ "success": true, "entry": entry }), false))
            }
            "search_memory" => {
                let query = args.get("query").and_then(|v| v.as_str()).unwrap_or("");
                let mem = self
                    .memory_store
                    .lock()
                    .map_err(|_| "Memory lock poisoned")?;
                let results = mem.search_memories(query);
                Ok((
                    json!({ "count": results.len(), "memories": results }),
                    false,
                ))
            }
            "retrieve_spill_content" => {
                let spill_id = args
                    .get("spillId")
                    .and_then(|v| v.as_str())
                    .ok_or("Missing 'spillId'")?;
                let start_line =
                    args.get("startLine").and_then(|v| v.as_u64()).unwrap_or(1) as usize;
                let end_line = args
                    .get("endLine")
                    .and_then(|v| v.as_u64())
                    .map(|v| v as usize);
                let gov = self.governor.lock().map_err(|_| "Governor lock poisoned")?;
                match gov.retrieve_spill(spill_id, start_line, end_line) {
                    Some(v) => Ok((v, false)),
                    None => Err(format!("Spill ID '{spill_id}' not found or expired")),
                }
            }
            "computer_use" => self.dispatch_computer_use_tool(args),
            "browser_use" => {
                let val_args = Value::Object(args.clone());
                let mut disp = self
                    .display_state
                    .lock()
                    .map_err(|_| "Display lock poisoned")?;
                Ok((disp.execute_browser_action(&val_args)?, false))
            }
            "spatial_interact" => self.dispatch_spatial_tool(args),
            "vision_inspect" => {
                let action = args
                    .get("action")
                    .and_then(|v| v.as_str())
                    .unwrap_or("inspect");
                let w = args.get("width").and_then(|v| v.as_u64()).unwrap_or(800) as u32;
                let h = args.get("height").and_then(|v| v.as_u64()).unwrap_or(600) as u32;
                match action {
                    "generate_svg" => {
                        let title = args
                            .get("title")
                            .and_then(|v| v.as_str())
                            .unwrap_or("HEAV3NS-MICRO");
                        let svg = generate_synthetic_svg(w, h, title);
                        let meta = decode_image_metadata(svg.as_bytes())?;
                        Ok((json!({ "svg": svg, "metadata": meta }), false))
                    }
                    "generate_bmp" => {
                        let bmp = generate_synthetic_bmp(w, h, 15, 23, 42);
                        let meta = decode_image_metadata(&bmp)?;
                        Ok((json!({ "byteLength": bmp.len(), "metadata": meta }), false))
                    }
                    _ => {
                        let path = args
                            .get("path")
                            .and_then(|v| v.as_str())
                            .ok_or("Missing 'path' for vision_inspect")?;
                        Ok((SkillsIngestor::inspect_workspace_image(cwd, path)?, false))
                    }
                }
            }
            "skill_forge" => self.dispatch_skill_forge_tool(args, cwd),
            "engage_swarm" => {
                let objective = args
                    .get("objective")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Execute complex objective");
                let strategy = args.get("strategy").and_then(|v| v.as_str());
                let max_spec = args
                    .get("maxSpecialists")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(5) as usize;
                Ok((
                    classify_task_for_legion(objective, &[], strategy, max_spec),
                    false,
                ))
            }
            other => {
                let on_multi = tokio::runtime::Handle::try_current()
                    .map(|h| h.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread)
                    .unwrap_or(false);
                let res = if on_multi {
                    tokio::task::block_in_place(|| {
                        dispatch_fs_tool(other, args, cwd, &self.journal)
                    })?
                } else {
                    dispatch_fs_tool(other, args, cwd, &self.journal)?
                };
                if other == "batch_replace_regex"
                    && !args
                        .get("dryRun")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false)
                {
                    if let Ok(mut c) = self.cache.lock() {
                        c.clear();
                    }
                    if let Ok(mut rt) = self.read_tracker.lock() {
                        rt.reset_stamps();
                    }
                }
                Ok(res)
            }
        }
    }
}
