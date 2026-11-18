// [LAYER: UI]
import { useEffect, useState } from "react";
import { ArrowLeft, Monitor, Smartphone, Tablet } from "lucide-react";
import { Link, useNavigate } from "react-router-dom";
import {
  BUILTIN_CMS_THEMES,
  type CmsThemeManifest,
  type ThemeCommunitySummary,
} from "@/lib/cms-theme-catalog";
import { buildSimulatedThemePreviewHtml } from "@/lib/cms-theme-preview-html";
import type { GalxaiClient } from "@/lib/galxai-client";
import {
  buildThemeDetailUrl,
  buildThemeDirectoryUrl,
  buildThemePreviewUrl,
  type ThemePreviewMode,
  type ThemePreviewViewport,
} from "@/lib/routes";
import { cn } from "@/lib/utils";
import type { BuilderApp } from "@/types/galxai";
import { ThemeSocialBar, emptyCommunitySummary } from "./ThemeCommunityWidgets";

export function ThemeFullPreviewPage({
  themeId,
  initialPage,
  viewport,
  mode,
  appId,
  lang,
  client,
  apps,
  connectionStatus,
  baseUrl,
}: {
  themeId: string;
  initialPage?: string;
  viewport: ThemePreviewViewport;
  mode: ThemePreviewMode;
  appId?: string;
  lang?: string;
  client: GalxaiClient;
  apps: BuilderApp[];
  connectionStatus: "live" | "simulation";
  baseUrl: string;
}) {
  const navigate = useNavigate();
  const [theme, setTheme] = useState<CmsThemeManifest | null>(
    () => BUILTIN_CMS_THEMES.find((t) => t.theme_id === themeId) ?? null,
  );
  const [summary, setSummary] = useState<ThemeCommunitySummary>(() =>
    emptyCommunitySummary(themeId),
  );
  const [siteHtml, setSiteHtml] = useState<string>("");
  const [applyMsg, setApplyMsg] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    void (async () => {
      try {
        const [t, comm] = await Promise.all([
          client.themes.getTheme(themeId),
          client.themes.getThemeCommunity(themeId),
        ]);
        if (!alive) return;
        setTheme(t);
        setSummary(comm.summary);
      } catch {
        // Keep local catalog fallback
      }
    })();
    return () => {
      alive = false;
    };
  }, [themeId, client]);

  const activeSlug = initialPage || theme?.templates[0]?.slug || "home";
  const selectedAppId = appId || apps[0]?.id || "";

  useEffect(() => {
    if (mode !== "site" || !selectedAppId || !theme) {
      setSiteHtml("");
      return;
    }
    let alive = true;
    void (async () => {
      try {
        const res = await client.themes.previewAppTheme(selectedAppId, {
          theme_id: theme.theme_id,
          version: theme.version,
          page_slug: activeSlug,
          lang,
        });
        if (alive) setSiteHtml(res.html || buildSimulatedThemePreviewHtml(theme, activeSlug));
      } catch {
        if (alive) setSiteHtml(buildSimulatedThemePreviewHtml(theme, activeSlug));
      }
    })();
    return () => {
      alive = false;
    };
  }, [mode, selectedAppId, theme, activeSlug, lang, client]);

  useEffect(() => {
    const onMessage = (ev: MessageEvent) => {
      if (ev.data && typeof ev.data === "object" && ev.data.type === "galxai-preview-page") {
        const slug = String(ev.data.slug ?? "");
        if (slug) {
          navigate(buildThemePreviewUrl(themeId, { page: slug, viewport, mode, appId: selectedAppId, lang }));
        }
      }
    };
    window.addEventListener("message", onMessage);
    return () => window.removeEventListener("message", onMessage);
  }, [navigate, themeId, viewport, mode, selectedAppId, lang]);

  if (!theme) {
    return (
      <div className="p-12 text-center space-y-3">
        <p className="text-sm font-medium">Theme '{themeId}' could not be loaded.</p>
        <Link to={buildThemeDirectoryUrl()} className="text-xs text-primary underline">
          Back to Marketplace
        </Link>
      </div>
    );
  }

  const updatePreviewUrl = (patch: {
    page?: string;
    viewport?: ThemePreviewViewport;
    mode?: ThemePreviewMode;
    appId?: string;
  }) => {
    navigate(
      buildThemePreviewUrl(theme.theme_id, {
        page: patch.page ?? activeSlug,
        viewport: patch.viewport ?? viewport,
        mode: patch.mode ?? mode,
        appId: patch.appId ?? (selectedAppId || undefined),
        lang,
      }),
    );
  };

  const frameWidthClass =
    viewport === "mobile"
      ? "w-[390px] max-w-full"
      : viewport === "tablet"
        ? "w-[780px] max-w-full"
        : "w-full";

  const useLiveSsrIframe = connectionStatus === "live" && mode === "demo";
  const cleanBase = baseUrl.replace(/\/+$/, "");
  const liveSsrUrl = `${cleanBase}/v1/cms/themes/${encodeURIComponent(
    theme.theme_id,
  )}/preview?page=${encodeURIComponent(activeSlug)}${lang ? `&lang=${encodeURIComponent(lang)}` : ""}`;
  const srcDocHtml =
    mode === "site"
      ? siteHtml || buildSimulatedThemePreviewHtml(theme, activeSlug)
      : buildSimulatedThemePreviewHtml(theme, activeSlug);

  return (
    <div className="flex h-full flex-col bg-muted/30">
      {/* Persistent Presentation Top Bar */}
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-border bg-card px-4 py-2.5">
        <div className="flex items-center gap-2.5">
          <Link
            to={buildThemeDetailUrl(theme.theme_id)}
            className="inline-flex items-center gap-1 rounded-md border border-border px-2.5 py-1 text-xs font-medium hover:bg-muted"
          >
            <ArrowLeft className="h-3.5 w-3.5" /> Details
          </Link>
          <div>
            <div className="text-xs font-semibold">{theme.name}</div>
            <div className="text-[10px] text-muted-foreground">
              Live Preview · {theme.templates.length} pages
            </div>
          </div>
        </div>

        {/* Starter Page Switcher */}
        <div className="flex flex-wrap items-center gap-1">
          {theme.templates.map((tpl) => (
            <button
              key={tpl.template_id}
              type="button"
              onClick={() => updatePreviewUrl({ page: tpl.slug })}
              className={cn(
                "rounded-md px-2.5 py-1 text-xs font-medium transition-colors",
                tpl.slug === activeSlug
                  ? "bg-primary text-primary-foreground"
                  : "text-muted-foreground hover:bg-muted hover:text-foreground",
              )}
            >
              /{tpl.slug}
            </button>
          ))}
        </div>

        {/* Viewport & Actions */}
        <div className="flex flex-wrap items-center gap-2">
          <div className="inline-flex rounded-md border border-border p-0.5">
            {(
              [
                { id: "desktop", icon: Monitor, label: "Desktop" },
                { id: "tablet", icon: Tablet, label: "Tablet" },
                { id: "mobile", icon: Smartphone, label: "Mobile" },
              ] as const
            ).map((vp) => {
              const Icon = vp.icon;
              return (
                <button
                  key={vp.id}
                  type="button"
                  title={vp.label}
                  aria-label={`${vp.label} viewport`}
                  onClick={() => updatePreviewUrl({ viewport: vp.id })}
                  className={cn(
                    "rounded px-2 py-1 text-xs",
                    viewport === vp.id
                      ? "bg-primary text-primary-foreground"
                      : "text-muted-foreground hover:text-foreground",
                  )}
                >
                  <Icon className="h-3.5 w-3.5" />
                </button>
              );
            })}
          </div>

          {apps.length > 0 && (
            <select
              aria-label="Preview mode"
              value={mode}
              onChange={(e) => updatePreviewUrl({ mode: e.target.value as ThemePreviewMode })}
              className="h-8 rounded-md border border-border bg-background px-2 text-xs"
            >
              <option value="demo">Theme Sample Content</option>
              <option value="site">Overlay on {apps.find((a) => a.id === selectedAppId)?.name ?? "Site"}</option>
            </select>
          )}

          <ThemeSocialBar
            summary={summary}
            compact
            onVote={async (v) => setSummary(await client.themes.setThemeVote(theme.theme_id, v))}
            onToggleFavorite={async (fav) =>
              setSummary(await client.themes.setThemeFavorite(theme.theme_id, fav))
            }
          />

          {selectedAppId && (
            <button
              type="button"
              onClick={async () => {
                await client.themes.applyAppTheme(selectedAppId, {
                  theme_id: theme.theme_id,
                  version: theme.version,
                  preserve_overrides: true,
                });
                setApplyMsg("Applied to site!");
                window.setTimeout(() => setApplyMsg(null), 2200);
              }}
              className="rounded-md bg-emerald-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-emerald-500"
            >
              {applyMsg ?? "Apply Theme"}
            </button>
          )}
        </div>
      </div>

      {/* Sandboxed Full-Height Preview Stage */}
      <div className="flex-1 overflow-auto p-4 flex justify-center">
        <div
          className={cn(
            "h-full min-h-[580px] overflow-hidden rounded-xl border border-border bg-background shadow-lg transition-all duration-200",
            frameWidthClass,
          )}
        >
          {useLiveSsrIframe ? (
            <iframe
              key={liveSsrUrl}
              title={`${theme.name} live SSR preview`}
              src={liveSsrUrl}
              className="h-full w-full border-0"
              sandbox="allow-scripts allow-same-origin"
            />
          ) : (
            <iframe
              key={`${theme.theme_id}:${activeSlug}:${mode}`}
              title={`${theme.name} interactive preview`}
              srcDoc={srcDocHtml}
              className="h-full w-full border-0"
              sandbox="allow-scripts"
            />
          )}
        </div>
      </div>
    </div>
  );
}
