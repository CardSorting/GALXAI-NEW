// [LAYER: INFRASTRUCTURE]
//! Cloudflare Email Service (Beta) Client supporting both native Cloudflare REST Email Sending
//! (`POST /accounts/{account_id}/email/sending/send`) and Worker `[[send_email]]` bridge dispatch.

use serde::{Deserialize, Serialize};

use crate::domain::types::FabricError;

const CF_API_BASE: &str = "https://api.cloudflare.com/client/v4";

#[derive(Clone)]
enum EmailTransport {
    RestApi {
        base_url: String,
        account_id: String,
        api_token: String,
    },
    WorkerBridge {
        worker_url: String,
        internal_secret: String,
    },
}

#[derive(Clone)]
pub struct CloudflareEmailClient {
    http: reqwest::Client,
    transport: EmailTransport,
    from_email: String,
    from_name: String,
}

impl std::fmt::Debug for CloudflareEmailClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.transport {
            EmailTransport::RestApi {
                base_url,
                account_id,
                ..
            } => f
                .debug_struct("CloudflareEmailClient::RestApi")
                .field("base_url", base_url)
                .field("account_id", account_id)
                .field("from_email", &self.from_email)
                .field("api_token", &"[REDACTED]")
                .finish(),
            EmailTransport::WorkerBridge { worker_url, .. } => f
                .debug_struct("CloudflareEmailClient::WorkerBridge")
                .field("worker_url", worker_url)
                .field("from_email", &self.from_email)
                .field("internal_secret", &"[REDACTED]")
                .finish(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct OutboundEmailMessage<'a> {
    pub site_slug: &'a str,
    pub order_id: Option<&'a str>,
    pub template_kind: &'a str,
    pub to_email: &'a str,
    pub subject: &'a str,
    pub text_body: &'a str,
    pub html_body: &'a str,
}

#[derive(Debug, Serialize)]
struct CloudflareRestSendPayload<'a> {
    to: &'a str,
    from: String,
    subject: &'a str,
    html: &'a str,
    text: &'a str,
}

#[derive(Debug, Serialize)]
struct WorkerBridgeSendPayload<'a> {
    site_slug: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    order_id: Option<&'a str>,
    template_kind: &'a str,
    to: &'a str,
    from: &'a str,
    from_name: &'a str,
    subject: &'a str,
    html: &'a str,
    text: &'a str,
}

#[derive(Debug, Deserialize)]
struct CloudflareEmailApiResponse {
    #[serde(default)]
    success: bool,
    #[serde(default)]
    errors: Vec<serde_json::Value>,
    #[serde(default)]
    result: Option<serde_json::Value>,
    #[serde(default)]
    message_id: Option<String>,
}

fn email_http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(5))
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

impl CloudflareEmailClient {
    pub fn new_rest(
        account_id: impl Into<String>,
        api_token: impl Into<String>,
        from_email: impl Into<String>,
        from_name: impl Into<String>,
    ) -> Self {
        Self::with_rest_base_url(CF_API_BASE, account_id, api_token, from_email, from_name)
    }

    pub fn with_rest_base_url(
        base_url: impl Into<String>,
        account_id: impl Into<String>,
        api_token: impl Into<String>,
        from_email: impl Into<String>,
        from_name: impl Into<String>,
    ) -> Self {
        Self {
            http: email_http_client(),
            transport: EmailTransport::RestApi {
                base_url: base_url.into().trim_end_matches('/').to_string(),
                account_id: account_id.into(),
                api_token: api_token.into(),
            },
            from_email: from_email.into(),
            from_name: from_name.into(),
        }
    }

    pub fn new_worker_bridge(
        worker_url: impl Into<String>,
        internal_secret: impl Into<String>,
        from_email: impl Into<String>,
        from_name: impl Into<String>,
    ) -> Self {
        Self {
            http: email_http_client(),
            transport: EmailTransport::WorkerBridge {
                worker_url: worker_url.into().trim_end_matches('/').to_string(),
                internal_secret: internal_secret.into(),
            },
            from_email: from_email.into(),
            from_name: from_name.into(),
        }
    }

    pub fn from_email(&self) -> &str {
        &self.from_email
    }

    pub fn delivery_status_label(&self) -> &'static str {
        match &self.transport {
            EmailTransport::RestApi { .. } => "sent_cloudflare",
            EmailTransport::WorkerBridge { .. } => "sent_worker_binding",
        }
    }

    pub async fn send_transactional(
        &self,
        msg: OutboundEmailMessage<'_>,
    ) -> Result<Option<String>, FabricError> {
        let to_email = crate::domain::types::normalize_email(msg.to_email)?;
        let from_addr = self.from_email.trim();
        let from_display = self.from_name.trim();
        if from_addr.is_empty()
            || from_addr.contains([',', ';', '<', '>', '\r', '\n', '\0'])
            || from_display.contains(['\r', '\n', '\0', '<', '>'])
            || msg.subject.contains(['\r', '\n', '\0'])
        {
            return Err(FabricError::BadRequest(
                "invalid email header characters or multi-recipient address".to_string(),
            ));
        }
        match &self.transport {
            EmailTransport::RestApi {
                base_url,
                account_id,
                api_token,
            } => {
                let url = format!("{base_url}/accounts/{account_id}/email/sending/send");
                let formatted_from = if from_display.is_empty() {
                    from_addr.to_string()
                } else {
                    format!("{from_display} <{from_addr}>")
                };
                let resp = self
                    .http
                    .post(&url)
                    .bearer_auth(api_token)
                    .json(&CloudflareRestSendPayload {
                        to: &to_email,
                        from: formatted_from,
                        subject: msg.subject,
                        html: msg.html_body,
                        text: msg.text_body,
                    })
                    .send()
                    .await
                    .map_err(|e| {
                        FabricError::BadRequest(format!("Cloudflare Email Service failed: {e}"))
                    })?;
                let status = resp.status();
                let parsed: CloudflareEmailApiResponse =
                    resp.json().await.unwrap_or(CloudflareEmailApiResponse {
                        success: status.is_success(),
                        errors: vec![],
                        result: None,
                        message_id: None,
                    });
                if !status.is_success() || !parsed.success {
                    return Err(FabricError::BadRequest(format!(
                        "Cloudflare Email Service error ({status}): {:?}",
                        parsed.errors
                    )));
                }
                let msg_id = parsed.message_id.or_else(|| {
                    parsed.result.as_ref().and_then(|v| {
                        v.get("message_id")
                            .or_else(|| v.get("id"))
                            .and_then(|s| s.as_str())
                            .map(ToString::to_string)
                    })
                });
                Ok(msg_id)
            }
            EmailTransport::WorkerBridge {
                worker_url,
                internal_secret,
            } => {
                let target = if worker_url.ends_with("/internal/email/send") {
                    worker_url.clone()
                } else {
                    format!("{worker_url}/internal/email/send")
                };
                let resp = self
                    .http
                    .post(&target)
                    .header("x-galxai-internal-secret", internal_secret)
                    .json(&WorkerBridgeSendPayload {
                        site_slug: msg.site_slug,
                        order_id: msg.order_id,
                        template_kind: msg.template_kind,
                        to: &to_email,
                        from: from_addr,
                        from_name: from_display,
                        subject: msg.subject,
                        html: msg.html_body,
                        text: msg.text_body,
                    })
                    .send()
                    .await
                    .map_err(|e| {
                        FabricError::BadRequest(format!("Worker email bridge failed: {e}"))
                    })?;
                let status = resp.status();
                let body_val: serde_json::Value = resp.json().await.unwrap_or_default();
                if !status.is_success() {
                    return Err(FabricError::BadRequest(format!(
                        "Worker email bridge error ({status}): {body_val}"
                    )));
                }
                let msg_id = body_val
                    .get("message_id")
                    .and_then(|s| s.as_str())
                    .map(ToString::to_string);
                Ok(msg_id)
            }
        }
    }

    pub fn send_transactional_sync(
        &self,
        msg: OutboundEmailMessage<'_>,
    ) -> Result<Option<String>, String> {
        let client = self.clone();
        let slug = msg.site_slug.to_string();
        let oid = msg.order_id.map(ToString::to_string);
        let tpl = msg.template_kind.to_string();
        let to = msg.to_email.to_string();
        let subj = msg.subject.to_string();
        let text = msg.text_body.to_string();
        let html = msg.html_body.to_string();
        crate::infrastructure::r2_coherence::run_on_cf_bridge(move || async move {
            client
                .send_transactional(OutboundEmailMessage {
                    site_slug: &slug,
                    order_id: oid.as_deref(),
                    template_kind: &tpl,
                    to_email: &to,
                    subject: &subj,
                    text_body: &text,
                    html_body: &html,
                })
                .await
        })
        .map_err(|e| e.to_string())
    }
}
