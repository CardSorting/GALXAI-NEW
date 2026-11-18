// [LAYER: UI]
import { useEffect } from "react";
import { Check, Eye, ShieldCheck, X } from "lucide-react";
import { ThemeWireframeMini } from "@/components/marketplace/ThemeCommunityWidgets";
import { THEME_CATEGORY_LABELS, type CmsThemeManifest } from "@/lib/cms-theme-catalog";

interface CmsThemeCompareModalProps {
  themes: CmsThemeManifest[];
  activeThemeId: string;
  onClose: () => void;
  onPreview: (theme: CmsThemeManifest) => void;
  onApply: (theme: CmsThemeManifest) => void;
  onRemove: (themeId: string) => void;
}

export function CmsThemeCompareModal({
  themes,
  activeThemeId,
  onClose,
  onPreview,
  onApply,
  onRemove,
}: CmsThemeCompareModalProps) {
  useEffect(() => {
    if (themes.length === 0) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [themes.length, onClose]);

  if (themes.length === 0) return null;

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
        aria-label="Compare microsite themes side by side"
        className="flex max-h-[88vh] w-full max-w-5xl flex-col overflow-hidden rounded-2xl border border-border bg-card shadow-2xl"
      >
        <div className="flex items-center justify-between gap-3 border-b border-border px-5 py-3.5 bg-background-lighter/60">
          <div>
            <h3 className="text-sm font-semibold text-foreground">
              Side-by-Side Theme Comparison ({themes.length}/3)
            </h3>
            <p className="text-xs text-muted-foreground">
              Compare visual systems, typography pairings, professions, and bundled page templates before applying.
            </p>
          </div>
          <button
            type="button"
            aria-label="Close comparison dialog"
            onClick={onClose}
            className="rounded-lg p-1.5 text-muted-foreground hover:bg-muted hover:text-foreground cursor-pointer"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex-1 overflow-auto p-5">
          <div
            className="grid gap-4"
            style={{ gridTemplateColumns: `repeat(${themes.length}, minmax(220px, 1fr))` }}
          >
            {themes.map((t) => {
              const isActive = t.theme_id === activeThemeId;
              const contrast = ((t.marketplace.contrast_ratio_milli || 7000) / 1000).toFixed(1);
              return (
                <div
                  key={t.theme_id}
                  className="flex flex-col justify-between rounded-xl border border-border bg-background overflow-hidden"
                >
                  <div>
                    <div
                      className="p-4 border-b"
                      style={{
                        backgroundColor: t.palette.bg,
                        color: t.palette.text,
                        borderColor: t.palette.border,
                      }}
                    >
                      <div className="flex items-center justify-between gap-2 mb-2">
                        <span className="text-[10px] font-semibold uppercase tracking-wider opacity-80">
                          {THEME_CATEGORY_LABELS[t.category]}
                        </span>
                        <button
                          type="button"
                          onClick={() => onRemove(t.theme_id)}
                          aria-label={`Remove ${t.name} from comparison`}
                          className="rounded p-0.5 opacity-75 hover:opacity-100 cursor-pointer"
                        >
                          <X className="h-3.5 w-3.5" />
                        </button>
                      </div>
                      <div
                        className="text-base font-bold truncate"
                        style={{ fontFamily: t.typography.heading_font }}
                      >
                        {t.name}
                      </div>
                      <div className="mt-1 text-[11px] opacity-80 line-clamp-2">{t.tagline}</div>
                      <div className="mt-2.5 overflow-hidden rounded-lg border border-black/15">
                        <ThemeWireframeMini theme={t} />
                      </div>
                      <div className="mt-2.5 flex items-center gap-1.5">
                        {[
                          t.palette.bg,
                          t.palette.surface,
                          t.palette.accent_solid,
                          t.palette.accent,
                          t.palette.text,
                        ].map((hex, i) => (
                          <span
                            key={i}
                            title={hex}
                            className="h-4 w-4 rounded border border-black/20"
                            style={{ backgroundColor: hex }}
                          />
                        ))}
                      </div>
                    </div>

                    <div className="p-3.5 space-y-3 text-xs">
                      <div className="space-y-1">
                        <div className="flex justify-between">
                          <span className="text-muted-foreground">Genre</span>
                          <span className="font-medium capitalize">
                            {t.marketplace.genre.replaceAll("_", " ")}
                          </span>
                        </div>
                        <div className="flex justify-between">
                          <span className="text-muted-foreground">Layout</span>
                          <span className="font-mono">{t.visual.layout_mode}</span>
                        </div>
                        <div className="flex justify-between">
                          <span className="text-muted-foreground">Surface / Accent</span>
                          <span className="font-mono">
                            {t.palette.surface_mode} / {t.palette.accent_key}
                          </span>
                        </div>
                        <div className="flex justify-between">
                          <span className="text-muted-foreground">Font / Density</span>
                          <span className="font-mono">
                            {t.typography.font_preset} / {t.visual.density}
                          </span>
                        </div>
                        <div className="flex justify-between">
                          <span className="text-muted-foreground">WCAG Contrast</span>
                          <span className="inline-flex items-center gap-1 font-mono text-emerald-700 dark:text-emerald-300">
                            <ShieldCheck className="h-3 w-3" />
                            <span>{contrast}:1</span>
                          </span>
                        </div>
                      </div>

                      <div>
                        <div className="text-[10px] font-semibold uppercase tracking-wider text-muted-foreground mb-1">
                          Ideal Professions
                        </div>
                        <div className="flex flex-wrap gap-1">
                          {t.marketplace.professions.map((prof) => (
                            <span
                              key={prof}
                              className="rounded border border-border bg-card px-1.5 py-0.5 text-[10px] text-foreground"
                            >
                              {prof}
                            </span>
                          ))}
                        </div>
                      </div>

                      <div>
                        <div className="text-[10px] font-semibold uppercase tracking-wider text-muted-foreground mb-1">
                          Page Templates ({t.templates.length})
                        </div>
                        <div className="flex flex-wrap gap-1">
                          {t.templates.map((tpl) => (
                            <span
                              key={tpl.template_id}
                              className="rounded bg-primary/10 px-1.5 py-0.5 font-mono text-[10px] text-primary"
                            >
                              /{tpl.slug}
                            </span>
                          ))}
                        </div>
                      </div>

                      <div>
                        <div className="text-[10px] font-semibold uppercase tracking-wider text-muted-foreground mb-1">
                          Components
                        </div>
                        <div className="flex flex-wrap gap-1">
                          {t.components.map((c) => (
                            <span
                              key={c.component_id}
                              className="rounded border border-border px-1.5 py-0.5 text-[10px] text-muted-foreground"
                            >
                              {c.label}
                            </span>
                          ))}
                        </div>
                      </div>
                    </div>
                  </div>

                  <div className="flex items-center gap-2 border-t border-border p-3 bg-background-lighter/40">
                    <button
                      type="button"
                      onClick={() => onPreview(t)}
                      className="flex-1 inline-flex items-center justify-center gap-1 rounded-lg border border-border bg-card px-2.5 py-1.5 text-[11px] font-medium hover:border-primary/40 cursor-pointer"
                    >
                      <Eye className="h-3 w-3" />
                      <span>Preview</span>
                    </button>
                    <button
                      type="button"
                      onClick={() => onApply(t)}
                      className="flex-1 inline-flex items-center justify-center gap-1 rounded-lg bg-primary px-2.5 py-1.5 text-[11px] font-semibold text-primary-foreground hover:opacity-90 cursor-pointer"
                    >
                      <Check className="h-3 w-3" />
                      <span>{isActive ? "Re-apply" : "Apply"}</span>
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      </div>
    </div>
  );
}
