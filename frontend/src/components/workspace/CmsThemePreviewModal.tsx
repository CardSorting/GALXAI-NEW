// [LAYER: UI]
import { useEffect, useMemo, useState } from "react";
import { ArrowRight, Check, Layers, Monitor, ShieldCheck, Smartphone, Tablet, X } from "lucide-react";
import { buildPreviewHtml } from "@/lib/app-builder";
import {
  BUILTIN_CMS_THEMES,
  THEME_CATEGORY_LABELS,
  manifestToMicroThemeConfig,
  recommendBuiltinThemesLocal,
  templatePagesForManifest,
  type CmsThemeManifest,
} from "@/lib/cms-theme-catalog";
import { buildSimulatedThemePreviewHtml } from "@/lib/cms-theme-preview-html";
import { buildMicroStylesCss, serializeMicroPagesFile, type MicroThemeConfig } from "@/lib/micro-cms-sync";
import { PREVIEW_IFRAME_SANDBOX } from "@/lib/preview-sandbox";
import { cn } from "@/lib/utils";
import type { AppFile, CmsPageOverlay } from "@/types/galxai";

interface CmsThemePreviewModalProps {
  theme: CmsThemeManifest | null;
  isActiveTheme: boolean;
  allThemes?: CmsThemeManifest[];
  files: AppFile[];
  sitePages: CmsPageOverlay[];
  currentMicroTheme: MicroThemeConfig;
  onClose: () => void;
  onSelectTheme?: (theme: CmsThemeManifest) => void;
  onApply: (theme: CmsThemeManifest, seedMissingTemplates: boolean) => void;
}

export function CmsThemePreviewModal({
  theme,
  isActiveTheme,
  allThemes = BUILTIN_CMS_THEMES,
  files,
  sitePages,
  currentMicroTheme,
  onClose,
  onSelectTheme,
  onApply,
}: CmsThemePreviewModalProps) {
  const [previewMode, setPreviewMode] = useState<"site" | "demo">("site");
  const [viewport, setViewport] = useState<"desktop" | "tablet" | "mobile">("desktop");
  const [selectedSlug, setSelectedSlug] = useState<string>("");
  const [seedMissing, setSeedMissing] = useState(false);

  useEffect(() => {
    setSelectedSlug("");
  }, [theme?.theme_id]);

  useEffect(() => {
    if (!theme) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
        return;
      }
      if (!onSelectTheme || allThemes.length < 2) return;
      const tag = (document.activeElement as HTMLElement | null)?.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;
      if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
        const idx = allThemes.findIndex((t) => t.theme_id === theme.theme_id);
        if (idx >= 0) {
          e.preventDefault();
          const delta = e.key === "ArrowRight" ? 1 : -1;
          const next = allThemes[(idx + delta + allThemes.length) % allThemes.length];
          if (next) onSelectTheme(next);
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [theme, allThemes, onClose, onSelectTheme]);

  useEffect(() => {
    const onMessage = (ev: MessageEvent) => {
      if (ev.data && typeof ev.data === "object" && ev.data.type === "galxai-preview-page") {
        const nextSlug = String(ev.data.slug ?? "");
        if (nextSlug) setSelectedSlug(nextSlug);
      }
    };
    window.addEventListener("message", onMessage);
    return () => window.removeEventListener("message", onMessage);
  }, []);

  const rawPagesToRender = useMemo(() => {
    if (!theme) return [];
    const demoPages: CmsPageOverlay[] = theme.templates.map((t) => ({
      slug: t.slug,
      title: t.title,
      badge: t.badge,
      summary: t.summary,
      body: t.body,
      sections: t.sections as CmsPageOverlay["sections"],
      nav_placement: t.nav_placement,
      nav_group: t.nav_group,
    }));
    return previewMode === "site" && sitePages.length > 0 ? sitePages : demoPages;
  }, [theme, previewMode, sitePages]);

  const previewHtml = useMemo(() => {
    if (!theme) return "";
    if (previewMode === "demo") {
      return buildSimulatedThemePreviewHtml(theme, selectedSlug || theme.templates[0]?.slug);
    }
    const pagesToRender =
      selectedSlug && rawPagesToRender.some((p) => p.slug === selectedSlug)
        ? [
            ...rawPagesToRender.filter((p) => p.slug === selectedSlug),
            ...rawPagesToRender.filter((p) => p.slug !== selectedSlug),
          ]
        : rawPagesToRender;
    const candidateTheme = manifestToMicroThemeConfig(
      theme,
      currentMicroTheme,
    );
    const pagesTs = serializeMicroPagesFile(candidateTheme, pagesToRender);
    const stylesCss = buildMicroStylesCss(candidateTheme);
    const virtualFiles: AppFile[] = files.map((f) => {
      if (f.path === "src/micro/pages.ts") return { ...f, content: pagesTs };
      if (f.path === "src/styles.css") return { ...f, content: stylesCss };
      return f;
    });
    if (!virtualFiles.some((f) => f.path === "src/micro/pages.ts")) {
      virtualFiles.push({
        path: "src/micro/pages.ts",
        content: pagesTs,
        language: "tsx",
        layer: "micro-overlay",
      });
    }
    if (!virtualFiles.some((f) => f.path === "src/styles.css")) {
      virtualFiles.push({
        path: "src/styles.css",
        content: stylesCss,
        language: "css",
        layer: "react-client",
      });
    }
    return buildPreviewHtml(virtualFiles, `theme_preview_${theme.theme_id}`, false);
  }, [theme, previewMode, rawPagesToRender, selectedSlug, currentMicroTheme, files]);

  if (!theme) return null;
  const missingTemplates = templatePagesForManifest(theme, sitePages);
  const similarThemes = recommendBuiltinThemesLocal([], theme.theme_id)
    .filter((r) => r.theme_id !== theme.theme_id)
    .slice(0, 3)
    .map((r) => allThemes.find((t) => t.theme_id === r.theme_id))
    .filter((t): t is CmsThemeManifest => Boolean(t));
  const contrastLabel = ((theme.marketplace?.contrast_ratio_milli || 7000) / 1000).toFixed(1);

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-xs"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label={`Preview ${theme.name} theme`}
        className="flex h-[88vh] w-full max-w-5xl flex-col overflow-hidden rounded-2xl border border-border bg-card shadow-2xl"
      >
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-border px-5 py-3.5 bg-background-lighter/60">
          <div className="min-w-0">
            <div className="flex flex-wrap items-center gap-2">
              <h3 className="text-sm font-semibold text-foreground">{theme.name}</h3>
              <span className="rounded-full border border-border bg-card px-2 py-0.5 font-mono text-[10px] text-muted-foreground">
                v{theme.version}
              </span>
              <span className="rounded-full bg-primary/10 px-2 py-0.5 text-[10px] font-medium text-primary">
                {THEME_CATEGORY_LABELS[theme.category]}
              </span>
              {theme.marketplace?.genre && (
                <span className="rounded-full border border-border bg-background px-2 py-0.5 text-[10px] font-medium text-foreground capitalize">
                  {theme.marketplace.genre.replaceAll("_", " ")}
                </span>
              )}
              <span className="inline-flex items-center gap-1 rounded-full border border-emerald-500/30 bg-emerald-500/10 px-2 py-0.5 text-[10px] font-medium text-emerald-700 dark:text-emerald-300">
                <ShieldCheck className="h-3 w-3" />
                <span>WCAG {contrastLabel}:1</span>
              </span>
            </div>
            <p className="mt-0.5 text-xs text-muted-foreground truncate">{theme.description}</p>
          </div>
          <button
            type="button"
            aria-label="Close theme preview"
            onClick={onClose}
            className="rounded-lg p-1.5 text-muted-foreground hover:bg-muted hover:text-foreground cursor-pointer"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border/70 px-5 py-2 bg-background/60">
          <div className="flex flex-wrap items-center gap-2">
            <div className="flex items-center gap-1 rounded-lg border border-border bg-card p-0.5">
              <button
                type="button"
                onClick={() => {
                  setPreviewMode("site");
                  setSelectedSlug("");
                }}
                className={cn(
                  "rounded-md px-2.5 py-1 text-[11px] font-medium cursor-pointer",
                  previewMode === "site" ? "bg-primary text-primary-foreground" : "text-muted-foreground hover:text-foreground",
                )}
              >
                Preview My Site Content ({sitePages.length})
              </button>
              <button
                type="button"
                onClick={() => {
                  setPreviewMode("demo");
                  setSelectedSlug("");
                }}
                className={cn(
                  "rounded-md px-2.5 py-1 text-[11px] font-medium cursor-pointer",
                  previewMode === "demo" ? "bg-primary text-primary-foreground" : "text-muted-foreground hover:text-foreground",
                )}
              >
                Theme Templates ({theme.templates.length})
              </button>
            </div>

            {rawPagesToRender.length > 1 && (
              <div className="flex items-center gap-1 rounded-lg border border-border bg-card px-1.5 py-0.5">
                <span className="text-[10px] text-muted-foreground pr-1">Page:</span>
                {rawPagesToRender.map((p, idx) => {
                  const active = (selectedSlug || rawPagesToRender[0]?.slug) === p.slug;
                  return (
                    <button
                      key={`${p.slug}-${idx}`}
                      type="button"
                      onClick={() => setSelectedSlug(p.slug)}
                      className={cn(
                        "rounded px-1.5 py-0.5 font-mono text-[10px] cursor-pointer",
                        active
                          ? "bg-muted text-foreground font-semibold"
                          : "text-muted-foreground hover:text-foreground",
                      )}
                    >
                      /{p.slug}
                    </button>
                  );
                })}
              </div>
            )}
          </div>

          <div className="flex items-center gap-1 rounded-lg border border-border bg-card p-0.5">
            {(
              [
                { id: "desktop", label: "Desktop", Icon: Monitor },
                { id: "tablet", label: "Tablet", Icon: Tablet },
                { id: "mobile", label: "Mobile", Icon: Smartphone },
              ] as const
            ).map(({ id, label, Icon }) => (
              <button
                key={id}
                type="button"
                aria-label={`Viewport ${label}`}
                aria-pressed={viewport === id}
                onClick={() => setViewport(id)}
                className={cn(
                  "inline-flex items-center gap-1 rounded-md px-2 py-1 text-[11px] font-medium cursor-pointer",
                  viewport === id ? "bg-muted text-foreground" : "text-muted-foreground hover:text-foreground",
                )}
              >
                <Icon className="h-3.5 w-3.5" />
                <span className="hidden sm:inline">{label}</span>
              </button>
            ))}
          </div>
        </div>

        <div className="flex-1 min-h-0 grid grid-cols-1 lg:grid-cols-[1fr_260px] overflow-hidden">
          <div className="flex items-start justify-center overflow-auto bg-muted/40 p-4">
            <div
              className="h-full min-h-[420px] rounded-xl border border-border bg-background shadow-md overflow-hidden transition-all"
              style={{
                width: viewport === "mobile" ? "375px" : viewport === "tablet" ? "768px" : "100%",
              }}
            >
              <iframe
                title={`${theme.name} live preview`}
                sandbox={previewMode === "demo" ? "allow-scripts" : PREVIEW_IFRAME_SANDBOX}
                srcDoc={previewHtml}
                className="h-full w-full border-0"
              />
            </div>
          </div>

          <aside className="border-t lg:border-t-0 lg:border-l border-border bg-background-lighter/40 p-4 overflow-y-auto space-y-4">
            <div>
              <h4 className="text-[11px] font-semibold uppercase tracking-wider text-muted-foreground mb-1.5">
                Design System Tokens
              </h4>
              <div className="space-y-1 text-xs">
                <div className="flex justify-between"><span className="text-muted-foreground">Layout</span><span className="font-mono">{theme.visual.layout_mode}</span></div>
                <div className="flex justify-between"><span className="text-muted-foreground">Surface</span><span className="font-mono">{theme.palette.surface_mode}</span></div>
                <div className="flex justify-between"><span className="text-muted-foreground">Header</span><span className="font-mono">{theme.visual.header_style}</span></div>
                <div className="flex justify-between"><span className="text-muted-foreground">Density</span><span className="font-mono">{theme.visual.density}</span></div>
              </div>
              <div className="mt-2 flex items-center gap-1.5">
                {[theme.palette.bg, theme.palette.surface, theme.palette.accent_solid, theme.palette.accent, theme.palette.text].map((hex, i) => (
                  <span
                    key={i}
                    title={hex}
                    className="h-5 w-5 rounded-md border border-black/15"
                    style={{ backgroundColor: hex }}
                  />
                ))}
              </div>
            </div>

            {!isActiveTheme && (
              <div className="rounded-lg border border-border bg-card p-2.5 space-y-1.5 text-[11px]">
                <h4 className="text-[10px] font-semibold uppercase tracking-wider text-muted-foreground">
                  Changes vs Current Site
                </h4>
                <div className="flex justify-between gap-2">
                  <span className="text-muted-foreground">Layout</span>
                  <span className="font-mono text-right truncate">
                    {currentMicroTheme.layout || "showcase"} → {theme.visual.layout_mode}
                  </span>
                </div>
                <div className="flex justify-between gap-2">
                  <span className="text-muted-foreground">Surface</span>
                  <span className="font-mono text-right truncate">
                    {currentMicroTheme.surface} → {theme.palette.surface_mode}
                  </span>
                </div>
                <div className="flex justify-between gap-2">
                  <span className="text-muted-foreground">Typography</span>
                  <span className="font-mono text-right truncate">
                    {currentMicroTheme.font} → {theme.typography.font_preset}
                  </span>
                </div>
                <div className="flex justify-between gap-2">
                  <span className="text-muted-foreground">Hero</span>
                  <span className="font-mono text-right truncate">
                    {currentMicroTheme.heroStyle || "split_asymmetric"} → {theme.visual.hero_style || "split_asymmetric"}
                  </span>
                </div>
              </div>
            )}

            <div>
              <h4 className="text-[11px] font-semibold uppercase tracking-wider text-muted-foreground mb-1.5 flex items-center gap-1">
                <Layers className="h-3 w-3" />
                <span>Supported Page Templates</span>
              </h4>
              <div className="space-y-1.5">
                {theme.templates.map((tpl) => (
                  <div key={tpl.template_id} className="rounded-lg border border-border bg-card p-2 text-xs">
                    <div className="flex items-center justify-between gap-1 font-medium">
                      <span>{tpl.title}</span>
                      <span className="font-mono text-[10px] text-muted-foreground">/{tpl.slug}</span>
                    </div>
                    <p className="mt-0.5 text-[11px] text-muted-foreground line-clamp-2">{tpl.summary}</p>
                  </div>
                ))}
              </div>
            </div>

            <div>
              <h4 className="text-[11px] font-semibold uppercase tracking-wider text-muted-foreground mb-1.5">
                Reusable Components
              </h4>
              <div className="flex flex-wrap gap-1.5">
                {theme.components.map((c) => (
                  <span
                    key={c.component_id}
                    className="rounded-md border border-border bg-card px-2 py-1 text-[10px] font-medium text-foreground"
                    title={c.description}
                  >
                    {c.label}
                  </span>
                ))}
              </div>
            </div>

            {theme.marketplace?.professions?.length > 0 && (
              <div>
                <h4 className="text-[11px] font-semibold uppercase tracking-wider text-muted-foreground mb-1.5">
                  Marketplace Fit & Professions
                </h4>
                <div className="flex flex-wrap gap-1">
                  {theme.marketplace.professions.map((prof) => (
                    <span
                      key={prof}
                      className="rounded-md border border-border bg-card px-2 py-0.5 text-[10px] text-foreground"
                    >
                      {prof}
                    </span>
                  ))}
                </div>
                {theme.marketplace.use_cases?.length > 0 && (
                  <p className="mt-1.5 text-[11px] text-muted-foreground">
                    Use cases: {theme.marketplace.use_cases.join(" · ")}
                  </p>
                )}
              </div>
            )}

            {similarThemes.length > 0 && onSelectTheme && (
              <div>
                <h4 className="text-[11px] font-semibold uppercase tracking-wider text-muted-foreground mb-1.5">
                  Similar Themes
                </h4>
                <div className="space-y-1.5">
                  {similarThemes.map((sim) => (
                    <button
                      key={sim.theme_id}
                      type="button"
                      onClick={() => onSelectTheme(sim)}
                      className="w-full rounded-lg border border-border bg-card px-2.5 py-1.5 text-left hover:border-primary/40 flex items-center justify-between gap-2 cursor-pointer"
                    >
                      <span className="text-xs font-medium text-foreground truncate">{sim.name}</span>
                      <ArrowRight className="h-3 w-3 text-muted-foreground shrink-0" />
                    </button>
                  ))}
                </div>
              </div>
            )}
          </aside>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-3 border-t border-border px-5 py-3 bg-background-lighter/60">
          <label className="flex items-center gap-2 text-xs text-muted-foreground cursor-pointer">
            <input
              type="checkbox"
              checked={seedMissing}
              disabled={missingTemplates.length === 0}
              onChange={(e) => setSeedMissing(e.target.checked)}
              className="rounded border-border"
            />
            <span>
              {missingTemplates.length > 0
                ? `Also add ${missingTemplates.length} missing starter template page(s) (never overwrites existing pages)`
                : "All starter template slugs already exist in this microsite"}
            </span>
          </label>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={onClose}
              className="rounded-lg border border-border bg-card px-3 py-1.5 text-xs font-medium text-foreground hover:bg-muted cursor-pointer"
            >
              Cancel
            </button>
            <button
              type="button"
              onClick={() => onApply(theme, seedMissing)}
              className="inline-flex items-center gap-1.5 rounded-lg bg-primary px-4 py-1.5 text-xs font-semibold text-primary-foreground hover:opacity-90 cursor-pointer"
            >
              <Check className="h-3.5 w-3.5" />
              <span>{isActiveTheme ? "Re-apply Theme" : "Apply Theme (Preserve Content)"}</span>
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
