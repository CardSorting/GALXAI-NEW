// [LAYER: INFRASTRUCTURE]
use super::*;

impl ILlmProvider for HttpProvider {
    fn provider_name(&self) -> &str {
        &self.name
    }

    fn complete<'a>(
        &'a self,
        req: ProviderRequest,
        cancel: Option<CancellationToken>,
    ) -> BoxFuture<'a, Result<ProviderResponse, ProviderError>> {
        Box::pin(async move {
            if cancel.as_ref().map(|t| t.is_cancelled()).unwrap_or(false) {
                return Err(ProviderError::Cancelled);
            }
            if let Some(retired_msg) = retired_provider_remediation(&self.name) {
                return Err(ProviderError::HttpStatus {
                    status: 400,
                    body: retired_msg.to_string(),
                    retryable: false,
                    retry_after_ms: None,
                });
            }
            let canon_provider = canonicalize_provider_id(&self.name);
            if canon_provider == "opencode-go" && opencode_go_model_id(&req.model).is_none() {
                return Err(ProviderError::HttpStatus {
                    status: 400,
                    body: format!(
                        "Model '{}' is not in OpenCode Go's supported roster; check `heav3ns-micro providers` or select a documented OpenCode Go model.",
                        req.model
                    ),
                    retryable: false,
                    retry_after_ms: None,
                });
            }
            let has_key = self
                .api_key
                .as_deref()
                .is_some_and(|k| !k.trim().is_empty());
            if has_key && is_non_loopback_cleartext_http(&self.endpoint) {
                return Err(ProviderError::HttpStatus {
                    status: 400,
                    body: format!("Refusing to transmit API key for '{}' over non-loopback cleartext HTTP; use HTTPS.", self.name),
                    retryable: false,
                    retry_after_ms: None,
                });
            }

            let (effective_wire, wire_model) = self.resolve_request_route(&req.model);
            let mut effective_req = req;
            effective_req.model = wire_model;
            let mut url = self.resolve_url_for(effective_wire, &effective_req.model);
            let mut payload = match effective_wire {
                WireDialect::AnthropicMessages => self.build_anthropic_payload(&effective_req),
                WireDialect::GoogleGemini => self.build_gemini_payload(&effective_req),
                WireDialect::OpenAiResponses => self.build_responses_payload(&effective_req),
                WireDialect::ChatCompletions => self.build_openai_payload(&effective_req),
            };

            let has_explicit_sk = self
                .api_key
                .as_deref()
                .is_some_and(|k| k.trim().starts_with("sk-"));
            let use_codex_oauth = canon_provider == "openai-codex"
                && !has_explicit_sk
                && self.endpoint.trim_end_matches('/') == "https://api.openai.com/v1";

            let http_fut = async {
                let codex_oauth = if use_codex_oauth {
                    CodexAccountStore::default_store()
                        .get_valid_active_credentials()
                        .await
                        .map_err(ProviderError::Transport)?
                } else {
                    None
                };
                let builder = if let Some((ref oauth_token, ref account_id)) = codex_oauth {
                    url = format!("{}/responses", resolve_codex_base_url());
                    if let Some(obj) = payload.as_object_mut() {
                        obj.insert("stream".to_string(), Value::Bool(true));
                    }
                    build_codex_oauth_post(&self.client, &url, oauth_token, account_id.as_deref())
                } else {
                    self.apply_auth_headers(
                        self.client
                            .post(&url)
                            .header("content-type", "application/json"),
                        effective_wire,
                    )
                };
                let resp = builder
                    .json(&payload)
                    .send()
                    .await
                    .map_err(|e| ProviderError::Transport(e.without_url().to_string()))?;
                let status = resp.status().as_u16();
                let retry_after_ms = parse_retry_after_header(resp.headers());
                let content_type = resp
                    .headers()
                    .get("content-type")
                    .and_then(|v| v.to_str().ok())
                    .map(String::from);

                if (200..300).contains(&status)
                    && is_event_stream_content_type(content_type.as_deref())
                {
                    return stream_incremental_sse_response(
                        resp,
                        &self.name,
                        MAX_HTTP_RESPONSE_BODY_BYTES,
                    )
                    .await;
                }

                let text = read_bounded_response_text(resp, MAX_HTTP_RESPONSE_BODY_BYTES).await?;

                if !(200..300).contains(&status) {
                    if effective_wire == WireDialect::ChatCompletions && status == 400 {
                        let mut needs_retry = false;
                        let mut healed_payload = payload.clone();
                        if text.contains("max_completion_tokens")
                            && healed_payload.get("max_tokens").is_some()
                        {
                            if let Some(tokens) = healed_payload
                                .as_object_mut()
                                .and_then(|o| o.remove("max_tokens"))
                            {
                                healed_payload["max_completion_tokens"] = tokens;
                                needs_retry = true;
                            }
                        }
                        if text.contains("reasoning_effort")
                            && text.contains("set reasoning_effort to 'none'")
                        {
                            healed_payload["reasoning_effort"] = Value::String("none".to_string());
                            needs_retry = true;
                        }
                        if text.contains("Unsupported parameter: 'temperature'") {
                            if let Some(obj) = healed_payload.as_object_mut() {
                                obj.remove("temperature");
                                needs_retry = true;
                            }
                        }
                        if needs_retry {
                            let retry_builder = self.apply_auth_headers(
                                self.client
                                    .post(&url)
                                    .header("content-type", "application/json"),
                                effective_wire,
                            );
                            let retry_resp = retry_builder
                                .json(&healed_payload)
                                .send()
                                .await
                                .map_err(|e| {
                                    ProviderError::Transport(e.without_url().to_string())
                                })?;
                            let retry_status = retry_resp.status().as_u16();
                            let retry_ra = parse_retry_after_header(retry_resp.headers());
                            let retry_ct = retry_resp
                                .headers()
                                .get("content-type")
                                .and_then(|v| v.to_str().ok())
                                .map(String::from);
                            if (200..300).contains(&retry_status)
                                && is_event_stream_content_type(retry_ct.as_deref())
                            {
                                return stream_incremental_sse_response(
                                    retry_resp,
                                    &self.name,
                                    MAX_HTTP_RESPONSE_BODY_BYTES,
                                )
                                .await;
                            }
                            let retry_text = read_bounded_response_text(
                                retry_resp,
                                MAX_HTTP_RESPONSE_BODY_BYTES,
                            )
                            .await?;
                            if (200..300).contains(&retry_status) {
                                if looks_like_sse(&retry_text, retry_ct.as_deref()) {
                                    return parse_sse_stream(&retry_text, &self.name);
                                }
                                let json_body: Value =
                                    serde_json::from_str(&retry_text).map_err(|e| {
                                        ProviderError::Transport(format!(
                                            "Invalid JSON from provider: {e}"
                                        ))
                                    })?;
                                return Self::parse_openai_response(&json_body);
                            }
                            return Err(ProviderError::HttpStatus {
                                status: retry_status,
                                body: retry_text,
                                retryable: is_retryable_http_status(retry_status),
                                retry_after_ms: retry_ra,
                            });
                        }
                    }

                    if codex_oauth.is_some() && status == 429 {
                        CodexAccountStore::default_store().record_rate_limit(retry_after_ms);
                    }
                    if let Some((ref rejected_tok, _)) = codex_oauth {
                        if status == 401 {
                            let (new_token, new_account_id) = CodexAccountStore::default_store()
                                .force_refresh_active(rejected_tok)
                                .await
                                .map_err(|e| ProviderError::HttpStatus {
                                    status: 401,
                                    body: e,
                                    retryable: false,
                                    retry_after_ms: None,
                                })?;
                            let retry_b = build_codex_oauth_post(
                                &self.client,
                                &url,
                                &new_token,
                                new_account_id.as_deref(),
                            );
                            let retry_resp = retry_b.json(&payload).send().await.map_err(|e| {
                                ProviderError::Transport(e.without_url().to_string())
                            })?;
                            let retry_status = retry_resp.status().as_u16();
                            let retry_ra = parse_retry_after_header(retry_resp.headers());
                            let retry_ct = retry_resp
                                .headers()
                                .get("content-type")
                                .and_then(|v| v.to_str().ok())
                                .map(String::from);
                            if (200..300).contains(&retry_status)
                                && is_event_stream_content_type(retry_ct.as_deref())
                            {
                                return stream_incremental_sse_response(
                                    retry_resp,
                                    &self.name,
                                    MAX_HTTP_RESPONSE_BODY_BYTES,
                                )
                                .await;
                            }
                            let retry_text = read_bounded_response_text(
                                retry_resp,
                                MAX_HTTP_RESPONSE_BODY_BYTES,
                            )
                            .await?;
                            if (200..300).contains(&retry_status) {
                                if looks_like_sse(&retry_text, retry_ct.as_deref()) {
                                    return parse_sse_stream(&retry_text, &self.name);
                                }
                                let json_body: Value =
                                    serde_json::from_str(&retry_text).map_err(|e| {
                                        ProviderError::Transport(format!(
                                            "Invalid JSON from provider: {e}"
                                        ))
                                    })?;
                                return parse_responses_json(&json_body, &self.name);
                            }
                            if retry_status == 429 {
                                CodexAccountStore::default_store().record_rate_limit(retry_ra);
                            }
                            return Err(ProviderError::HttpStatus {
                                status: retry_status,
                                body: retry_text,
                                retryable: is_retryable_http_status(retry_status),
                                retry_after_ms: retry_ra,
                            });
                        }
                    }

                    return Err(ProviderError::HttpStatus {
                        status,
                        body: text,
                        retryable: is_retryable_http_status(status),
                        retry_after_ms,
                    });
                }

                if looks_like_sse(&text, content_type.as_deref()) {
                    return parse_sse_stream(&text, &self.name);
                }
                let json_body: Value = serde_json::from_str(&text).map_err(|e| {
                    ProviderError::Transport(format!("Invalid JSON from provider: {e}"))
                })?;
                match effective_wire {
                    WireDialect::AnthropicMessages => Self::parse_anthropic_response(&json_body),
                    WireDialect::GoogleGemini => Self::parse_gemini_response(&json_body),
                    WireDialect::OpenAiResponses => parse_responses_json(&json_body, &self.name),
                    WireDialect::ChatCompletions => Self::parse_openai_response(&json_body),
                }
            };

            let timeout_dur = Duration::from_millis(self.timeout_ms);
            if let Some(token) = cancel {
                tokio::select! {
                    biased;
                    _ = token.cancelled() => Err(ProviderError::Cancelled),
                    res = tokio::time::timeout(timeout_dur, http_fut) => res.unwrap_or(Err(ProviderError::Timeout)),
                }
            } else {
                tokio::time::timeout(timeout_dur, http_fut)
                    .await
                    .unwrap_or(Err(ProviderError::Timeout))
            }
        })
    }
}
