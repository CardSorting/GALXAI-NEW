// [LAYER: UI]

export type ProviderKind = "OpenAI" | "Anthropic" | "Gemini" | "Local" | "Mock";

export type Capability =
  | "Reasoning"
  | "LowLatency"
  | "ToolsAndCode"
  | "Streaming"
  | "Vision"
  | "LongContext";

export type SelectionPolicy = "LeastLoaded" | "RoundRobin" | { ProviderPreference: ProviderKind[] };

export type RunStatus = "Queued" | "Claimed" | "Streaming" | "Succeeded" | "Failed";

export type ChatMode = "build" | "ask" | "plan";

export interface ModelEvidence {
  model_id: string;
  capabilities: Capability[];
  verified_at: string;
  expires_at?: string | null;
}

export interface ShardRecord {
  shard_id: string;
  tenant_id: string;
  provider: ProviderKind;
  max_concurrency: number;
  active_leases: number;
  healthy: boolean;
  model_evidence: ModelEvidence[];
  created_at: string;
}

export interface ShardRegistrationRequest {
  shard_id: string;
  provider: ProviderKind;
  api_key: string;
  max_concurrency: number;
  model_evidence: ModelEvidence[];
  provider_config?: Record<string, string>;
}

export interface WorkloadPool {
  pool_id: string;
  tenant_id: string;
  name: string;
  required_capabilities: Capability[];
  supported_models: string[];
  shard_ids: string[];
  policy: SelectionPolicy;
  max_pool_concurrency: number;
}

export interface PoolRegistrationRequest {
  pool_id: string;
  name: string;
  required_capabilities: Capability[];
  supported_models: string[];
  shard_ids: string[];
  policy: SelectionPolicy;
  max_pool_concurrency: number;
}

export type ChatMessagePart =
  | { type: "text"; text: string }
  | { type: "image_url"; image_url: { url: string } };

export interface ChatMessage {
  role: "user" | "assistant" | "system";
  content: string;
  parts?: ChatMessagePart[];
}

export interface RunSubmissionRequest {
  model: string;
  provider?: ProviderKind | null;
  pool_id?: string | null;
  required_capabilities: Capability[];
  input: ChatMessage[];
  stream: boolean;
}

export interface RunSubmissionResponse {
  run_id: string;
  status: string;
  run_status: RunStatus;
  status_url: string;
  events_url: string;
  result_url: string;
}

export interface RunEvent {
  id: number;
  event: string;
  data: Record<string, unknown>;
  created_at: string;
}

export interface TokenUsage {
  prompt_tokens: number;
  completion_tokens: number;
  total_tokens: number;
}

export interface ExecutionResult {
  run_id: string;
  model: string;
  provider: ProviderKind;
  shard_id: string;
  pool_id: string;
  output_text: string;
  usage: TokenUsage;
  latency_ms: number;
  cache_hit: boolean;
}

export interface RunManifest {
  run_id: string;
  tenant_id: string;
  model: string;
  provider: ProviderKind;
  shard_id: string;
  pool_id: string;
  result_checksum_sha256: string;
  usage: TokenUsage;
  created_at: string;
}

export interface UsageAttribution {
  run_id: string;
  tenant_id: string;
  shard_id: string;
  provider: ProviderKind;
  model: string;
  prompt_tokens: number;
  completion_tokens: number;
  total_tokens: number;
  recorded_at: string;
}

export interface JoyRideStats {
  hits: number;
  misses: number;
  entries: number;
  tokens_saved: number;
}

export interface EfficiencyMetrics {
  single_flight_coalesced: number;
  compression_ratio_avg: number;
  cas_dedup_bytes: number;
}

export interface CacheStatsResponse {
  cache: JoyRideStats;
  efficiency: EfficiencyMetrics;
}

export interface CompressionResult {
  original_chars: number;
  compressed_chars: number;
  estimated_tokens_saved: number;
  compressed_text: string;
}

export interface CasBlob {
  hash: string;
  size_bytes: number;
  content_preview: string;
  created_at: string;
}

export interface AppFile {
  path: string;
  content: string;
  language: "html" | "css" | "tsx" | "json";
  readOnly?: boolean;
  layer?: "press-core" | "micro-overlay" | "react-client";
}

export interface FileAction {
  path: string;
  action: "created" | "updated";
  summary: string;
}

export interface SelectedElementTarget {
  tag: string;
  text: string;
  classes: string;
  selector: string;
}

export interface PromptAttachment {
  id: string;
  name: string;
  kind: "image" | "file";
  sizeLabel: string;
  textPreview?: string;
  dataUrl?: string;
  mimeType?: string;
}

export interface PublishedState {
  isPublished: boolean;
  publishTarget: "heav3ns-press";
  microEngine: "heav3ns-micro";
  microRevision?: number;
  slug: string;
  domain?: string;
  publishedUrl?: string;
  visibility: "public" | "workspace" | "private";
  customDomain?: string;
  publishedAt?: string;
}

export interface AppVersion {
  version: number;
  prompt: string;
  files: AppFile[];
  created_at: string;
  run_id: string;
  model: string;
  shard_id?: string;
  bookmarked?: boolean;
}

export interface BuilderMessage {
  id: string;
  role: "user" | "assistant";
  mode: ChatMode;
  content: string;
  fileActions?: FileAction[];
  targetElement?: SelectedElementTarget | null;
  attachments?: PromptAttachment[];
  version?: number;
  status?: RunStatus;
  run_id?: string;
  model?: string;
  shard_id?: string;
  provider?: ProviderKind;
  pool_id?: string | null;
  events?: RunEvent[];
  result?: ExecutionResult;
  manifest?: RunManifest;
  created_at: string;
}

export interface BuilderApp {
  id: string;
  name: string;
  description: string;
  model: string;
  pool_id: string | null;
  files: AppFile[];
  versions: AppVersion[];
  activeVersion: number;
  messages: BuilderMessage[];
  status: RunStatus;
  knowledge?: string;
  published?: PublishedState;
  created_at: string;
  updated_at: string;
}

export interface RunSessionItem {
  run_id: string;
  title: string;
  prompt: string;
  model: string;
  pool_id?: string | null;
  required_capabilities: Capability[];
  status: RunStatus;
  provider?: ProviderKind;
  shard_id?: string;
  output_text: string;
  events: RunEvent[];
  result?: ExecutionResult;
  manifest?: RunManifest;
  created_at: string;
}

export type NavSection =
  | "landing"
  | "home"
  | "marketplace"
  | "workspace"
  | "shards"
  | "ledger"
  | "settings";

export type ConnectionMode = "auto" | "live" | "simulation";

export type CmsSectionBlock =
  | {
      id: string;
      type: "stats";
      heading: string;
      items: { label: string; value: string }[];
    }
  | {
      id: string;
      type: "cards";
      heading: string;
      items: { title: string; tag: string; description: string }[];
    }
  | {
      id: string;
      type: "faq";
      heading: string;
      items: { question: string; answer: string }[];
    }
  | {
      id: string;
      type: "cta";
      heading: string;
      subtext: string;
      buttonLabel: string;
    }
  | {
      id: string;
      type: "links";
      heading: string;
      handle?: string;
      bio?: string;
      items: BioLinkItem[];
    }
  | {
      id: string;
      type: "testimonials";
      heading: string;
      items: { quote: string; author: string; role?: string }[];
    }
  | {
      id: string;
      type: "timeline";
      heading: string;
      items: { phase: string; title: string; description: string }[];
    }
  | {
      id: string;
      type: "gallery";
      heading: string;
      items: { title: string; caption: string; aspect?: string }[];
    }
  | {
      id: string;
      type: "pricing_tiers";
      heading: string;
      items: {
        name: string;
        price: string;
        period?: string;
        badge?: string;
        features: string[];
        ctaLabel?: string;
      }[];
    }
  | {
      id: string;
      type: "feature_split";
      heading: string;
      eyebrow?: string;
      title: string;
      description: string;
      bullets: string[];
    };

export interface ThemeUserOverrides {
  site_title?: string;
  subtitle?: string;
  accent?: string;
  accent_secondary?: string;
  accent_solid?: string;
  bg?: string;
  surface?: string;
  text?: string;
  muted?: string;
  surface_mode?: string;
  accent_key?: string;
  font_preset?: string;
  radius_preset?: string;
  layout_mode?: string;
  header_style?: string;
  footer_style?: string;
  density?: string;
  default_locale?: string;
  enabled_locales?: string[];
}

export interface SiteThemeSnapshot {
  revision: number;
  theme_id: string;
  theme_version: string;
  schema_version: number;
  overrides: ThemeUserOverrides;
  captured_at: string;
}

export interface SiteThemeBinding {
  theme_id: string;
  theme_version: string;
  schema_version: number;
  overrides: ThemeUserOverrides;
  applied_at: string;
  rollback_history?: SiteThemeSnapshot[];
}

export interface BioLinkItem {
  id: string;
  platform: string;
  label: string;
  handle?: string;
  href: string;
}

export interface CmsDailyVisitBucket {
  date: string;
  visits: number;
  clicks: number;
}

export interface CmsSiteAnalytics {
  app_id: string;
  slug: string;
  total_visits: number;
  unique_visitors: number;
  bio_visits: number;
  total_link_clicks: number;
  page_views: Record<string, number>;
  link_clicks: Record<string, number>;
  daily_visits: CmsDailyVisitBucket[];
  referrer_counts: Record<string, number>;
  channel_counts?: Record<string, number>;
  updated_at: string;
}

export interface CmsChatMessage {
  id: string;
  thread_id: string;
  sender_role: "visitor" | "owner";
  sender_name: string;
  body: string;
  is_internal?: boolean;
  created_at: string;
}

export interface CmsChatThread {
  thread_id: string;
  app_id: string;
  slug: string;
  visitor_name: string;
  visitor_email?: string;
  visitor_locale?: string;
  source_page?: string;
  topic?: string;
  visited_pages?: string[];
  tags?: string[];
  status?: "open" | "resolved";
  csat_rating?: number;
  csat_comment?: string;
  last_message_preview: string;
  unread_owner_count: number;
  unread_visitor_count: number;
  created_at: string;
  updated_at: string;
}

export type CmsNavPlacement = "auto" | "header" | "footer" | "hidden";

export interface CmsPageTranslation {
  title: string;
  badge: string;
  summary: string;
  body: string[];
}

export interface CmsPageOverlay {
  slug: string;
  title: string;
  badge: string;
  summary: string;
  body: string[];
  sections?: CmsSectionBlock[];
  nav_placement?: CmsNavPlacement;
  nav_group?: string;
  translations?: Record<string, CmsPageTranslation>;
  version?: number;
  sha256_hash?: string;
  updated_at?: string | null;
}

export interface CmsAppRecord {
  app_id: string;
  tenant_id: string;
  name: string;
  description: string;
  model: string;
  pool_id?: string | null;
  files: AppFile[];
  pages: CmsPageOverlay[];
  micro_revision: number;
  theme_binding?: SiteThemeBinding | null;
  published?: {
    is_published: boolean;
    publish_target: "heav3ns-press";
    micro_engine: string;
    micro_revision: number;
    slug: string;
    domain?: string;
    published_url?: string;
    visibility: "public" | "workspace" | "private";
    custom_domain?: string | null;
    bundle_cas_hash: string;
    published_at: string;
  } | null;
  created_at: string;
  updated_at: string;
}

export interface AppSettings {
  apiBaseUrl: string;
  bearerToken: string;
  tenantId: string;
  connectionMode: ConnectionMode;
  theme: "light" | "dark" | "system";
}
