// [LAYER: INFRASTRUCTURE]
//! R2-backed persistence and redaction adapter for marketplace theme community
//! interactions (likes/dislikes, saved favorites, star reviews, threaded comments, helpful votes).

use std::collections::{BTreeMap, BTreeSet, HashSet};

use chrono::Utc;
use heav3ns_micro::parser::DeterministicSecretRedactor;
use serde::{Deserialize, Serialize};

use crate::domain::types::{
    CreateThemeReviewRequest, FabricError, ThemeCommunityDetail, ThemeCommunitySummary,
    ThemeReviewRecord, ThemeVoteKind,
};
use crate::plumbing::sync::SharedState;
use crate::storage::R2ObjectStore;

const COMMUNITY_LEDGER_KEY: &str = "cms/themes/_community/ledger.json";
const MAX_COMMENT_BODY_CHARS: usize = 2000;
const MAX_HEADLINE_CHARS: usize = 140;
const MAX_AUTHOR_LABEL_CHARS: usize = 64;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct ThemeCommunityBucket {
    #[serde(default)]
    votes: BTreeMap<String, ThemeVoteKind>,
    #[serde(default)]
    favorites: BTreeSet<String>,
    #[serde(default)]
    reviews: Vec<ThemeReviewRecord>,
    #[serde(default)]
    helpful_voters: BTreeMap<String, BTreeSet<String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct ThemeCommunityLedger {
    #[serde(default)]
    next_seq: u64,
    #[serde(default)]
    buckets: BTreeMap<String, ThemeCommunityBucket>,
}

/// Thread-safe R2-persisted store managing social reactions, bookmarks, and threaded reviews.
#[derive(Clone)]
pub(crate) struct ThemeCommunityState {
    cache: SharedState<Option<ThemeCommunityLedger>>,
}

impl Default for ThemeCommunityState {
    fn default() -> Self {
        Self {
            cache: SharedState::new(None),
        }
    }
}

impl ThemeCommunityState {
    fn read_ledger(&self, r2: &R2ObjectStore, bypass_cache: bool) -> ThemeCommunityLedger {
        if !bypass_cache {
            if let Some(cached) = self.cache.read().as_ref() {
                return cached.clone();
            }
        }
        let loaded = r2
            .get_bytes(COMMUNITY_LEDGER_KEY)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<ThemeCommunityLedger>(&bytes).ok())
            .unwrap_or_default();
        *self.cache.write() = Some(loaded.clone());
        loaded
    }

    fn write_ledger(&self, r2: &R2ObjectStore, ledger: ThemeCommunityLedger) {
        if let Ok(bytes) = serde_json::to_vec(&ledger) {
            r2.put_bytes(COMMUNITY_LEDGER_KEY, bytes);
        }
        *self.cache.write() = Some(ledger);
    }

    fn build_summary(
        theme_id: &str,
        bucket: Option<&ThemeCommunityBucket>,
        viewer_tenant_id: Option<&str>,
    ) -> ThemeCommunitySummary {
        let Some(bucket) = bucket else {
            return ThemeCommunitySummary {
                theme_id: theme_id.to_string(),
                ..Default::default()
            };
        };

        let mut likes = 0u64;
        let mut dislikes = 0u64;
        for vote in bucket.votes.values() {
            match vote {
                ThemeVoteKind::Like => likes += 1,
                ThemeVoteKind::Dislike => dislikes += 1,
                ThemeVoteKind::None => {}
            }
        }

        let mut histogram = [0u64; 5];
        let mut rating_sum = 0u64;
        let mut review_count = 0u64;
        for rev in &bucket.reviews {
            if let Some(stars) = rev.rating {
                if (1..=5).contains(&stars) {
                    histogram[(stars - 1) as usize] += 1;
                    rating_sum += u64::from(stars);
                    review_count += 1;
                }
            }
        }
        let avg_rating_milli = if review_count == 0 {
            0
        } else {
            ((rating_sum * 1000) / review_count) as u32
        };

        let viewer_trimmed = viewer_tenant_id.map(str::trim).filter(|s| !s.is_empty());
        let viewer_vote = viewer_trimmed
            .and_then(|tid| bucket.votes.get(tid).copied())
            .unwrap_or(ThemeVoteKind::None);
        let viewer_favorited = viewer_trimmed
            .map(|tid| bucket.favorites.contains(tid))
            .unwrap_or(false);

        ThemeCommunitySummary {
            theme_id: theme_id.to_string(),
            likes,
            dislikes,
            favorites_count: bucket.favorites.len() as u64,
            review_count,
            comment_count: bucket.reviews.len() as u64,
            avg_rating_milli,
            rating_histogram: histogram,
            viewer_vote,
            viewer_favorited,
        }
    }

    pub(crate) fn set_vote(
        &self,
        r2: &R2ObjectStore,
        bypass_cache: bool,
        tenant_id: &str,
        theme_id: &str,
        vote: ThemeVoteKind,
    ) -> ThemeCommunitySummary {
        let mut ledger = self.read_ledger(r2, bypass_cache);
        let bucket = ledger.buckets.entry(theme_id.to_string()).or_default();
        match vote {
            ThemeVoteKind::None => {
                bucket.votes.remove(tenant_id);
            }
            ThemeVoteKind::Like | ThemeVoteKind::Dislike => {
                bucket.votes.insert(tenant_id.to_string(), vote);
            }
        }
        let summary = Self::build_summary(theme_id, Some(bucket), Some(tenant_id));
        self.write_ledger(r2, ledger);
        summary
    }

    pub(crate) fn set_favorite(
        &self,
        r2: &R2ObjectStore,
        bypass_cache: bool,
        tenant_id: &str,
        theme_id: &str,
        favorited: bool,
    ) -> ThemeCommunitySummary {
        let mut ledger = self.read_ledger(r2, bypass_cache);
        let bucket = ledger.buckets.entry(theme_id.to_string()).or_default();
        if favorited {
            bucket.favorites.insert(tenant_id.to_string());
        } else {
            bucket.favorites.remove(tenant_id);
        }
        let summary = Self::build_summary(theme_id, Some(bucket), Some(tenant_id));
        self.write_ledger(r2, ledger);
        summary
    }

    pub(crate) fn list_favorite_theme_ids(
        &self,
        r2: &R2ObjectStore,
        bypass_cache: bool,
        tenant_id: &str,
        visible_theme_ids: &HashSet<String>,
    ) -> Vec<String> {
        let ledger = self.read_ledger(r2, bypass_cache);
        ledger
            .buckets
            .iter()
            .filter(|(theme_id, bucket)| {
                visible_theme_ids.contains(*theme_id) && bucket.favorites.contains(tenant_id)
            })
            .map(|(theme_id, _)| theme_id.clone())
            .collect()
    }

    pub(crate) fn add_review(
        &self,
        r2: &R2ObjectStore,
        bypass_cache: bool,
        tenant_id: &str,
        theme_id: &str,
        author_role: &str,
        req: CreateThemeReviewRequest,
    ) -> Result<ThemeReviewRecord, FabricError> {
        let body_trimmed = req.body.trim();
        if body_trimmed.is_empty() || body_trimmed.chars().count() > MAX_COMMENT_BODY_CHARS {
            return Err(FabricError::BadRequest(format!(
                "review or comment body must be between 1 and {MAX_COMMENT_BODY_CHARS} characters"
            )));
        }

        if let Some(stars) = req.rating {
            if !(1..=5).contains(&stars) {
                return Err(FabricError::BadRequest(
                    "rating must be an integer between 1 and 5".to_string(),
                ));
            }
        }

        let parent_id = req
            .parent_comment_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if parent_id.is_some() && req.rating.is_some() {
            return Err(FabricError::BadRequest(
                "threaded replies cannot include a top-level star rating".to_string(),
            ));
        }

        let headline = req
            .headline
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| {
                if s.chars().count() > MAX_HEADLINE_CHARS {
                    Err(FabricError::BadRequest(format!(
                        "review headline cannot exceed {MAX_HEADLINE_CHARS} characters"
                    )))
                } else {
                    Ok(DeterministicSecretRedactor::redact(s))
                }
            })
            .transpose()?;

        let author_label_raw = req
            .author_label
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(tenant_id);
        if author_label_raw.chars().count() > MAX_AUTHOR_LABEL_CHARS {
            return Err(FabricError::BadRequest(format!(
                "author_label cannot exceed {MAX_AUTHOR_LABEL_CHARS} characters"
            )));
        }
        let author_label = DeterministicSecretRedactor::redact(author_label_raw);
        let safe_body = DeterministicSecretRedactor::redact(body_trimmed);

        let mut ledger = self.read_ledger(r2, bypass_cache);
        let bucket_existing = ledger.buckets.get(theme_id);
        if let Some(ref pid) = parent_id {
            let parent_exists = bucket_existing
                .map(|b| b.reviews.iter().any(|r| &r.comment_id == pid))
                .unwrap_or(false);
            if !parent_exists {
                return Err(FabricError::NotFound(format!(
                    "parent comment '{pid}' not found on theme '{theme_id}'"
                )));
            }
        }

        ledger.next_seq = ledger.next_seq.saturating_add(1);
        let comment_id = format!("cmt_{}", ledger.next_seq);
        let record = ThemeReviewRecord {
            comment_id,
            theme_id: theme_id.to_string(),
            tenant_id: tenant_id.to_string(),
            author_label,
            author_role: DeterministicSecretRedactor::redact(author_role.trim()),
            rating: req.rating,
            headline,
            body: safe_body,
            parent_comment_id: parent_id,
            helpful_count: 0,
            created_at: Utc::now(),
        };

        let bucket = ledger.buckets.entry(theme_id.to_string()).or_default();
        bucket.reviews.push(record.clone());
        self.write_ledger(r2, ledger);
        Ok(record)
    }

    pub(crate) fn toggle_helpful(
        &self,
        r2: &R2ObjectStore,
        bypass_cache: bool,
        tenant_id: &str,
        theme_id: &str,
        comment_id: &str,
    ) -> Result<ThemeReviewRecord, FabricError> {
        let mut ledger = self.read_ledger(r2, bypass_cache);
        let Some(bucket) = ledger.buckets.get_mut(theme_id) else {
            return Err(FabricError::NotFound(format!(
                "comment '{comment_id}' not found on theme '{theme_id}'"
            )));
        };
        let Some(pos) = bucket
            .reviews
            .iter()
            .position(|r| r.comment_id == comment_id)
        else {
            return Err(FabricError::NotFound(format!(
                "comment '{comment_id}' not found on theme '{theme_id}'"
            )));
        };

        let voters = bucket
            .helpful_voters
            .entry(comment_id.to_string())
            .or_default();
        if voters.contains(tenant_id) {
            voters.remove(tenant_id);
        } else {
            voters.insert(tenant_id.to_string());
        }
        let count = voters.len() as u64;
        bucket.reviews[pos].helpful_count = count;
        let updated = bucket.reviews[pos].clone();
        self.write_ledger(r2, ledger);
        Ok(updated)
    }

    pub(crate) fn delete_comment(
        &self,
        r2: &R2ObjectStore,
        bypass_cache: bool,
        tenant_id: &str,
        theme_id: &str,
        comment_id: &str,
    ) -> Result<(), FabricError> {
        let mut ledger = self.read_ledger(r2, bypass_cache);
        let Some(bucket) = ledger.buckets.get_mut(theme_id) else {
            return Err(FabricError::NotFound(format!(
                "comment '{comment_id}' not found on theme '{theme_id}'"
            )));
        };
        let Some(target) = bucket.reviews.iter().find(|r| r.comment_id == comment_id) else {
            return Err(FabricError::NotFound(format!(
                "comment '{comment_id}' not found on theme '{theme_id}'"
            )));
        };
        if target.tenant_id != tenant_id {
            return Err(FabricError::Forbidden(
                "only the authoring tenant may delete this review or comment".to_string(),
            ));
        }

        // Remove target comment and any nested replies rooted beneath it.
        let mut doomed = HashSet::new();
        doomed.insert(comment_id.to_string());
        loop {
            let prev = doomed.len();
            for rev in &bucket.reviews {
                if let Some(ref pid) = rev.parent_comment_id {
                    if doomed.contains(pid) {
                        doomed.insert(rev.comment_id.clone());
                    }
                }
            }
            if doomed.len() == prev {
                break;
            }
        }
        bucket.reviews.retain(|r| !doomed.contains(&r.comment_id));
        for id in &doomed {
            bucket.helpful_voters.remove(id);
        }
        self.write_ledger(r2, ledger);
        Ok(())
    }

    pub(crate) fn get_detail(
        &self,
        r2: &R2ObjectStore,
        bypass_cache: bool,
        viewer_tenant_id: Option<&str>,
        theme_id: &str,
    ) -> ThemeCommunityDetail {
        let ledger = self.read_ledger(r2, bypass_cache);
        let bucket = ledger.buckets.get(theme_id);
        let summary = Self::build_summary(theme_id, bucket, viewer_tenant_id);
        let mut reviews = bucket.map(|b| b.reviews.clone()).unwrap_or_default();
        reviews.sort_by(|a, b| {
            b.created_at
                .cmp(&a.created_at)
                .then_with(|| b.comment_id.cmp(&a.comment_id))
        });
        ThemeCommunityDetail {
            summary,
            reviews,
            similar_theme_ids: Vec::new(),
        }
    }

    pub(crate) fn get_summaries(
        &self,
        r2: &R2ObjectStore,
        bypass_cache: bool,
        viewer_tenant_id: Option<&str>,
        visible_theme_ids: &HashSet<String>,
    ) -> BTreeMap<String, ThemeCommunitySummary> {
        let ledger = self.read_ledger(r2, bypass_cache);
        let mut out = BTreeMap::new();
        for (theme_id, bucket) in &ledger.buckets {
            if !visible_theme_ids.contains(theme_id) {
                continue;
            }
            out.insert(
                theme_id.clone(),
                Self::build_summary(theme_id, Some(bucket), viewer_tenant_id),
            );
        }
        out
    }
}
