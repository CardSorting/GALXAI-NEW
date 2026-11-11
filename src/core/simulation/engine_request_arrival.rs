// [LAYER: CORE]
// Request-arrival event handling included in the simulation engine loop.
{
                    let req = &requests[req_idx];
                    push_causal(
                        &mut causal_trace,
                        req,
                        current_tick,
                        CausalOperation::RequestAccepted,
                        OperationTreatment::Executed,
                        1,
                        None,
                        "Synthetic request entered the simulator.",
                    );
                    let request_strategy = tenant_strategies
                        .and_then(|strategies| strategies.get(&req.tenant_id).copied())
                        .unwrap_or(strategy);
                    unique_identities.insert((&req.tenant_id, &req.execution_identity));

                    ops.network_ingress_bytes += req.payload_bytes as u64;
                    push_causal(
                        &mut causal_trace,
                        req,
                        current_tick,
                        CausalOperation::NetworkIngress,
                        OperationTreatment::Executed,
                        req.payload_bytes as u64,
                        None,
                        "Request payload crossed the modeled ingress boundary.",
                    );
                    resource_mgr.consume_bandwidth(req.payload_bytes as u64);
                    ops.queue_operations += 1;
                    resource_mgr.record_cpu_units(1); // Queue coordination CPU
                    resource_mgr.enqueue();
                    push_causal(
                        &mut causal_trace,
                        req,
                        current_tick,
                        CausalOperation::QueueCoordination,
                        OperationTreatment::Added,
                        1,
                        None,
                        "Queue admission and virtual occupancy accounting occurred.",
                    );
                    push_causal(
                        &mut causal_trace,
                        req,
                        current_tick,
                        CausalOperation::CpuConsumption,
                        OperationTreatment::Added,
                        1,
                        None,
                        "CPU unit for queue coordination.",
                    );

                    let is_flight_active =
                        single_flight.has_flight(&req.tenant_id, &req.execution_identity);
                    if matches!(
                        strategy,
                        ExecutionStrategy::PredictiveEconomic
                            | ExecutionStrategy::PredictiveHysteresis
                    ) {
                        classifier.observe_arrival(req, is_flight_active);
                        let classification = classifier.classify();
                        if strategy == ExecutionStrategy::PredictiveHysteresis {
                            hysteresis.check_drift(&classification.features, current_tick, req_idx);
                            if transition_info.is_some() {
                                hysteresis.record_classification(
                                    classification.primary_pattern,
                                    workload,
                                    current_tick,
                                );
                            }
                        }
                        workload_classification = Some(classification);
                    }

                    let buffering_enabled = match request_strategy {
                        strategy if strategy.fixed_write_buffering() => true,
                        ExecutionStrategy::AdaptiveGalx => {
                            let memory_ratio = resource_mgr.snapshot().average_memory_bytes as f64
                                / (resource_limits.max_memory_bytes as f64).max(1.0);
                            let decision =
                                AdaptiveDecisionEngine::decide_buffering(memory_ratio, cost_model);
                            record_heuristic_decision(
                                &mut classifier,
                                &mut decision_trace,
                                OptimizationMechanism::WriteBuffering,
                                decision.allow,
                                decision.reason,
                                cost_model,
                            );
                            decision.allow
                        }
                        ExecutionStrategy::PredictiveEconomic
                        | ExecutionStrategy::PredictiveHysteresis => {
                            let features = classifier.extract_features();
                            let prediction = track_prediction(
                                &mut classifier,
                                &mut decision_trace,
                                EconomicPredictor::predict_buffering(
                                    &features,
                                    cost_model,
                                    resource_mgr.snapshot().average_memory_bytes as f64
                                        / (resource_limits.max_memory_bytes as f64).max(1.0),
                                ),
                            );
                            let decision = if strategy == ExecutionStrategy::PredictiveHysteresis {
                                let filtered = hysteresis.filter_admission(
                                    "buffering",
                                    prediction.decision,
                                    prediction.expected_net_value,
                                    prediction.confidence,
                                    current_tick,
                                    req_idx,
                                );
                                record_hysteresis_outcome(
                                    &mut decision_trace,
                                    &prediction,
                                    filtered,
                                );
                                filtered
                            } else {
                                prediction.decision
                            };
                            decision != OptimizationAdmissionDecision::Disabled
                        }
                        ExecutionStrategy::OracleUpperBound => oracle_analysis
                            .as_ref()
                            .map(|analysis| analysis.buffering_admissions.contains(&req_idx))
                            .unwrap_or(false),
                        _ => false,
                    };
                    buffering_admissions.insert(req_idx, buffering_enabled);

                    let reads_before = buffering.database_reads;
                    let _read_state = read_database_state(
                        &mut buffering,
                        buffering_enabled,
                        req,
                        &mut resource_mgr,
                        &mut accounted_buffer_bytes,
                    );
                    let read_treatment = if buffering.database_reads > reads_before {
                        OperationTreatment::Executed
                    } else {
                        OperationTreatment::Eliminated
                    };
                    push_causal(
                        &mut causal_trace,
                        req,
                        current_tick,
                        CausalOperation::DatabaseRead,
                        read_treatment,
                        1,
                        None,
                        if read_treatment == OperationTreatment::Executed {
                            "Database state lookup reached the modeled database."
                        } else {
                            "Read-through state was served from the simulator buffer."
                        },
                    );

                    let joyride_enabled = decide_joyride(
                        request_strategy,
                        JoyRideDecisionUse::Lookup,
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

                    let cached_result = if joyride_enabled {
                        ops.cache_lookups += 1;
                        resource_mgr.record_cpu_units(1); // Cache index lookup CPU
                        if fault_injector.should_stale_cache() {
                            None
                        } else {
                            let hit = joyride.lookup(req, current_tick);
                            if hit.is_some() {
                                resource_mgr.record_cpu_units(2); // 11-point validation CPU
                            }
                            hit
                        }
                    } else {
                        None
                    };
                    if joyride_enabled {
                        let hit = cached_result.is_some();
                        push_causal(
                            &mut causal_trace,
                            req,
                            current_tick,
                            CausalOperation::CpuConsumption,
                            OperationTreatment::Added,
                            1,
                            None,
                            "CPU unit for JoyRide index lookup.",
                        );
                        if hit {
                            push_causal(
                                &mut causal_trace,
                                req,
                                current_tick,
                                CausalOperation::CpuConsumption,
                                OperationTreatment::Added,
                                2,
                                None,
                                "CPU units for cache result validation.",
                            );
                        }
                        push_causal(
                            &mut causal_trace,
                            req,
                            current_tick,
                            CausalOperation::CacheLookup,
                            OperationTreatment::Added,
                            1,
                            None,
                            "JoyRide index lookup added by the selected strategy.",
                        );
                        push_causal(
                            &mut causal_trace,
                            req,
                            current_tick,
                            if hit {
                                CausalOperation::CacheHit
                            } else {
                                CausalOperation::CacheMiss
                            },
                            if hit {
                                OperationTreatment::Moved
                            } else {
                                OperationTreatment::Executed
                            },
                            1,
                            None,
                            if hit {
                                "Cached result replaced a provider execution for this request."
                            } else {
                                "No reusable result was present; execution continued."
                            },
                        );
                    }
                    sync_memory_footprint(
                        &mut resource_mgr,
                        &mut accounted_joyride_bytes,
                        joyride.current_memory_bytes() as u64,
                    );

                    if let Some(_hit) = cached_result {
                        ops.gross_operations_avoided += 1;
                        ops.operations_moved += 1;
                        execs.reused_requests += 1;
                        execs.succeeded_requests += 1;
                        ops.network_egress_bytes += 512; // served from memory
                        push_causal(&mut causal_trace, req, current_tick, CausalOperation::ProviderAvoided, OperationTreatment::Eliminated, 1, None, "JoyRide hit eliminated provider work before single-flight admission; a later mechanism cannot claim the same opportunity.");
                        push_causal(
                            &mut causal_trace,
                            req,
                            current_tick,
                            CausalOperation::NetworkEgress,
                            OperationTreatment::Moved,
                            512,
                            None,
                            "A smaller cached response was returned to the caller.",
                        );

                        resource_mgr.dequeue();
                        let latency = current_tick.saturating_sub(req.arrival_tick).max(1);
                        latencies.push(latency);
                        continue;
                    }

                    let single_flight_enabled = match request_strategy {
                        strategy if strategy.fixed_single_flight() => true,
                        ExecutionStrategy::AdaptiveGalx => {
                            let decision = AdaptiveDecisionEngine::decide_single_flight(
                                req,
                                resource_mgr.snapshot().peak_queue_depth,
                                cost_model,
                            );
                            record_heuristic_decision(
                                &mut classifier,
                                &mut decision_trace,
                                OptimizationMechanism::SingleFlight,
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
                                EconomicPredictor::predict_single_flight(
                                    req,
                                    &features,
                                    cost_model,
                                    resource_mgr.snapshot().peak_queue_depth,
                                ),
                            );
                            pred.decision != OptimizationAdmissionDecision::Disabled
                        }
                        ExecutionStrategy::PredictiveHysteresis => {
                            let features = classifier.extract_features();
                            let pred = track_prediction(
                                &mut classifier,
                                &mut decision_trace,
                                EconomicPredictor::predict_single_flight(
                                    req,
                                    &features,
                                    cost_model,
                                    resource_mgr.snapshot().peak_queue_depth,
                                ),
                            );
                            let filtered = hysteresis.filter_admission(
                                "single_flight",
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
                            .map(|a| a.concurrent_duplicate_flights.contains(&req_idx))
                            .unwrap_or(false),
                        _ => false,
                    };

                    let flight_result = if single_flight_enabled {
                        ops.queue_operations += 1;
                        ops.single_flight_lock_operations += 1;
                        resource_mgr.record_cpu_units(1); // Single-flight lock check CPU
                        push_causal(
                            &mut causal_trace,
                            req,
                            current_tick,
                            CausalOperation::CpuConsumption,
                            OperationTreatment::Added,
                            1,
                            None,
                            "CPU unit for tenant-scoped single-flight lock lookup.",
                        );
                        single_flight.enter_or_wait(
                            &req.tenant_id,
                            &req.execution_identity,
                            &req.request_id,
                            current_tick,
                            req.is_side_effecting,
                        )
                    } else {
                        SingleFlightEntryResult::Bypass
                    };

                    match flight_result {
                        SingleFlightEntryResult::JoinedWait { leader_run_id } => {
                            // Joined an active in-flight leader!
                            ops.single_flight_joins += 1;
                            execs.single_flight_joined_requests += 1;
                            waiters_by_leader
                                .entry(leader_run_id.clone())
                                .or_default()
                                .push(req_idx);
                            push_causal(&mut causal_trace, req, current_tick, CausalOperation::SingleFlightWaiter, OperationTreatment::Consolidated, 1, Some(format!("singleflight:{leader_run_id}")), "Request joined an active same-tenant execution and shares its result if the leader succeeds.");
                        }
                        SingleFlightEntryResult::Bypass => {
                            ops.single_flight_bypasses += 1;
                            execs.bypassed_requests += 1;
                            if single_flight.has_flight(&req.tenant_id, &req.execution_identity) {
                                execs.duplicate_executions += 1;
                            }
                            pending_executions.push_back((String::new(), req_idx, false));
                            push_causal(&mut causal_trace, req, current_tick, CausalOperation::SingleFlightBypass, OperationTreatment::Added, 1, None, "Single-flight was disabled or bypassed; this request proceeds independently.");
                        }
                        SingleFlightEntryResult::ElectedLeader { leader_run_id } => {
                            // Elected leader: must perform the underlying execution
                            pending_executions.push_back((leader_run_id, req_idx, true));
                            push_causal(
                                &mut causal_trace,
                                req,
                                current_tick,
                                CausalOperation::SingleFlightLeader,
                                OperationTreatment::Added,
                                1,
                                None,
                                "Request was elected leader for the tenant-scoped identity.",
                            );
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
}
