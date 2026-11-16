// [LAYER: DOMAIN]
//! Command & outcome DTOs for Messenger live chat operations (0% I/O).

use serde::{Deserialize, Serialize};

use crate::domain::cms::chat::{ChatSenderRole, CmsChatMessage, CmsChatThread};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PostChatOutcome {
    pub thread: CmsChatThread,
    pub message: CmsChatMessage,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_reply: Option<CmsChatMessage>,
}

/// Command payload for posting a visitor message, owner reply, or private internal note.
#[derive(Debug, Clone, Default)]
pub struct PostChatMessageInput<'a> {
    pub slug: &'a str,
    pub thread_id: Option<&'a str>,
    pub visitor_secret: Option<&'a str>,
    pub sender_role: ChatSenderRole,
    pub sender_name: Option<&'a str>,
    pub visitor_email: Option<&'a str>,
    pub visitor_locale: Option<&'a str>,
    pub source_page: Option<&'a str>,
    pub topic: Option<&'a str>,
    pub visited_pages: Option<&'a [String]>,
    pub is_internal: bool,
    pub body: &'a str,
    pub owner_tenant_id: Option<&'a str>,
}
