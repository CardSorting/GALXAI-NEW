// [LAYER: DOMAIN]
//! Command & pagination DTOs for marketplace theme reactions, favorites, and reviews (0% I/O).

use serde::{Deserialize, Serialize};

use crate::domain::cms::themes::community::ThemeVoteKind;

/// Command to set or clear the caller's Like / Dislike reaction on a theme.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetThemeReactionRequest {
    pub vote: ThemeVoteKind,
}

/// Command to bookmark or unbookmark a theme into the caller's saved favorites list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetThemeFavoriteRequest {
    pub favorited: bool,
}

/// Command to publish a star review (1-5), standalone comment, or threaded reply on a theme.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateThemeReviewRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rating: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headline: Option<String>,
    pub body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_comment_id: Option<String>,
}
