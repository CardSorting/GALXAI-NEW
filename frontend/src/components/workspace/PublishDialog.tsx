// [LAYER: UI]
import { useEffect, useMemo, useState } from "react";
import { Link } from "react-router-dom";
import {
  AlertCircle,
  Check,
  Copy,
  ExternalLink,
  Globe,
  Lock,
  ShieldCheck,
  Sparkles,
  Users,
} from "lucide-react";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import {
  extractMicroPagesFromFiles,
  extractMicroThemeFromFiles,
} from "@/lib/micro-cms-sync";
import { resolveBackendPath } from "@/lib/site-urls";
import { cn, formatRelativeTime } from "@/lib/utils";
import {
  allocateUniqueSubdomain,
  buildAppDomain,
  buildAppUrl,
  isValidDnsLabel,
  normalizeCustomDomain,
  PARENT_CMS_DOMAIN,
  slugifyDomainLabel,
  validateCustomDomain,
} from "@/lib/domain-utils";
import type { BuilderApp, PublishedState } from "@/types/galxai";

interface PublishDialogProps {
  open: boolean;
  onClose: () => void;
  app: BuilderApp;
  takenSlugs?: string[];
  onPublish: (next: PublishedState) => Promise<void> | void;
  onUnpublish: () => void;
  onOpenSnapshot: () => void;
}

const VISIBILITY_OPTIONS: {
  id: PublishedState["visibility"];
  label: string;
  desc: string;
  icon: typeof Globe;
}[] = [
  { id: "public", label: "Public", desc: "Anyone with the link can view", icon: Globe },
  { id: "workspace", label: "Workspace", desc: "Members of your GALXAI tenant", icon: Users },
  { id: "private", label: "Private", desc: "Only you can access", icon: Lock },
];

export function PublishDialog({
  open,
  onClose,
  app,
  takenSlugs = [],
  onPublish,
  onUnpublish,
  onOpenSnapshot,
}: PublishDialogProps) {
  const defaultSlug = app.published?.slug
    ? app.published.slug
    : allocateUniqueSubdomain(app.name, app.id, takenSlugs);

  const [slug, setSlug] = useState(defaultSlug);
  const [visibility, setVisibility] = useState<PublishedState["visibility"]>(
    app.published?.visibility ?? "public",
  );
  const [customDomain, setCustomDomain] = useState(app.published?.customDomain ?? "");
  const [copied, setCopied] = useState(false);
  const [publishing, setPublishing] = useState(false);
  const [publishError, setPublishError] = useState<string | null>(null);

  const cmsPages = useMemo(() => extractMicroPagesFromFiles(app.files), [app.files]);
  const cmsTheme = useMemo(() => extractMicroThemeFromFiles(app.files), [app.files]);

  useEffect(() => {
    if (open) {
      setSlug(defaultSlug);
      setVisibility(app.published?.visibility ?? "public");
      setCustomDomain(app.published?.customDomain ?? "");
      setPublishError(null);
    }
  }, [open, defaultSlug, app.published?.visibility, app.published?.customDomain]);

  const normalizedSlug = slugifyDomainLabel(slug, app.id);
  const isSlugTaken = takenSlugs.some(
    (s) => s.toLowerCase() === normalizedSlug && s.toLowerCase() !== app.published?.slug?.toLowerCase(),
  );
  const isSlugValid = isValidDnsLabel(normalizedSlug) && !isSlugTaken;
  const customDomainError = validateCustomDomain(customDomain);
  const normalizedCustom = normalizeCustomDomain(customDomain);
  const assignedDomain = buildAppDomain(normalizedSlug);
  const liveUrl = buildAppUrl(normalizedSlug, normalizedCustom);
  const canPublish = isSlugValid && !customDomainError && !publishing;

  const handlePublish = async () => {
    if (!canPublish) return;
    setPublishing(true);
    setPublishError(null);
    try {
      await onPublish({
        isPublished: true,
        publishTarget: "heav3ns-press",
        microEngine: "heav3ns-micro",
        microRevision: (app.published?.microRevision ?? 0) + 1,
        slug: normalizedSlug,
        domain: assignedDomain,
        publishedUrl: liveUrl,
        visibility,
        customDomain: normalizedCustom,
        publishedAt: new Date().toISOString(),
      });
    } catch (err) {
      setPublishError(
        err instanceof Error ? err.message : "Failed to publish CMS update.",
      );
    } finally {
      setPublishing(false);
    }
  };

  return (
    <Dialog
      open={open}
      onClose={onClose}
      title={
        app.published?.isPublished
          ? "Published on HEAV3NS-PRESS"
          : "Publish to HEAV3NS-PRESS"
      }
      description="HEAV3NS-PRESS is the sole publishable CMS container. HEAV3NS-MICRO publishes page edits and design tokens without altering the core runtime."
    >
      <div className="space-y-4">
        <div className="rounded-xl border border-primary/25 bg-primary/[0.06] p-3 text-xs space-y-1.5">
          <div className="flex items-center justify-between gap-2">
            <span className="inline-flex items-center gap-1.5 font-semibold text-foreground">
              <ShieldCheck className="h-3.5 w-3.5 text-primary" />
              Publish Target: HEAV3NS-PRESS
            </span>
            <span className="rounded-full bg-primary/15 px-2 py-0.5 font-mono text-[10px] font-medium text-primary">
              {cmsPages.length} page{cmsPages.length === 1 ? "" : "s"} · {cmsTheme.layout ?? "showcase"}
            </span>
          </div>
          <div className="flex items-center gap-1.5 text-[11px] text-muted-foreground">
            <Sparkles className="h-3 w-3 text-emerald-500 shrink-0" />
            <span>
              <strong>HEAV3NS-MICRO</strong> publishes {cmsTheme.surface}/{cmsTheme.font} theme &amp; page overlays
              {app.published?.microRevision ? ` (rev ${app.published.microRevision})` : ""} with core runtime locked.
            </span>
          </div>
        </div>
        {publishError && (
          <div
            role="alert"
            className="flex items-start gap-2 rounded-xl border border-destructive/30 bg-destructive/10 px-3 py-2 text-xs text-destructive"
          >
            <AlertCircle className="h-4 w-4 shrink-0 mt-0.5" />
            <span>{publishError}</span>
          </div>
        )}
        {app.published?.isPublished && (
          <div className="flex items-center justify-between gap-2 rounded-xl border border-emerald-500/30 bg-emerald-500/10 px-3 py-2 text-xs">
            <div className="min-w-0">
              <div className="truncate font-mono text-emerald-700 dark:text-emerald-300">
                {liveUrl}
              </div>
              {app.published.publishedAt && (
                <div className="text-[10px] text-emerald-700/80 dark:text-emerald-300/80">
                  Published {formatRelativeTime(app.published.publishedAt)}
                </div>
              )}
              <div className="mt-1 flex flex-wrap items-center gap-2 text-[11px]">
                <a
                  href={resolveBackendPath(
                    `/v1/cms/sites/${encodeURIComponent(app.published.slug)}/preview`,
                  )}
                  target="_blank"
                  rel="noreferrer"
                  className="font-medium text-emerald-700 underline underline-offset-2 hover:opacity-80 dark:text-emerald-300"
                >
                  Open Local Preview
                </a>
                <span className="text-emerald-700/40 dark:text-emerald-300/40">•</span>
                <a
                  href={resolveBackendPath(
                    `/v1/cms/sites/${encodeURIComponent(app.published.slug)}/bio`,
                  )}
                  target="_blank"
                  rel="noreferrer"
                  className="font-medium text-emerald-700 underline underline-offset-2 hover:opacity-80 dark:text-emerald-300"
                >
                  Link in Bio
                </a>
                <span className="text-emerald-700/40 dark:text-emerald-300/40">•</span>
                <Link
                  to={`/analytics/${encodeURIComponent(app.id)}`}
                  onClick={onClose}
                  className="font-medium text-emerald-700 underline underline-offset-2 hover:opacity-80 dark:text-emerald-300"
                >
                  Visitor Analytics
                </Link>
                <span className="text-emerald-700/40 dark:text-emerald-300/40">•</span>
                <Link
                  to={`/inbox/${encodeURIComponent(app.id)}`}
                  onClick={onClose}
                  className="font-medium text-emerald-700 underline underline-offset-2 hover:opacity-80 dark:text-emerald-300"
                >
                  Messenger Inbox
                </Link>
                <span className="text-emerald-700/40 dark:text-emerald-300/40">•</span>
                <a
                  href={resolveBackendPath(
                    `/v1/cms/sites/${encodeURIComponent(app.published.slug)}/feed.json`,
                  )}
                  target="_blank"
                  rel="noreferrer"
                  className="font-medium text-emerald-700 underline underline-offset-2 hover:opacity-80 dark:text-emerald-300"
                >
                  JSON Feed
                </a>
                <span className="text-emerald-700/40 dark:text-emerald-300/40">•</span>
                <a
                  href={resolveBackendPath(
                    `/v1/cms/sites/${encodeURIComponent(app.published.slug)}/sitemap.xml`,
                  )}
                  target="_blank"
                  rel="noreferrer"
                  className="font-medium text-emerald-700 underline underline-offset-2 hover:opacity-80 dark:text-emerald-300"
                >
                  Sitemap
                </a>
                <span className="text-emerald-700/40 dark:text-emerald-300/40">•</span>
                <a
                  href={resolveBackendPath(
                    `/v1/cms/sites/${encodeURIComponent(app.published.slug)}/llms.txt`,
                  )}
                  target="_blank"
                  rel="noreferrer"
                  className="font-medium text-emerald-700 underline underline-offset-2 hover:opacity-80 dark:text-emerald-300"
                >
                  llms.txt
                </a>
                <span className="text-emerald-700/40 dark:text-emerald-300/40">•</span>
                <a
                  href={resolveBackendPath(
                    `/v1/cms/sites/${encodeURIComponent(app.published.slug)}/rss.xml`,
                  )}
                  target="_blank"
                  rel="noreferrer"
                  className="font-medium text-emerald-700 underline underline-offset-2 hover:opacity-80 dark:text-emerald-300"
                >
                  RSS
                </a>
              </div>
            </div>
            <div className="flex items-center gap-1 shrink-0">
              <button
                type="button"
                onClick={() => {
                  navigator.clipboard?.writeText(liveUrl).catch(() => undefined);
                  setCopied(true);
                  window.setTimeout(() => setCopied(false), 1500);
                }}
                className="rounded-md p-1 text-emerald-700 dark:text-emerald-300 hover:bg-emerald-500/15"
                title="Copy URL"
              >
                {copied ? <Check className="h-3.5 w-3.5" /> : <Copy className="h-3.5 w-3.5" />}
              </button>
              <button
                type="button"
                onClick={onOpenSnapshot}
                className="rounded-md p-1 text-emerald-700 dark:text-emerald-300 hover:bg-emerald-500/15"
                title="Open live snapshot"
              >
                <ExternalLink className="h-3.5 w-3.5" />
              </button>
            </div>
          </div>
        )}

        <label className="block space-y-1 text-xs">
          <div className="flex items-center justify-between gap-2">
            <span className="text-muted-foreground">Unique App Domain</span>
            <span
              className={cn(
                "font-mono text-[10px]",
                isSlugTaken ? "text-destructive" : "text-emerald-600 dark:text-emerald-400",
              )}
            >
              {isSlugTaken ? "Subdomain already claimed" : `✓ ${assignedDomain}`}
            </span>
          </div>
          <div className="flex items-center rounded-lg border border-border bg-background overflow-hidden">
            <input
              value={slug}
              onChange={(e) => setSlug(e.target.value)}
              className="flex-1 bg-transparent px-3 py-2 font-mono text-xs text-foreground focus:outline-none"
            />
            <span className="border-l border-border bg-muted/50 px-2.5 py-2 font-mono text-xs text-muted-foreground">
              .{PARENT_CMS_DOMAIN}
            </span>
          </div>
        </label>

        <div className="space-y-1.5">
          <span className="text-xs text-muted-foreground">Visibility</span>
          <div className="grid grid-cols-1 gap-1.5">
            {VISIBILITY_OPTIONS.map((opt) => {
              const Icon = opt.icon;
              const active = visibility === opt.id;
              return (
                <button
                  key={opt.id}
                  type="button"
                  aria-pressed={active}
                  onClick={() => setVisibility(opt.id)}
                  className={cn(
                    "flex items-center gap-2.5 rounded-xl border px-3 py-2 text-left transition-colors cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
                    active
                      ? "border-primary bg-primary/10 text-foreground"
                      : "border-border bg-background text-muted-foreground hover:text-foreground",
                  )}
                >
                  <Icon className="h-4 w-4 shrink-0 text-primary" />
                  <div className="min-w-0">
                    <div className="text-xs font-medium text-foreground">{opt.label}</div>
                    <div className="text-[11px] text-muted-foreground">{opt.desc}</div>
                  </div>
                </button>
              );
            })}
          </div>
        </div>

        <label className="block space-y-1 text-xs">
          <span className="text-muted-foreground">Custom Domain (optional)</span>
          <input
            value={customDomain}
            onChange={(e) => setCustomDomain(e.target.value)}
            placeholder="app.yourdomain.com"
            className={cn(
              "w-full rounded-lg border bg-background px-3 py-2 font-mono text-xs text-foreground focus:outline-none",
              customDomainError
                ? "border-destructive focus:border-destructive"
                : "border-border focus:border-ring",
            )}
          />
          {customDomainError ? (
            <span className="block text-[10px] text-destructive">{customDomainError}</span>
          ) : (
            <span className="block text-[10px] text-muted-foreground">
              Point a CNAME record to <code className="font-mono">{assignedDomain}</code>
            </span>
          )}
        </label>

        <div className="flex items-center justify-between gap-2 pt-1">
          <div>
            {app.published?.isPublished && (
              <Button
                variant="ghost"
                size="sm"
                onClick={() => {
                  onUnpublish();
                  onClose();
                }}
                className="text-destructive hover:bg-destructive/10"
              >
                Unpublish
              </Button>
            )}
          </div>
          <div className="flex items-center gap-2">
            <Button variant="secondary" size="sm" onClick={onClose}>
              Close
            </Button>
            <Button
              variant="primary"
              size="sm"
              loading={publishing}
              disabled={!canPublish}
              onClick={() => void handlePublish()}
            >
              {app.published?.isPublished
                ? "Publish HEAV3NS-MICRO Update"
                : "Publish to HEAV3NS-PRESS"}
            </Button>
          </div>
        </div>
      </div>
    </Dialog>
  );
}
