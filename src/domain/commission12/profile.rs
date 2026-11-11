// [LAYER: DOMAIN]
use serde::{Deserialize, Serialize};

use super::{D1PriceSchedule, ProviderExecutionProfile, ProviderPriceSchedule, R2PriceSchedule};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Commission12Profile {
    pub provider_price: ProviderPriceSchedule,
    pub provider_execution: ProviderExecutionProfile,
    pub d1_price: D1PriceSchedule,
    pub r2_price: R2PriceSchedule,
    pub reference_monthly_requests: u64,
    pub baseline_monthly_d1_read_rows: u64,
    pub baseline_monthly_d1_write_rows: u64,
    pub database_rows_per_operation: u64,
    pub retained_gb: f64,
    pub galx_fixed_monthly_cost_assumption: f64,
    pub galx_cpu_seconds_per_request: f64,
    pub galx_memory_mb_seconds_per_request: f64,
    pub galx_per_request_ops_cost_assumption: f64,
    pub request_input_tokens: u64,
    pub request_output_tokens: u64,
}

impl Default for Commission12Profile {
    fn default() -> Self {
        Self {
            provider_price: ProviderPriceSchedule {
                provider: "OpenAI API".into(),
                model: "gpt-6.1-sol".into(),
                input_usd_per_million_tokens: 2.0,
                output_usd_per_million_tokens: 10.0,
                price_checked_on: "2026-11-11".into(),
                price_source: "https://developers.openai.com/api/docs/pricing".into(),
            },
            provider_execution: ProviderExecutionProfile {
                max_concurrency: 8,
                max_requests_per_minute: 600,
                median_service_latency_ms: 900,
                latency_jitter_ms: 600,
                provider_timeout_ms: 8_000,
                client_queue_timeout_ms: 3_000,
                tokens_per_second: 1_200,
                throttle_probability: 0.03,
                partial_failure_probability: 0.02,
                max_retries: 2,
                retry_backoff_ms: 150,
            },
            d1_price: D1PriceSchedule {
                monthly_included_read_rows: 25_000_000_000,
                usd_per_million_read_rows: 0.001,
                monthly_included_write_rows: 50_000_000,
                usd_per_million_write_rows: 1.0,
                included_storage_gb: 5.0,
                usd_per_gb_month_after_included: 0.75,
                source: "https://developers.cloudflare.com/d1/platform/pricing/".into(),
                checked_on: "2026-11-11".into(),
            },
            r2_price: R2PriceSchedule {
                usd_per_million_class_a: 4.5,
                usd_per_million_class_b: 0.36,
                usd_per_gb_month: 0.015,
                usd_per_gb_egress: 0.0,
                source: "https://developers.cloudflare.com/r2/pricing/".into(),
                checked_on: "2026-11-11".into(),
            },
            reference_monthly_requests: 1_000_000,
            baseline_monthly_d1_read_rows: 25_000_000_000,
            baseline_monthly_d1_write_rows: 50_000_000,
            database_rows_per_operation: 1,
            retained_gb: 5.0,
            galx_fixed_monthly_cost_assumption: 75.0,
            galx_cpu_seconds_per_request: 0.0002,
            galx_memory_mb_seconds_per_request: 0.12,
            galx_per_request_ops_cost_assumption: 0.000001,
            request_input_tokens: 900,
            request_output_tokens: 300,
        }
    }
}

impl Commission12Profile {
    pub fn validate(&self) -> Result<(), String> {
        let p = &self.provider_execution;
        let rates = [
            self.provider_price.input_usd_per_million_tokens,
            self.provider_price.output_usd_per_million_tokens,
            self.d1_price.usd_per_million_read_rows,
            self.d1_price.usd_per_million_write_rows,
            self.d1_price.usd_per_gb_month_after_included,
            self.r2_price.usd_per_million_class_a,
            self.r2_price.usd_per_million_class_b,
            self.r2_price.usd_per_gb_month,
            self.r2_price.usd_per_gb_egress,
            self.galx_fixed_monthly_cost_assumption,
            self.galx_cpu_seconds_per_request,
            self.galx_memory_mb_seconds_per_request,
            self.galx_per_request_ops_cost_assumption,
            self.retained_gb,
        ];
        if rates.iter().any(|v| !v.is_finite() || *v < 0.0) {
            return Err(
                "Commission 12 rates and operating assumptions must be finite and nonnegative"
                    .into(),
            );
        }
        if p.max_concurrency == 0
            || p.max_requests_per_minute == 0
            || p.provider_timeout_ms == 0
            || p.client_queue_timeout_ms == 0
            || p.tokens_per_second == 0
            || self.reference_monthly_requests == 0
            || self.database_rows_per_operation == 0
        {
            return Err(
                "provider limits, reference volume, and row multiplier must be positive".into(),
            );
        }
        if !p.throttle_probability.is_finite()
            || !p.partial_failure_probability.is_finite()
            || !(0.0..=1.0).contains(&p.throttle_probability)
            || !(0.0..=1.0).contains(&p.partial_failure_probability)
        {
            return Err("provider failure probabilities must be between zero and one".into());
        }
        Ok(())
    }
}
