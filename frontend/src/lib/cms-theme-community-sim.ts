// [LAYER: UI]
import type {
  CmsThemeManifest,
  ThemeCommunityDetail,
  ThemeCommunitySummary,
  ThemeReviewRecord,
  ThemeVoteKind,
} from "./cms-theme-catalog-types.ts";

interface SimBucket {
  votes: Map<string, ThemeVoteKind>;
  favorites: Set<string>;
  reviews: ThemeReviewRecord[];
  helpfulVoters: Map<string, Set<string>>;
}

interface SerializedCommunityLedger {
  nextSeq: number;
  buckets: Record<
    string,
    {
      votes: Record<string, ThemeVoteKind>;
      favorites: string[];
      reviews: ThemeReviewRecord[];
      helpfulVoters: Record<string, string[]>;
    }
  >;
}

const STORAGE_KEY = "galxai_theme_community_v1";
let nextCommentSeq = 1;
const memoryBuckets = new Map<string, SimBucket>();

function loadFromStorageIfAvailable(): void {
  if (typeof window === "undefined" || !window.localStorage) return;
  if (memoryBuckets.size > 0) return;
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return;
    const parsed = JSON.parse(raw) as SerializedCommunityLedger;
    nextCommentSeq = Math.max(1, parsed.nextSeq || 1);
    for (const [themeId, b] of Object.entries(parsed.buckets ?? {})) {
      memoryBuckets.set(themeId, {
        votes: new Map(Object.entries(b.votes ?? {})),
        favorites: new Set(b.favorites ?? []),
        reviews: Array.isArray(b.reviews) ? b.reviews : [],
        helpfulVoters: new Map(
          Object.entries(b.helpfulVoters ?? {}).map(([cid, list]) => [cid, new Set(list)]),
        ),
      });
    }
  } catch {
    // Ignore malformed localStorage cache
  }
}

function persistToStorageIfAvailable(): void {
  if (typeof window === "undefined" || !window.localStorage) return;
  try {
    const payload: SerializedCommunityLedger = {
      nextSeq: nextCommentSeq,
      buckets: {},
    };
    for (const [themeId, bucket] of memoryBuckets.entries()) {
      payload.buckets[themeId] = {
        votes: Object.fromEntries(bucket.votes.entries()),
        favorites: Array.from(bucket.favorites),
        reviews: bucket.reviews,
        helpfulVoters: Object.fromEntries(
          Array.from(bucket.helpfulVoters.entries()).map(([cid, set]) => [cid, Array.from(set)]),
        ),
      };
    }
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(payload));
  } catch {
    // Ignore quota errors
  }
}

function getBucket(themeId: string): SimBucket {
  loadFromStorageIfAvailable();
  let b = memoryBuckets.get(themeId);
  if (!b) {
    b = {
      votes: new Map(),
      favorites: new Set(),
      reviews: [],
      helpfulVoters: new Map(),
    };
    memoryBuckets.set(themeId, b);
  }
  return b;
}

export function resetThemeCommunitySim(): void {
  memoryBuckets.clear();
  nextCommentSeq = 1;
  if (typeof window !== "undefined" && window.localStorage) {
    window.localStorage.removeItem(STORAGE_KEY);
  }
}

export function buildSummaryFromBucket(
  themeId: string,
  bucket: SimBucket | undefined,
  viewerTenantId?: string,
): ThemeCommunitySummary {
  if (!bucket) {
    return {
      theme_id: themeId,
      likes: 0,
      dislikes: 0,
      favorites_count: 0,
      review_count: 0,
      comment_count: 0,
      avg_rating_milli: 0,
      rating_histogram: [0, 0, 0, 0, 0],
      viewer_vote: "none",
      viewer_favorited: false,
    };
  }
  let likes = 0;
  let dislikes = 0;
  for (const v of bucket.votes.values()) {
    if (v === "like") likes += 1;
    else if (v === "dislike") dislikes += 1;
  }
  const hist = [0, 0, 0, 0, 0];
  let ratingSum = 0;
  let reviewCount = 0;
  for (const r of bucket.reviews) {
    if (typeof r.rating === "number" && r.rating >= 1 && r.rating <= 5) {
      hist[r.rating - 1] += 1;
      ratingSum += r.rating;
      reviewCount += 1;
    }
  }
  const viewer = viewerTenantId?.trim() || undefined;
  return {
    theme_id: themeId,
    likes,
    dislikes,
    favorites_count: bucket.favorites.size,
    review_count: reviewCount,
    comment_count: bucket.reviews.length,
    avg_rating_milli: reviewCount === 0 ? 0 : Math.round((ratingSum * 1000) / reviewCount),
    rating_histogram: hist,
    viewer_vote: viewer ? (bucket.votes.get(viewer) ?? "none") : "none",
    viewer_favorited: viewer ? bucket.favorites.has(viewer) : false,
  };
}

export function getCommunitySummariesSim(
  viewerTenantId?: string,
): Record<string, ThemeCommunitySummary> {
  loadFromStorageIfAvailable();
  const out: Record<string, ThemeCommunitySummary> = {};
  for (const [themeId, bucket] of memoryBuckets.entries()) {
    out[themeId] = buildSummaryFromBucket(themeId, bucket, viewerTenantId);
  }
  return out;
}

export function setThemeVoteSim(
  themeId: string,
  tenantId: string,
  vote: ThemeVoteKind,
): ThemeCommunitySummary {
  const bucket = getBucket(themeId);
  if (vote === "none") bucket.votes.delete(tenantId);
  else bucket.votes.set(tenantId, vote);
  persistToStorageIfAvailable();
  return buildSummaryFromBucket(themeId, bucket, tenantId);
}

export function setThemeFavoriteSim(
  themeId: string,
  tenantId: string,
  favorited: boolean,
): ThemeCommunitySummary {
  const bucket = getBucket(themeId);
  if (favorited) bucket.favorites.add(tenantId);
  else bucket.favorites.delete(tenantId);
  persistToStorageIfAvailable();
  return buildSummaryFromBucket(themeId, bucket, tenantId);
}

export function listFavoriteThemesSim(
  allThemes: CmsThemeManifest[],
  tenantId: string,
): { favorite_theme_ids: string[]; themes: CmsThemeManifest[] } {
  loadFromStorageIfAvailable();
  const favIds = new Set<string>();
  for (const [themeId, bucket] of memoryBuckets.entries()) {
    if (bucket.favorites.has(tenantId)) favIds.add(themeId);
  }
  return {
    favorite_theme_ids: [...favIds].sort(),
    themes: allThemes.filter((t) => favIds.has(t.theme_id)),
  };
}

export function addThemeReviewSim(
  themeId: string,
  tenantId: string,
  req: {
    rating?: number;
    headline?: string;
    body: string;
    author_label?: string;
    parent_comment_id?: string;
  },
): ThemeReviewRecord {
  const body = req.body.trim();
  if (!body || body.length > 2000) {
    throw new Error("Review or comment body must be between 1 and 2000 characters");
  }
  if (req.rating !== undefined && (!Number.isInteger(req.rating) || req.rating < 1 || req.rating > 5)) {
    throw new Error("Rating must be between 1 and 5");
  }
  const bucket = getBucket(themeId);
  const parentId = req.parent_comment_id?.trim() || undefined;
  if (parentId) {
    if (req.rating !== undefined) {
      throw new Error("Replies cannot include a star rating");
    }
    if (!bucket.reviews.some((r) => r.comment_id === parentId)) {
      throw new Error(`Parent comment '${parentId}' not found`);
    }
  }
  const record: ThemeReviewRecord = {
    comment_id: `sim_cmt_${nextCommentSeq++}`,
    theme_id: themeId,
    tenant_id: tenantId,
    author_label: req.author_label?.trim() || tenantId,
    author_role: "tenant_owner",
    rating: req.rating ?? null,
    headline: req.headline?.trim() || null,
    body,
    parent_comment_id: parentId ?? null,
    helpful_count: 0,
    created_at: new Date().toISOString(),
  };
  bucket.reviews.unshift(record);
  persistToStorageIfAvailable();
  return record;
}

export function toggleCommentHelpfulSim(
  themeId: string,
  tenantId: string,
  commentId: string,
): ThemeReviewRecord {
  const bucket = getBucket(themeId);
  const idx = bucket.reviews.findIndex((r) => r.comment_id === commentId);
  if (idx === -1) throw new Error(`Comment '${commentId}' not found`);
  let voters = bucket.helpfulVoters.get(commentId);
  if (!voters) {
    voters = new Set();
    bucket.helpfulVoters.set(commentId, voters);
  }
  if (voters.has(tenantId)) voters.delete(tenantId);
  else voters.add(tenantId);
  bucket.reviews[idx] = { ...bucket.reviews[idx], helpful_count: voters.size };
  persistToStorageIfAvailable();
  return bucket.reviews[idx];
}

export function deleteThemeCommentSim(
  themeId: string,
  tenantId: string,
  commentId: string,
): void {
  const bucket = getBucket(themeId);
  const target = bucket.reviews.find((r) => r.comment_id === commentId);
  if (!target) throw new Error(`Comment '${commentId}' not found`);
  if (target.tenant_id !== tenantId) {
    throw new Error("Only the authoring tenant may delete this comment");
  }
  const doomed = new Set<string>([commentId]);
  let changed = true;
  while (changed) {
    changed = false;
    for (const r of bucket.reviews) {
      if (r.parent_comment_id && doomed.has(r.parent_comment_id) && !doomed.has(r.comment_id)) {
        doomed.add(r.comment_id);
        changed = true;
      }
    }
  }
  bucket.reviews = bucket.reviews.filter((r) => !doomed.has(r.comment_id));
  for (const id of doomed) bucket.helpfulVoters.delete(id);
  persistToStorageIfAvailable();
}

export function getThemeCommunityDetailSim(
  themeId: string,
  viewerTenantId: string | undefined,
  similarThemeIds: string[],
): ThemeCommunityDetail {
  loadFromStorageIfAvailable();
  const bucket = memoryBuckets.get(themeId);
  return {
    summary: buildSummaryFromBucket(themeId, bucket, viewerTenantId),
    reviews: bucket ? [...bucket.reviews] : [],
    similar_theme_ids: similarThemeIds,
  };
}
