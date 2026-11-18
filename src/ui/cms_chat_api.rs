// [LAYER: UI]
//! Multi-tenant Facebook Messenger-style HTTP & real-time SSE endpoints for CMS contact chat.

use std::convert::Infallible;
use std::time::Duration;

use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use crate::api::map_error;
use crate::domain::cms::{ChatSenderRole, PostChatMessageInput};
use crate::execution::{CmsChatSignal, HeavensFabric};
use crate::ui::auth_api::extract_principal_with_permission;
use crate::ui::cms_site_resolver::{
    optional_viewer_tenant, verify_cms_boundary_liveness, verify_published_slug_from_headers,
};

#[derive(Debug, Deserialize)]
pub struct VisitorPostChatRequest {
    pub thread_id: Option<String>,
    pub visitor_token: Option<String>,
    pub sender_name: Option<String>,
    pub visitor_email: Option<String>,
    pub visitor_locale: Option<String>,
    pub source_page: Option<String>,
    pub topic: Option<String>,
    pub visited_pages: Option<Vec<String>>,
    pub body: String,
}

#[derive(Debug, Deserialize)]
pub struct OwnerReplyRequest {
    pub sender_name: Option<String>,
    pub is_internal: Option<bool>,
    pub body: String,
}

#[derive(Debug, Deserialize)]
pub struct ThreadTagsRequest {
    pub tags: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct TypingSignalRequest {
    pub thread_id: Option<String>,
    pub visitor_token: Option<String>,
    pub is_typing: bool,
}

#[derive(Debug, Deserialize)]
pub struct SeenSignalRequest {
    pub visitor_token: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ThreadStatusRequest {
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct OwnerPresenceRequest {
    pub online: bool,
}

#[derive(Debug, Deserialize)]
pub struct CsatRatingRequest {
    pub visitor_token: Option<String>,
    pub rating: u8,
    pub comment: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct ChatThreadQuery {
    pub thread_id: Option<String>,
    pub visitor_token: Option<String>,
}

pub fn cms_chat_router() -> Router<HeavensFabric> {
    Router::new()
        .route(
            "/v1/cms/sites/:slug/chat/messages",
            post(visitor_post_chat_handler),
        )
        .route(
            "/v1/cms/sites/:slug/chat/typing",
            post(visitor_typing_handler),
        )
        .route(
            "/v1/cms/sites/:slug/chat/threads/:thread_id",
            get(get_chat_thread_handler),
        )
        .route(
            "/v1/cms/sites/:slug/chat/threads/:thread_id/seen",
            post(visitor_seen_handler),
        )
        .route(
            "/v1/cms/sites/:slug/chat/threads/:thread_id/csat",
            post(visitor_csat_handler),
        )
        .route(
            "/v1/cms/sites/:slug/chat/events",
            get(visitor_chat_sse_handler),
        )
        .route(
            "/v1/cms/sites/:slug/chat/presence",
            get(visitor_presence_handler),
        )
        .route(
            "/v1/cms/apps/:app_id/chat/threads",
            get(owner_list_chat_threads_handler),
        )
        .route(
            "/v1/cms/apps/:app_id/chat/presence",
            post(owner_presence_handler),
        )
        .route(
            "/v1/cms/apps/:app_id/chat/threads/:thread_id",
            get(owner_get_chat_thread_handler),
        )
        .route(
            "/v1/cms/apps/:app_id/chat/threads/:thread_id/reply",
            post(owner_reply_chat_handler),
        )
        .route(
            "/v1/cms/apps/:app_id/chat/threads/:thread_id/typing",
            post(owner_typing_handler),
        )
        .route(
            "/v1/cms/apps/:app_id/chat/threads/:thread_id/seen",
            post(owner_seen_handler),
        )
        .route(
            "/v1/cms/apps/:app_id/chat/threads/:thread_id/status",
            post(owner_status_handler),
        )
        .route(
            "/v1/cms/apps/:app_id/chat/threads/:thread_id/tags",
            post(owner_tags_handler),
        )
        .route(
            "/v1/cms/apps/:app_id/chat/threads/:thread_id/suggest",
            post(owner_suggest_reply_handler),
        )
        .route(
            "/v1/cms/apps/:app_id/chat/events",
            get(owner_chat_sse_handler),
        )
}

fn signal_to_sse_event(sig: &CmsChatSignal) -> Event {
    match sig {
        CmsChatSignal::Message { message, .. } => {
            let payload = serde_json::to_string(message).unwrap_or_default();
            Event::default().event("message").data(payload)
        }
        CmsChatSignal::Typing { .. } => {
            let payload = serde_json::to_string(sig).unwrap_or_default();
            Event::default().event("typing").data(payload)
        }
        CmsChatSignal::Seen { .. } => {
            let payload = serde_json::to_string(sig).unwrap_or_default();
            Event::default().event("seen").data(payload)
        }
        CmsChatSignal::Status { .. } => {
            let payload = serde_json::to_string(sig).unwrap_or_default();
            Event::default().event("status").data(payload)
        }
        CmsChatSignal::Csat { .. } => {
            let payload = serde_json::to_string(sig).unwrap_or_default();
            Event::default().event("csat").data(payload)
        }
        CmsChatSignal::Presence { .. } => {
            let payload = serde_json::to_string(sig).unwrap_or_default();
            Event::default().event("presence").data(payload)
        }
    }
}

fn extract_visitor_token(headers: &HeaderMap, query_token: Option<&str>) -> Option<String> {
    headers
        .get("x-visitor-token")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .or_else(|| {
            query_token
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string)
        })
}

fn no_store_json(status: StatusCode, body: serde_json::Value) -> Response {
    (status, [(header::CACHE_CONTROL, "no-store")], Json(body)).into_response()
}

async fn visitor_post_chat_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Json(req): Json<VisitorPostChatRequest>,
) -> Response {
    let (owner_tenant, resolved_site_tid) =
        match verify_published_slug_from_headers(&fabric, &headers, &slug, "cms.chat.post") {
            Ok(v) => v,
            Err(e) => return map_error(e),
        };
    let existing_token = extract_visitor_token(&headers, req.visitor_token.as_deref());
    let minted_token = if existing_token.is_none() && req.thread_id.is_none() {
        Some(format!("vis_{}", Uuid::new_v4().simple()))
    } else {
        None
    };
    let effective_token = existing_token.or_else(|| minted_token.clone());

    match fabric.cms_bridge.post_chat_message(PostChatMessageInput {
        slug: &slug,
        thread_id: req.thread_id.as_deref(),
        visitor_secret: effective_token.as_deref(),
        sender_role: ChatSenderRole::Visitor,
        sender_name: req.sender_name.as_deref(),
        visitor_email: req.visitor_email.as_deref(),
        visitor_locale: req.visitor_locale.as_deref(),
        source_page: req.source_page.as_deref(),
        topic: req.topic.as_deref(),
        visited_pages: req.visited_pages.as_deref(),
        is_internal: false,
        body: &req.body,
        owner_tenant_id: owner_tenant.as_deref(),
    }) {
        Ok(outcome) => {
            let broadcast_tid = outcome
                .thread
                .tenant_id
                .as_deref()
                .or(resolved_site_tid.as_deref())
                .unwrap_or_default();
            fabric.broadcast_cms_chat(
                broadcast_tid,
                &outcome.thread.app_id,
                outcome.message.clone(),
            );
            if let Some(ref auto_msg) = outcome.auto_reply {
                fabric.broadcast_cms_chat(broadcast_tid, &outcome.thread.app_id, auto_msg.clone());
            }
            let status = if req.thread_id.is_none() {
                StatusCode::CREATED
            } else {
                StatusCode::OK
            };
            no_store_json(
                status,
                json!({
                    "thread": outcome.thread,
                    "message": outcome.message,
                    "auto_reply": outcome.auto_reply,
                    "visitor_token": effective_token,
                }),
            )
        }
        Err(e) => map_error(e),
    }
}

async fn get_chat_thread_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path((slug, thread_id)): Path<(String, String)>,
    Query(query): Query<ChatThreadQuery>,
) -> Response {
    let (owner_tenant, _) =
        match verify_published_slug_from_headers(&fabric, &headers, &slug, "cms.chat.thread") {
            Ok(v) => v,
            Err(e) => return map_error(e),
        };
    let visitor_token = extract_visitor_token(&headers, query.visitor_token.as_deref());
    match fabric.cms_bridge.get_chat_thread(
        &slug,
        &thread_id,
        visitor_token.as_deref(),
        owner_tenant.as_deref(),
    ) {
        Ok((thread, messages)) => no_store_json(
            StatusCode::OK,
            json!({ "thread": thread, "messages": messages }),
        ),
        Err(e) => map_error(e),
    }
}

async fn visitor_chat_sse_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Query(query): Query<ChatThreadQuery>,
) -> Response {
    let thread_id = query.thread_id.unwrap_or_default();
    if thread_id.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": { "code": "bad_request", "message": "thread_id is required" } })),
        )
            .into_response();
    }
    let (owner_tenant, resolved_site_tid) = match verify_published_slug_from_headers(
        &fabric,
        &headers,
        &slug,
        "cms.chat.sse_visitor",
    ) {
        Ok(v) => v,
        Err(e) => return map_error(e),
    };
    let visitor_token = extract_visitor_token(&headers, query.visitor_token.as_deref());
    let (target_app_id, target_tenant_id) = match fabric.cms_bridge.get_chat_thread(
        &slug,
        &thread_id,
        visitor_token.as_deref(),
        owner_tenant.as_deref(),
    ) {
        Ok((thread, _)) => (
            thread.app_id,
            thread.tenant_id.or(resolved_site_tid).unwrap_or_default(),
        ),
        Err(e) => return map_error(e),
    };

    let mut rx = fabric.subscribe_cms_chat();
    let stream = async_stream::stream! {
        loop {
            match rx.recv().await {
                Ok(sig) => {
                    let same_boundary = (target_tenant_id.is_empty() || sig.tenant_id() == target_tenant_id)
                        && sig.app_id() == target_app_id;
                    let is_relevant = same_boundary && match &sig {
                        CmsChatSignal::Presence { .. } => true,
                        CmsChatSignal::Message { message, .. } => {
                            !message.is_internal && message.thread_id == thread_id
                        }
                        _ => sig.thread_id() == Some(thread_id.as_str()),
                    };
                    if is_relevant {
                        yield Ok::<Event, Infallible>(signal_to_sse_event(&sig));
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            }
        }
    };

    Sse::new(stream)
        .keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
        .into_response()
}

async fn owner_list_chat_threads_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(app_id): Path<String>,
) -> Response {
    let tenant_id = match extract_principal_with_permission(&headers, &fabric, "accounts:read") {
        Ok(p) => p.tenant_id,
        Err(e) => return map_error(e),
    };
    match fabric
        .cms_bridge
        .list_owner_chat_threads(&tenant_id, &app_id)
    {
        Ok(threads) => (
            StatusCode::OK,
            [(header::CACHE_CONTROL, "no-store")],
            Json(threads),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn owner_get_chat_thread_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path((app_id, thread_id)): Path<(String, String)>,
) -> Response {
    let tenant_id = match extract_principal_with_permission(&headers, &fabric, "accounts:read") {
        Ok(p) => p.tenant_id,
        Err(e) => return map_error(e),
    };
    let app = match fabric.cms_bridge.get_app(&tenant_id, &app_id) {
        Ok(a) => a,
        Err(e) => return map_error(e),
    };
    let slug = app
        .published
        .as_ref()
        .map_or_else(|| app.app_id.clone(), |p| p.slug.clone());
    match fabric
        .cms_bridge
        .get_chat_thread(&slug, &thread_id, None, Some(&tenant_id))
    {
        Ok((thread, messages)) => (
            StatusCode::OK,
            [(header::CACHE_CONTROL, "no-store")],
            Json(json!({ "thread": thread, "messages": messages })),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn owner_reply_chat_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path((app_id, thread_id)): Path<(String, String)>,
    Json(req): Json<OwnerReplyRequest>,
) -> Response {
    let tenant_id = match extract_principal_with_permission(&headers, &fabric, "accounts:write") {
        Ok(p) => p.tenant_id,
        Err(e) => return map_error(e),
    };
    let app = match fabric.cms_bridge.get_app(&tenant_id, &app_id) {
        Ok(a) => a,
        Err(e) => return map_error(e),
    };
    let slug = app
        .published
        .as_ref()
        .map_or_else(|| app.app_id.clone(), |p| p.slug.clone());
    match fabric.cms_bridge.post_chat_message(PostChatMessageInput {
        slug: &slug,
        thread_id: Some(&thread_id),
        visitor_secret: None,
        sender_role: ChatSenderRole::Owner,
        sender_name: req.sender_name.as_deref(),
        visitor_email: None,
        visitor_locale: None,
        source_page: None,
        topic: None,
        visited_pages: None,
        is_internal: req.is_internal.unwrap_or(false),
        body: &req.body,
        owner_tenant_id: Some(&tenant_id),
    }) {
        Ok(outcome) => {
            let chat_tid = outcome.thread.tenant_id.as_deref().unwrap_or(&tenant_id);
            fabric.broadcast_cms_chat(chat_tid, &app_id, outcome.message.clone());
            (
                StatusCode::OK,
                [(header::CACHE_CONTROL, "no-store")],
                Json(json!({ "thread": outcome.thread, "message": outcome.message })),
            )
                .into_response()
        }
        Err(e) => map_error(e),
    }
}

async fn owner_chat_sse_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(app_id): Path<String>,
) -> Response {
    let tenant_id = match extract_principal_with_permission(&headers, &fabric, "accounts:read") {
        Ok(p) => p.tenant_id,
        Err(e) => return map_error(e),
    };
    let app = match fabric.cms_bridge.get_app(&tenant_id, &app_id) {
        Ok(a) => a,
        Err(e) => return map_error(e),
    };
    if let Err(e) = verify_cms_boundary_liveness(&fabric, &app, "cms.chat.sse_owner") {
        return map_error(e);
    }
    let mut rx = fabric.subscribe_cms_chat();
    let stream = async_stream::stream! {
        loop {
            match rx.recv().await {
                Ok(sig) => {
                    // O(1) tenant isolation without loading threads or R2 objects per signal.
                    if sig.tenant_id() == tenant_id && sig.app_id() == app_id {
                        yield Ok::<Event, Infallible>(signal_to_sse_event(&sig));
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            }
        }
    };

    Sse::new(stream)
        .keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
        .into_response()
}

async fn visitor_typing_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Json(req): Json<TypingSignalRequest>,
) -> Response {
    let Some(tid) = req
        .thread_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return StatusCode::NO_CONTENT.into_response();
    };
    let owner_tenant = optional_viewer_tenant(&headers, &fabric);
    let visitor_token = extract_visitor_token(&headers, req.visitor_token.as_deref());
    let thread = match fabric.cms_bridge.get_chat_thread(
        &slug,
        tid,
        visitor_token.as_deref(),
        owner_tenant.as_deref(),
    ) {
        Ok((t, _)) => t,
        Err(e) => return map_error(e),
    };
    fabric.broadcast_cms_chat_signal(CmsChatSignal::Typing {
        tenant_id: thread.tenant_id.unwrap_or_default(),
        app_id: thread.app_id,
        thread_id: tid.to_string(),
        sender_role: ChatSenderRole::Visitor,
        is_typing: req.is_typing,
    });
    StatusCode::NO_CONTENT.into_response()
}

async fn visitor_seen_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path((slug, thread_id)): Path<(String, String)>,
    Json(req): Json<SeenSignalRequest>,
) -> Response {
    let owner_tenant = optional_viewer_tenant(&headers, &fabric);
    let visitor_token = extract_visitor_token(&headers, req.visitor_token.as_deref());
    match fabric.cms_bridge.mark_chat_thread_seen(
        &slug,
        &thread_id,
        ChatSenderRole::Visitor,
        visitor_token.as_deref(),
        owner_tenant.as_deref(),
    ) {
        Ok(thread) => {
            fabric.broadcast_cms_chat_signal(CmsChatSignal::Seen {
                tenant_id: thread.tenant_id.clone().unwrap_or_default(),
                app_id: thread.app_id.clone(),
                thread_id,
                viewer_role: ChatSenderRole::Visitor,
            });
            (StatusCode::OK, Json(thread)).into_response()
        }
        Err(e) => map_error(e),
    }
}

async fn owner_typing_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path((app_id, thread_id)): Path<(String, String)>,
    Json(req): Json<TypingSignalRequest>,
) -> Response {
    let tenant_id = match extract_principal_with_permission(&headers, &fabric, "accounts:write") {
        Ok(p) => p.tenant_id,
        Err(e) => return map_error(e),
    };
    let app = match fabric.cms_bridge.get_app(&tenant_id, &app_id) {
        Ok(a) => a,
        Err(e) => return map_error(e),
    };
    let slug = app
        .published
        .as_ref()
        .map_or_else(|| app.app_id.clone(), |p| p.slug.clone());
    if let Err(e) = fabric
        .cms_bridge
        .get_chat_thread(&slug, &thread_id, None, Some(&tenant_id))
    {
        return map_error(e);
    }
    fabric.broadcast_cms_chat_signal(CmsChatSignal::Typing {
        tenant_id,
        app_id,
        thread_id,
        sender_role: ChatSenderRole::Owner,
        is_typing: req.is_typing,
    });
    StatusCode::NO_CONTENT.into_response()
}

async fn owner_seen_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path((app_id, thread_id)): Path<(String, String)>,
) -> Response {
    let tenant_id = match extract_principal_with_permission(&headers, &fabric, "accounts:write") {
        Ok(p) => p.tenant_id,
        Err(e) => return map_error(e),
    };
    let app = match fabric.cms_bridge.get_app(&tenant_id, &app_id) {
        Ok(a) => a,
        Err(e) => return map_error(e),
    };
    let slug = app
        .published
        .as_ref()
        .map_or_else(|| app.app_id.clone(), |p| p.slug.clone());
    match fabric.cms_bridge.mark_chat_thread_seen(
        &slug,
        &thread_id,
        ChatSenderRole::Owner,
        None,
        Some(&tenant_id),
    ) {
        Ok(thread) => {
            fabric.broadcast_cms_chat_signal(CmsChatSignal::Seen {
                tenant_id: thread.tenant_id.clone().unwrap_or(tenant_id),
                app_id,
                thread_id,
                viewer_role: ChatSenderRole::Owner,
            });
            (StatusCode::OK, Json(thread)).into_response()
        }
        Err(e) => map_error(e),
    }
}

async fn owner_status_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path((app_id, thread_id)): Path<(String, String)>,
    Json(req): Json<ThreadStatusRequest>,
) -> Response {
    let tenant_id = match extract_principal_with_permission(&headers, &fabric, "accounts:write") {
        Ok(p) => p.tenant_id,
        Err(e) => return map_error(e),
    };
    match fabric
        .cms_bridge
        .set_chat_thread_status(&tenant_id, &app_id, &thread_id, &req.status)
    {
        Ok(thread) => {
            fabric.broadcast_cms_chat_signal(CmsChatSignal::Status {
                tenant_id: thread.tenant_id.clone().unwrap_or(tenant_id),
                app_id,
                thread_id,
                status: thread.status.clone(),
            });
            (StatusCode::OK, Json(thread)).into_response()
        }
        Err(e) => map_error(e),
    }
}

async fn owner_tags_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path((app_id, thread_id)): Path<(String, String)>,
    Json(req): Json<ThreadTagsRequest>,
) -> Response {
    let tenant_id = match extract_principal_with_permission(&headers, &fabric, "accounts:write") {
        Ok(p) => p.tenant_id,
        Err(e) => return map_error(e),
    };
    match fabric
        .cms_bridge
        .set_chat_thread_tags(&tenant_id, &app_id, &thread_id, &req.tags)
    {
        Ok(thread) => (StatusCode::OK, Json(thread)).into_response(),
        Err(e) => map_error(e),
    }
}

async fn owner_suggest_reply_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path((app_id, thread_id)): Path<(String, String)>,
) -> Response {
    let tenant_id = match extract_principal_with_permission(&headers, &fabric, "accounts:write") {
        Ok(p) => p.tenant_id,
        Err(e) => return map_error(e),
    };
    match fabric
        .cms_bridge
        .suggest_owner_chat_reply(&tenant_id, &app_id, &thread_id)
    {
        Ok((suggested_reply, referenced_pages)) => (
            StatusCode::OK,
            [(header::CACHE_CONTROL, "no-store")],
            Json(json!({
                "suggested_reply": suggested_reply,
                "referenced_pages": referenced_pages,
            })),
        )
            .into_response(),
        Err(e) => map_error(e),
    }
}

async fn visitor_csat_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path((slug, thread_id)): Path<(String, String)>,
    Json(req): Json<CsatRatingRequest>,
) -> Response {
    let (viewer_tenant, _) =
        match verify_published_slug_from_headers(&fabric, &headers, &slug, "cms.chat.presence") {
            Ok(v) => v,
            Err(e) => return map_error(e),
        };
    let visitor_token = extract_visitor_token(&headers, req.visitor_token.as_deref());
    match fabric.cms_bridge.rate_chat_thread(
        &slug,
        &thread_id,
        visitor_token.as_deref(),
        req.rating,
        req.comment.as_deref(),
        viewer_tenant.as_deref(),
    ) {
        Ok(thread) => {
            fabric.broadcast_cms_chat_signal(CmsChatSignal::Csat {
                tenant_id: thread.tenant_id.clone().unwrap_or_default(),
                app_id: thread.app_id.clone(),
                thread_id,
                rating: req.rating,
                comment: thread.csat_comment.clone(),
            });
            (StatusCode::OK, Json(thread)).into_response()
        }
        Err(e) => map_error(e),
    }
}

async fn owner_presence_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(app_id): Path<String>,
    Json(req): Json<OwnerPresenceRequest>,
) -> Response {
    let tenant_id = match extract_principal_with_permission(&headers, &fabric, "accounts:write") {
        Ok(p) => p.tenant_id,
        Err(e) => return map_error(e),
    };
    match fabric
        .cms_bridge
        .set_owner_chat_presence(&tenant_id, &app_id, req.online)
    {
        Ok(()) => {
            fabric.broadcast_cms_chat_signal(CmsChatSignal::Presence {
                tenant_id,
                app_id,
                online: req.online,
            });
            no_store_json(StatusCode::OK, json!({ "online": req.online }))
        }
        Err(e) => map_error(e),
    }
}

async fn visitor_presence_handler(
    State(fabric): State<HeavensFabric>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Response {
    let (viewer_tenant, _) =
        match verify_published_slug_from_headers(&fabric, &headers, &slug, "cms.chat.presence") {
            Ok(v) => v,
            Err(e) => return map_error(e),
        };
    match fabric
        .cms_bridge
        .get_owner_chat_presence(&slug, viewer_tenant.as_deref())
    {
        Ok(online) => no_store_json(StatusCode::OK, json!({ "online": online })),
        Err(e) => map_error(e),
    }
}
