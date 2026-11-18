// [LAYER: DOMAIN]
//! Response & pagination DTOs for theme marketplace listings and community threads (0% I/O).

use serde::{Deserialize, Serialize};

use crate::domain::cms::themes::community::{ThemeCommunitySummary, ThemeReviewRecord};
use crate::domain::cms::themes::manifest::ThemeManifest;

/// Standard server-side pagination envelope for marketplace browsing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemePaginationMeta {
    pub page: usize,
    pub per_page: usize,
    pub total_items: usize,
    pub total_pages: usize,
    pub has_next: bool,
    pub has_prev: bool,
}

/// Complete community state for a single theme detail page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeCommunityDetail {
    pub summary: ThemeCommunitySummary,
    pub reviews: Vec<ThemeReviewRecord>,
    pub similar_theme_ids: Vec<String>,
}

/// Caller's saved favorite themes list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeFavoriteListResponse {
    pub favorite_theme_ids: Vec<String>,
    pub themes: Vec<ThemeManifest>,
}
