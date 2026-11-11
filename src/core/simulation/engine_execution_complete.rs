// [LAYER: CORE]
// Provider-completion event handling included in the simulation engine loop.
{
                    let req = &requests[req_idx];
                    let request_strategy = tenant_strategies
                        .and_then(|strategies| strategies.get(&req.tenant_id).copied())
                        .unwrap_or(strategy);
                    resource_mgr.release_slot();
                    ops.provider_invocations += 1;
                    push_causal(&mut causal_trace, req, current_tick, CausalOperation::ProviderAttempt, OperationTreatment::Executed, 1, None, "Scheduled provider execution reached its completion event and is billed as an attempted invocation in this model.");

                    // Fault: Leader Disappearance (vanishes without completing or panicking cleanly)
                    if is_leader && fault_injector.should_leader_disappear() {
                        push_causal(&mut causal_trace, req, current_tick, CausalOperation::ProviderFailure, OperationTreatment::Executed, 1, None, "Leader disappeared before delivering a result; waiters are failed over.");
                        execs.failed_requests += 1;
                        resource_mgr.dequeue();
                        latencies.push(current_tick.saturating_sub(req.arrival_tick).max(100));
                        let _bypassed = single_flight.failover_leader(
                            &req.tenant_id,
                            &req.execution_identity,
                            &flight_id,
                        );
                        if let Some(waiters) = waiters_by_leader.remove(&flight_id) {
                            for w_idx in waiters {
                                let waiter = &requests[w_idx];
                                ops.single_flight_bypasses += 1;
                                push_causal(
                                    &mut causal_trace,
                                    waiter,
                                    current_tick,
                                    CausalOperation::SingleFlightBypass,
                                    OperationTreatment::Added,
                                    1,
                                    Some(format!("singleflight:{flight_id}")),
                                    "Leader disappearance released the waiter to independent execution.",
                                );
                                add_single_flight_wait_ticks(
                                    &mut ops,
                                    &requests[w_idx],
                                    current_tick,
                                );
                                execs.bypassed_requests += 1;
                                pending_executions.push_back((String::new(), w_idx, false));
                            }
                        }
                        dispatch_pending(
                            &mut pending_executions,
                            &requests,
                            &mut resource_mgr,
                            &mut event_queue,
                            &mut event_seq,
                            current_tick,
                        );
                        continue;
                    }

                    // Fault: Late Completion (response arrives after timeout/eviction)
                    if is_leader && fault_injector.should_late_completion() {
                        push_causal(
                            &mut causal_trace,
                            req,
                            current_tick,
                            CausalOperation::ProviderFailure,
                            OperationTreatment::Executed,
                            1,
                            None,
                            "Late completion was discarded after the modeled timeout window.",
                        );
                        execs.failed_requests += 1;
                        resource_mgr.dequeue();
                        latencies.push(current_tick.saturating_sub(req.arrival_tick).max(100));
                        let _ = single_flight.complete_leader(
                            &req.tenant_id,
                            &req.execution_identity,
                            &flight_id,
                            current_tick,
                        );
                        dispatch_pending(
                            &mut pending_executions,
                            &requests,
                            &mut resource_mgr,
                            &mut event_queue,
                            &mut event_seq,
                            current_tick,
                        );
                        continue;
                    }

                    if fault_injector.should_provider_timeout() {
                        push_causal(
                            &mut causal_trace,
                            req,
                            current_tick,
                            CausalOperation::ProviderFailure,
                            OperationTreatment::Executed,
                            1,
                            None,
                            "Provider timeout entered recovery or terminal-failure handling.",
                        );
                        if matches!(
                            strategy,
                            ExecutionStrategy::PredictiveEconomic
                                | ExecutionStrategy::PredictiveHysteresis
                        ) {
                            classifier.record_fault();
                        }
                        // Check if ambiguous execution can be reconciled via outbox/idempotency
                        if req.idempotency_key.is_some() {
                            ops.failure_recovery_operations += 1;
                        }
                        let can_reconcile =
                            req.idempotency_key.is_some() && fault_injector.should_reconcile();
                        if can_reconcile {
                            push_causal(&mut causal_trace, req, current_tick, CausalOperation::Recovery, OperationTreatment::Added, 1, None, "Idempotency reconciliation recovered an ambiguous provider result.");
                            // Reconciliation succeeded! Recovered from unknown state
                            execs.reconciliations += 1;
                            execs.recovered_requests += 1;
                            execs.succeeded_requests += 1;
                            resource_mgr.dequeue();
                            latencies.push(current_tick.saturating_sub(req.arrival_tick).max(100));

                            let joyride_enabled = decide_joyride(
                                request_strategy,
                                JoyRideDecisionUse::CacheAdmission,
                                req,
                                req_idx,
                                resource_mgr.snapshot().average_memory_bytes as f64
                                    / (resource_limits.max_memory_bytes as f64).max(1.0),
                                current_tick,
                                cost_model,
                                &mut classifier,
                                &mut hysteresis,
                                &mut decision_trace,
                                oracle_analysis.as_ref(),
                            );

                            if joyride_enabled
                                && !req.is_side_effecting
                                && !fault_injector.should_memory_exhaust()
                            {
                                ops.cache_admissions += 1;
                                let memory_before = joyride.current_memory_bytes();
                                let evictions_before = joyride.evictions;
                                joyride.admit(
                                    req,
                                    format!("Reconciled for {}", req.execution_identity),
                                    current_tick,
                                );
                                let retained =
                                    joyride.current_memory_bytes().saturating_sub(memory_before)
                                        as u64;
                                push_causal(&mut causal_trace, req, current_tick, CausalOperation::MemoryRetention, OperationTreatment::Added, retained, None, "Per-admission JoyRide memory allocation delta in bytes; memory-time remains a run-level integral.");
                                if joyride.evictions > evictions_before {
                                    push_causal(&mut causal_trace, req, current_tick, CausalOperation::CacheEviction, OperationTreatment::Added, joyride.evictions - evictions_before, None, "Cache admission evicted prior entries to stay within bounded capacity.");
                                }
                            }

                            if is_leader {
                                if matches!(
                                    strategy,
                                    ExecutionStrategy::PredictiveEconomic
                                        | ExecutionStrategy::PredictiveHysteresis
                                ) {
                                    classifier.release_flight(&req.execution_identity);
                                }
                                let _waiters = single_flight.complete_leader(
                                    &req.tenant_id,
                                    &req.execution_identity,
                                    &flight_id,
                                    current_tick,
                                );
                                if let Some(waiters) = waiters_by_leader.remove(&flight_id) {
                                    for w_idx in waiters {
                                        let w_req = &requests[w_idx];
                                        add_single_flight_wait_ticks(&mut ops, w_req, current_tick);
                                        ops.gross_operations_avoided += 1;
                                        ops.single_flight_duplicate_leaders_avoided += 1;
                                        push_causal(&mut causal_trace, w_req, current_tick, CausalOperation::ProviderAvoided, OperationTreatment::Eliminated, 1, Some(format!("singleflight:{flight_id}")), "This waiter avoided one duplicate provider attempt because the reconciled leader result was shared.");
                                        execs.succeeded_requests += 1;
                                        resource_mgr.dequeue();
                                        latencies.push(
                                            current_tick.saturating_sub(w_req.arrival_tick).max(1),
                                        );
                                    }
                                }
                            }
                        } else {
                            // Terminal failure: provider timeout cannot be reconciled
                            execs.failed_requests += 1;
                            resource_mgr.dequeue();
                            latencies.push(current_tick.saturating_sub(req.arrival_tick).max(100));

                            if is_leader {
                                if matches!(
                                    strategy,
                                    ExecutionStrategy::PredictiveEconomic
                                        | ExecutionStrategy::PredictiveHysteresis
                                ) {
                                    classifier.release_flight(&req.execution_identity);
                                }
                                let _bypassed = single_flight.failover_leader(
                                    &req.tenant_id,
                                    &req.execution_identity,
                                    &flight_id,
                                );
                                if let Some(waiters) = waiters_by_leader.remove(&flight_id) {
                                    for w_idx in waiters {
                                        let w_req = &requests[w_idx];
                                        add_single_flight_wait_ticks(&mut ops, w_req, current_tick);
                                        execs.failed_requests += 1;
                                        resource_mgr.dequeue();
                                        latencies.push(
                                            current_tick
                                                .saturating_sub(w_req.arrival_tick)
                                                .max(100),
                                        );
                                    }
                                }
                            }
                        }

                        dispatch_pending(
                            &mut pending_executions,
                            &requests,
                            &mut resource_mgr,
                            &mut event_queue,
                            &mut event_seq,
                            current_tick,
                        );
                        continue;
                    }

                    // Successful provider invocation
                    push_causal(
                        &mut causal_trace,
                        req,
                        current_tick,
                        CausalOperation::ProviderSuccess,
                        OperationTreatment::Executed,
                        1,
                        None,
                        "Provider returned successfully for this logical request.",
                    );
                    execs.direct_executed_requests += 1;
                    execs.succeeded_requests += 1;
                    ops.network_egress_bytes += 1024;
                    push_causal(
                        &mut causal_trace,
                        req,
                        current_tick,
                        CausalOperation::NetworkEgress,
                        OperationTreatment::Executed,
                        1024,
                        None,
                        "Synthetic provider response crossed the modeled egress boundary.",
                    );
                    let cpu_units = (5 + (req.expected_tokens as u64 / 20)).max(1);
                    resource_mgr.record_cpu_units(cpu_units);
                    push_causal(&mut causal_trace, req, current_tick, CausalOperation::CpuConsumption, OperationTreatment::Executed, cpu_units, None, "Synthetic inference CPU units recorded for the successful provider response.");
                    resource_mgr.dequeue();
                    let exec_latency = current_tick.saturating_sub(req.arrival_tick).max(1);
                    latencies.push(exec_latency);

                    let cas_enabled = match request_strategy {
                        strategy if strategy.fixed_cas() => true,
                        ExecutionStrategy::AdaptiveGalx => {
                            let decision = AdaptiveDecisionEngine::decide_cas_usage(
                                req.payload_bytes,
                                cost_model,
                            );
                            record_heuristic_decision(
                                &mut classifier,
                                &mut decision_trace,
                                OptimizationMechanism::CasDeduplication,
                                decision.allow,
                                decision.reason,
                                cost_model,
                            );
                            decision.allow
                        }
                        ExecutionStrategy::PredictiveEconomic => {
                            let features = classifier.extract_features();
                            let pred = track_prediction(
                                &mut classifier,
                                &mut decision_trace,
                                EconomicPredictor::predict_cas(
                                    req.payload_bytes,
                                    &features,
                                    cost_model,
                                ),
                            );
                            pred.decision != OptimizationAdmissionDecision::Disabled
                        }
                        ExecutionStrategy::PredictiveHysteresis => {
                            let features = classifier.extract_features();
                            let pred = track_prediction(
                                &mut classifier,
                                &mut decision_trace,
                                EconomicPredictor::predict_cas(
                                    req.payload_bytes,
                                    &features,
                                    cost_model,
                                ),
                            );
                            let filtered = hysteresis.filter_admission(
                                "cas",
                                pred.decision,
                                pred.expected_net_value,
                                pred.confidence,
                                current_tick,
                                req_idx,
                            );
                            record_hysteresis_outcome(&mut decision_trace, &pred, filtered);
                            filtered != OptimizationAdmissionDecision::Disabled
                        }
                        ExecutionStrategy::OracleUpperBound => oracle_analysis
                            .as_ref()
                            .map(|a| a.duplicate_payloads.contains(&req_idx))
                            .unwrap_or(false),
                        _ => false,
                    };

                    let payload_bytes = req.prompt.as_bytes();
                    if cas_enabled {
                        ops.hashing_operations += 1;
                        ops.serialization_operations += 1;
                        ops.bytes_hashed += payload_bytes.len() as u64;
                        ops.bytes_serialized += payload_bytes.len() as u64;
                        push_causal(
                            &mut causal_trace,
                            req,
                            current_tick,
                            CausalOperation::Serialization,
                            OperationTreatment::Added,
                            payload_bytes.len() as u64,
                            None,
                            "CAS path serialized the payload before content hashing.",
                        );
                        push_causal(&mut causal_trace, req, current_tick, CausalOperation::ContentHash, OperationTreatment::Added, payload_bytes.len() as u64, None, "CAS path hashed payload bytes; CPU and memory costs remain included in aggregate accounting.");
                        let hash_cpu = ((payload_bytes.len() as u64 + 1023) / 1024).max(1);
                        resource_mgr.record_cpu_units(hash_cpu);
                        let writes_before = cas.storage_writes;
                        cas.store_cas(&req.tenant_id, payload_bytes, current_tick);
                        let cas_dedup = cas.storage_writes == writes_before;
                        if cas_dedup {
                            push_causal(
                                &mut causal_trace,
                                req,
                                current_tick,
                                CausalOperation::CasReferenceUpdate,
                                OperationTreatment::Added,
                                1,
                                None,
                                "CAS deduplication added a tenant-scoped reference to the existing blob.",
                            );
                        }
                        push_causal(
                            &mut causal_trace,
                            req,
                            current_tick,
                            if cas_dedup {
                                CausalOperation::CasDeduplication
                            } else {
                                CausalOperation::CasWrite
                            },
                            if cas_dedup {
                                OperationTreatment::Eliminated
                            } else {
                                OperationTreatment::Executed
                            },
                            payload_bytes.len() as u64,
                            None,
                            if cas_dedup {
                                "Tenant-scoped content already existed; object write avoided with a reference update."
                            } else {
                                "First tenant-scoped content occurrence persisted as an object."
                            },
                        );
                        resource_mgr.allocate_storage(payload_bytes.len() as u64);
                    } else {
                        cas.store_ordinary(&req.tenant_id, payload_bytes);
                        resource_mgr.allocate_storage(payload_bytes.len() as u64);
                        push_causal(
                            &mut causal_trace,
                            req,
                            current_tick,
                            CausalOperation::CasWrite,
                            OperationTreatment::Executed,
                            payload_bytes.len() as u64,
                            None,
                            "Ordinary object write occurred without CAS deduplication.",
                        );
                    }

                    if !fault_injector.should_storage_fail() {
                        let write_payload = format!("result_manifest_{}", req.request_id);
                        if buffering_admissions.remove(&req_idx).unwrap_or(false) {
                            let writes_before = buffering.total_operations_deferred;
                            let coalesced_before = buffering.writes_coalesced;
                            let flushes_before = buffering.flushes_performed;
                            let buffer_memory_before = buffering.current_memory_bytes();
                            buffering.write(
                                &req.tenant_id,
                                &req.execution_identity,
                                write_payload,
                                current_tick,
                            );
                            let coalesced = buffering.writes_coalesced > coalesced_before;
                            let deferred = buffering.total_operations_deferred > writes_before;
                            let retained_bytes = buffering
                                .current_memory_bytes()
                                .saturating_sub(buffer_memory_before)
                                as u64;
                            if retained_bytes > 0 {
                                push_causal(&mut causal_trace, req, current_tick, CausalOperation::MemoryRetention, OperationTreatment::Added, retained_bytes, None, "Per-write buffered-memory allocation delta in bytes; memory-time remains a run-level integral.");
                            }
                            pending_buffered_requests.insert(
                                (req.tenant_id.clone(), req.execution_identity.clone()),
                                req_idx,
                            );
                            push_causal(
                                &mut causal_trace,
                                req,
                                current_tick,
                                if coalesced {
                                    CausalOperation::WriteCoalesced
                                } else if deferred {
                                    CausalOperation::WriteDeferred
                                } else {
                                    CausalOperation::DatabaseWrite
                                },
                                if coalesced {
                                    OperationTreatment::Consolidated
                                } else if deferred {
                                    OperationTreatment::Deferred
                                } else {
                                    OperationTreatment::Executed
                                },
                                1,
                                None,
                                if coalesced {
                                    "A prior pending write for this tenant/key was replaced; the durable value is coalesced."
                                } else if deferred {
                                    "Persistence is delayed until the buffer flush; this is deferred, not eliminated."
                                } else {
                                    "Buffering path persisted immediately under capacity or flush policy."
                                },
                            );
                            if buffering.flushes_performed > flushes_before {
                                for (_, flushed_idx) in pending_buffered_requests.drain() {
                                    let flushed = &requests[flushed_idx];
                                    push_causal(&mut causal_trace, flushed, current_tick, CausalOperation::WriteFlush, OperationTreatment::Consolidated, 1, None, "This request's latest buffered value was persisted as part of a shared database batch.");
                                }
                            }
                        } else {
                            buffering.write_direct();
                            push_causal(
                                &mut causal_trace,
                                req,
                                current_tick,
                                CausalOperation::DatabaseWrite,
                                OperationTreatment::Executed,
                                1,
                                None,
                                "Result metadata was written through the direct persistence path.",
                            );
                        }
                        sync_memory_footprint(
                            &mut resource_mgr,
                            &mut accounted_buffer_bytes,
                            buffering.current_memory_bytes() as u64,
                        );
                    }

                    let joyride_admission_enabled = decide_joyride(
                        request_strategy,
                        JoyRideDecisionUse::CacheAdmission,
                        req,
                        req_idx,
                        resource_mgr.snapshot().average_memory_bytes as f64
                            / (resource_limits.max_memory_bytes as f64).max(1.0),
                        current_tick,
                        cost_model,
                        &mut classifier,
                        &mut hysteresis,
                        &mut decision_trace,
                        oracle_analysis.as_ref(),
                    );

                    if joyride_admission_enabled
                        && !req.is_side_effecting
                        && !fault_injector.should_memory_exhaust()
                    {
                        ops.cache_admissions += 1;
                        push_causal(&mut causal_trace, req, current_tick, CausalOperation::CacheAdmission, OperationTreatment::Added, 1, None, "Successful non-side-effecting result entered the cache under the selected admission policy.");
                        let memory_before = joyride.current_memory_bytes();
                        let evictions_before = joyride.evictions;
                        joyride.admit(
                            req,
                            format!("Result for {}", req.execution_identity),
                            current_tick,
                        );
                        let retained =
                            joyride.current_memory_bytes().saturating_sub(memory_before) as u64;
                        push_causal(&mut causal_trace, req, current_tick, CausalOperation::MemoryRetention, OperationTreatment::Added, retained, None, "Per-admission JoyRide memory allocation delta in bytes; memory-time remains a run-level integral.");
                        if joyride.evictions > evictions_before {
                            push_causal(&mut causal_trace, req, current_tick, CausalOperation::CacheEviction, OperationTreatment::Added, joyride.evictions - evictions_before, None, "Cache admission evicted prior entries to stay within bounded capacity.");
                        }
                        sync_memory_footprint(
                            &mut resource_mgr,
                            &mut accounted_joyride_bytes,
                            joyride.current_memory_bytes() as u64,
                        );
                    }

                    // Leader completion & waiter awakening
                    if is_leader {
                        if fault_injector.should_leader_panic() {
                            let _bypassed = single_flight.failover_leader(
                                &req.tenant_id,
                                &req.execution_identity,
                                &flight_id,
                            );
                            if let Some(waiters) = waiters_by_leader.remove(&flight_id) {
                                for w_idx in waiters {
                                    let waiter = &requests[w_idx];
                                    ops.single_flight_bypasses += 1;
                                    push_causal(
                                        &mut causal_trace,
                                        waiter,
                                        current_tick,
                                        CausalOperation::SingleFlightBypass,
                                        OperationTreatment::Added,
                                        1,
                                        Some(format!("singleflight:{flight_id}")),
                                        "A leader panic released the waiter to independent execution.",
                                    );
                                    add_single_flight_wait_ticks(
                                        &mut ops,
                                        &requests[w_idx],
                                        current_tick,
                                    );
                                    execs.bypassed_requests += 1;
                                    pending_executions.push_back((String::new(), w_idx, false));
                                }
                            }
                        } else {
                            let _waiters = single_flight.complete_leader(
                                &req.tenant_id,
                                &req.execution_identity,
                                &flight_id,
                                current_tick,
                            );
                            if let Some(waiters) = waiters_by_leader.remove(&flight_id) {
                                for w_idx in waiters {
                                    let w_req = &requests[w_idx];
                                    add_single_flight_wait_ticks(&mut ops, w_req, current_tick);
                                    ops.gross_operations_avoided += 1;
                                    ops.single_flight_duplicate_leaders_avoided += 1;
                                    push_causal(&mut causal_trace, w_req, current_tick, CausalOperation::ProviderAvoided, OperationTreatment::Eliminated, 1, Some(format!("singleflight:{flight_id}")), "This waiter avoided one duplicate provider attempt because the successful leader result was shared.");
                                    execs.succeeded_requests += 1;
                                    ops.network_egress_bytes += 512;
                                    resource_mgr.dequeue();
                                    let waiter_latency =
                                        current_tick.saturating_sub(w_req.arrival_tick).max(1);
                                    latencies.push(waiter_latency);
                                }
                            }
                        }
                    }

                    // Try dispatching pending executions to newly freed slot
                    dispatch_pending(
                        &mut pending_executions,
                        &requests,
                        &mut resource_mgr,
                        &mut event_queue,
                        &mut event_seq,
                        current_tick,
                    );
}
