// [LAYER: UI]
import { useCallback, useEffect, useMemo, useState } from "react";
import { BarChart3, ExternalLink, MousePointerClick, RefreshCw, Users } from "lucide-react";
import { Link, useParams } from "react-router-dom";
import { Button } from "@/components/ui/Button";
import { WorkspaceSubHeader } from "@/components/workspace/WorkspaceSubHeader";
import { GalxaiClient } from "@/lib/galxai-client";
import { extractMicroPagesFromFiles } from "@/lib/micro-cms-sync";
import { APP_ROUTES } from "@/lib/routes";
import { resolveBackendPath } from "@/lib/site-urls";
import type { AppSettings, BuilderApp, CmsSiteAnalytics } from "@/types/galxai";

interface CmsAnalyticsPageProps {
  apps: BuilderApp[];
  settings: AppSettings;
}

export function CmsAnalyticsPage({ apps, settings }: CmsAnalyticsPageProps) {
  const { appId = "" } = useParams<{ appId: string }>();
  const app = useMemo(() => apps.find((a) => a.id === appId) ?? null, [apps, appId]);
  const [analytics, setAnalytics] = useState<CmsSiteAnalytics | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const client = useMemo(() => new GalxaiClient(settings), [settings]);

  const loadAnalytics = useCallback(async () => {
    if (!appId) return;
    setLoading(true);
    setError(null);
    try {
      const data = await client.getCmsAnalytics(appId);
      setAnalytics(data);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to load visitor analytics.");
    } finally {
      setLoading(false);
    }
  }, [appId, client]);

  useEffect(() => {
    void loadAnalytics();
  }, [loadAnalytics]);

  const bioLinks = useMemo(() => {
    if (!app) return [];
    const pages = extractMicroPagesFromFiles(app.files);
    return pages.flatMap((p) =>
      (p.sections ?? []).flatMap((sec) => (sec.type === "links" ? sec.items : [])),
    );
  }, [app]);

  const slug = app?.published?.slug || analytics?.slug || "";
  const ctr =
    analytics && analytics.bio_visits > 0
      ? (analytics.total_link_clicks / analytics.bio_visits) * 100
      : analytics && analytics.total_visits > 0
        ? (analytics.total_link_clicks / analytics.total_visits) * 100
        : 0;

  const pageEntries = useMemo(
    () =>
      Object.entries(analytics?.page_views ?? {}).sort((a, b) => b[1] - a[1]),
    [analytics],
  );

  const maxClicks = useMemo(
    () => Math.max(1, ...Object.values(analytics?.link_clicks ?? {})),
    [analytics],
  );

  return (
    <div className="flex h-full flex-col overflow-hidden">
      <WorkspaceSubHeader
        appId={appId}
        apps={apps}
        currentMode="analytics"
        subtitle="Zero-maintenance visitor telemetry, Link-in-Bio views & QR/NFC channel clicks."
        actions={
          <>
            {slug && (
              <>
                <a
                  href={resolveBackendPath(
                    `/v1/cms/sites/${encodeURIComponent(slug)}/bio`,
                    settings.apiBaseUrl,
                  )}
                  target="_blank"
                  rel="noopener noreferrer"
                  className="inline-flex h-7 items-center gap-1.5 rounded-lg bg-primary px-2.5 text-[11px] font-medium text-primary-foreground hover:opacity-90"
                >
                  <span>Link in Bio</span>
                  <ExternalLink className="h-3 w-3" />
                </a>
                <Link
                  to={`${APP_ROUTES.admin}/${encodeURIComponent(appId)}`}
                  className="inline-flex h-7 items-center gap-1.5 rounded-lg border border-border bg-background px-2.5 text-[11px] font-medium text-foreground hover:bg-muted/60"
                >
                  <span>Admin Console</span>
                </Link>
              </>
            )}
            <Button
              variant="outline"
              size="sm"
              onClick={() => void loadAnalytics()}
              disabled={loading}
            >
              <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
              <span>Refresh</span>
            </Button>
          </>
        }
      />
      <div className="flex-1 overflow-y-auto">
      <div className="mx-auto max-w-5xl px-4 sm:px-6 py-6 space-y-6">

      {error && (
        <div className="rounded-xl border border-red-500/30 bg-red-500/10 px-4 py-3 text-xs text-red-500">
          {error}
        </div>
      )}

      <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
        <div className="rounded-xl border border-border bg-card p-4 space-y-1">
          <div className="flex items-center gap-1.5 text-[11px] font-medium uppercase tracking-wider text-muted-foreground">
            <Users className="h-3.5 w-3.5 text-primary" />
            <span>Visitor Count</span>
          </div>
          <div className="text-2xl font-bold tabular-nums">{analytics?.total_visits ?? 0}</div>
        </div>
        <div className="rounded-xl border border-border bg-card p-4 space-y-1">
          <div className="text-[11px] font-medium uppercase tracking-wider text-muted-foreground">
            Unique Visitors
          </div>
          <div className="text-2xl font-bold tabular-nums">{analytics?.unique_visitors ?? 0}</div>
        </div>
        <div className="rounded-xl border border-border bg-card p-4 space-y-1">
          <div className="flex items-center gap-1.5 text-[11px] font-medium uppercase tracking-wider text-muted-foreground">
            <BarChart3 className="h-3.5 w-3.5 text-primary" />
            <span>Bio Page Views</span>
          </div>
          <div className="text-2xl font-bold tabular-nums">{analytics?.bio_visits ?? 0}</div>
        </div>
        <div className="rounded-xl border border-border bg-card p-4 space-y-1">
          <div className="flex items-center gap-1.5 text-[11px] font-medium uppercase tracking-wider text-muted-foreground">
            <MousePointerClick className="h-3.5 w-3.5 text-primary" />
            <span>Link Clicks ({ctr.toFixed(1)}%)</span>
          </div>
          <div className="text-2xl font-bold tabular-nums">{analytics?.total_link_clicks ?? 0}</div>
        </div>
      </div>

      <div className="grid grid-cols-3 gap-3">
        <div className="rounded-xl border border-border bg-card px-4 py-3 flex items-center justify-between">
          <span className="text-xs text-muted-foreground">QR Scans</span>
          <span className="font-mono text-sm font-bold tabular-nums">
            {analytics?.channel_counts?.qr ?? 0}
          </span>
        </div>
        <div className="rounded-xl border border-border bg-card px-4 py-3 flex items-center justify-between">
          <span className="text-xs text-muted-foreground">NFC Taps</span>
          <span className="font-mono text-sm font-bold tabular-nums">
            {analytics?.channel_counts?.nfc ?? 0}
          </span>
        </div>
        <div className="rounded-xl border border-border bg-card px-4 py-3 flex items-center justify-between">
          <span className="text-xs text-muted-foreground">Direct Web</span>
          <span className="font-mono text-sm font-bold tabular-nums">
            {analytics?.channel_counts?.web ?? 0}
          </span>
        </div>
      </div>

      <div className="grid gap-4 md:grid-cols-2">
        <section className="rounded-xl border border-border bg-card p-4 space-y-3">
          <h2 className="text-sm font-semibold">Link-in-Bio Account Clicks</h2>
          {bioLinks.length === 0 ? (
            <p className="text-xs text-muted-foreground">
              No Link-in-Bio accounts added yet. Chat with the builder (e.g. &ldquo;add my instagram @handle&rdquo;) to connect accounts.
            </p>
          ) : (
            <div className="space-y-2.5">
              {bioLinks.map((link) => {
                const clicks = analytics?.link_clicks?.[link.id] ?? 0;
                const widthPct = Math.round((clicks / maxClicks) * 100);
                return (
                  <div key={link.id} className="space-y-1">
                    <div className="flex items-center justify-between text-xs">
                      <span className="font-medium truncate">
                        {link.label}{" "}
                        <span className="text-[10px] uppercase text-muted-foreground">
                          ({link.platform})
                        </span>
                      </span>
                      <span className="font-mono font-semibold tabular-nums">{clicks}</span>
                    </div>
                    <div className="h-1.5 w-full rounded-full bg-muted overflow-hidden">
                      <div
                        className="h-full rounded-full bg-primary transition-all"
                        style={{ width: `${widthPct}%` }}
                      />
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </section>

        <section className="rounded-xl border border-border bg-card p-4 space-y-3">
          <h2 className="text-sm font-semibold">Page Visits Breakdown</h2>
          {pageEntries.length === 0 ? (
            <p className="text-xs text-muted-foreground">
              Publish your site and visit any page to see live visitor counts here.
            </p>
          ) : (
            <div className="divide-y divide-border text-xs">
              {pageEntries.map(([pageSlug, count]) => (
                <div key={pageSlug} className="flex items-center justify-between py-2">
                  <code className="font-mono text-foreground">/{pageSlug}</code>
                  <span className="font-mono font-semibold tabular-nums">{count}</span>
                </div>
              ))}
            </div>
          )}
        </section>
      </div>
      </div>
    </div>
    </div>
  );
}
