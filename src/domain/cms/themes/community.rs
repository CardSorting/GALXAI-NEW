// [LAYER: DOMAIN]
//! Community engagement domain models for theme likes/dislikes, favorites, star ratings,
//! and threaded comments/reviews (0% I/O).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Per-tenant upvote / downvote reaction on a marketplace theme.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeVoteKind {
    #[default]
    None,
    Like,
    Dislike,
}

/// Verified tenant review or threaded discussion comment attached to a marketplace theme.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeReviewRecord {
    pub comment_id: String,
    pub theme_id: String,
    pub tenant_id: String,
    pub author_label: String,
    pub author_role: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rating: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headline: Option<String>,
    pub body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_comment_id: Option<String>,
    #[serde(default)]
    pub helpful_count: u64,
    pub created_at: DateTime<Utc>,
}

/// Aggregate social engagement summary + caller's personal reaction/favorite flags.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeCommunitySummary {
    pub theme_id: String,
    pub likes: u64,
    pub dislikes: u64,
    pub favorites_count: u64,
    pub review_count: u64,
    pub comment_count: u64,
    /// Average star rating scaled by 1000 (e.g. 4750 = 4.75 stars).
    pub avg_rating_milli: u32,
    /// Counts for `[1★, 2★, 3★, 4★, 5★]`.
    pub rating_histogram: [u64; 5],
    pub viewer_vote: ThemeVoteKind,
    pub viewer_favorited: bool,
}
