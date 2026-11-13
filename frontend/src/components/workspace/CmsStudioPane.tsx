// [LAYER: UI]
import { useEffect, useMemo, useState } from "react";
import {
  ArrowDown,
  ArrowUp,
  Copy,
  FilePlus2,
  LayoutTemplate,
  Lock,
  Palette,
  Sparkles,
  Trash2,
} from "lucide-react";
import { CmsSectionEditor } from "@/components/workspace/CmsSectionEditor";
import {
  ACCENT_HEX_MAP,
  buildMicroStylesCss,
  createBlueprintPage,
  createDefaultSection,
  extractMicroPagesFromFiles,
  extractMicroThemeFromFiles,
  serializeMicroPagesFile,
  slugifyPageTitle,
  type MicroAccent,
  type MicroFont,
  type MicroRadius,
  type MicroSurface,
  type MicroThemeConfig,
  type PageBlueprintKind,
} from "@/lib/micro-cms-sync";
import { cn } from "@/lib/utils";
import type { AppFile, CmsPageOverlay, CmsSectionBlock } from "@/types/galxai";

interface CmsStudioPaneProps {
  files: AppFile[];
  isStreaming?: boolean;
  onUpdateFile: (path: string, content: string) => void;
  onAskAgent: (prompt: string) => void;
}

type StudioSection = "pages" | "design";

export function CmsStudioPane({
  files,
  isStreaming = false,
  onUpdateFile,
  onAskAgent,
}: CmsStudioPaneProps) {
  const [section, setSection] = useState<StudioSection>("pages");
  const pages = useMemo(() => extractMicroPagesFromFiles(files), [files]);
  const theme = useMemo(() => extractMicroThemeFromFiles(files), [files]);
  const [selectedSlug, setSelectedSlug] = useState<string>(pages[0]?.slug ?? "");

  useEffect(() => {
    if (pages.length > 0 && !pages.some((p) => p.slug === selectedSlug)) {
      setSelectedSlug(pages[0].slug);
    }
  }, [pages, selectedSlug]);

  const activePage =
    pages.find((p) => p.slug === selectedSlug) ?? pages[0] ?? null;

  const commitOverlay = (
    nextTheme: MicroThemeConfig,
    nextPages: CmsPageOverlay[],
    syncCss = false,
  ) => {
    onUpdateFile(
      "src/micro/pages.ts",
      serializeMicroPagesFile(nextTheme, nextPages),
    );
    if (syncCss) {
      onUpdateFile("src/styles.css", buildMicroStylesCss(nextTheme));
    }
  };

  const handleAddPage = (blueprint: PageBlueprintKind = "blank") => {
    const newPage = createBlueprintPage(
      blueprint,
      pages.map((p) => p.slug),
    );
    commitOverlay(theme, [...pages, newPage]);
    setSelectedSlug(newPage.slug);
  };

  const handleAddSection = (type: CmsSectionBlock["type"]) => {
    if (!activePage) return;
    const nextSections = [...(activePage.sections ?? []), createDefaultSection(type)];
    updateActivePage({ sections: nextSections });
  };

  const handleRemoveSection = (sectionId: string) => {
    if (!activePage) return;
    updateActivePage({
      sections: (activePage.sections ?? []).filter((s) => s.id !== sectionId),
    });
  };

  const handleUpdateSection = (updated: CmsSectionBlock) => {
    if (!activePage) return;
    updateActivePage({
      sections: (activePage.sections ?? []).map((s) =>
        s.id === updated.id ? updated : s,
      ),
    });
  };

  const handleDuplicatePage = (page: CmsPageOverlay) => {
    const copySlug = `${page.slug}-copy-${Date.now().toString(36).slice(-3)}`;
    const copy: CmsPageOverlay = {
      ...page,
      slug: copySlug,
      title: `${page.title} (Copy)`,
      body: [...page.body],
    };
    commitOverlay(theme, [...pages, copy]);
    setSelectedSlug(copySlug);
  };

  const handleDeletePage = (slug: string) => {
    if (pages.length <= 1) return;
    const next = pages.filter((p) => p.slug !== slug);
    commitOverlay(theme, next);
    if (selectedSlug === slug && next[0]) {
      setSelectedSlug(next[0].slug);
    }
  };

  const handleMovePage = (index: number, delta: -1 | 1) => {
    const target = index + delta;
    if (target < 0 || target >= pages.length) return;
    const next = [...pages];
    const [moved] = next.splice(index, 1);
    next.splice(target, 0, moved);
    commitOverlay(theme, next);
  };

  const updateActivePage = (patch: Partial<CmsPageOverlay>) => {
    if (!activePage) return;
    const next = pages.map((p) =>
      p.slug === activePage.slug ? { ...p, ...patch } : p,
    );
    commitOverlay(theme, next);
    if (patch.slug) setSelectedSlug(patch.slug);
  };

  const updateTheme = (patch: Partial<MicroThemeConfig>) => {
    const nextTheme = { ...theme, ...patch };
    commitOverlay(nextTheme, pages, true);
  };

  if (pages.length === 0) {
    return (
      <div className="flex flex-1 flex-col items-center justify-center p-6 text-center space-y-3">
        <LayoutTemplate className="h-8 w-8 text-muted-foreground/60" />
        <div className="space-y-1 max-w-xs">
          <p className="text-xs font-semibold text-foreground">
            No HEAV3NS-MICRO page overlay found
          </p>
          <p className="text-[11px] text-muted-foreground">
            Generate or open a CMS app with <code>src/micro/pages.ts</code> to
            edit pages and design tokens visually.
          </p>
        </div>
      </div>
    );
  }

  return (
    <div className="flex flex-1 min-h-0 flex-col overflow-hidden bg-background">
      {/* Studio Sub-header */}
      <div className="flex items-center justify-between gap-2 border-b border-border px-4 py-2 bg-background-lighter/60 shrink-0">
        <div className="flex items-center gap-1 rounded-lg border border-border bg-background p-0.5">
          <button
            type="button"
            onClick={() => setSection("pages")}
            className={cn(
              "flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition-colors cursor-pointer",
              section === "pages"
                ? "bg-card text-foreground shadow-2xs border border-border/60"
                : "text-muted-foreground hover:text-foreground",
            )}
          >
            <LayoutTemplate className="h-3.5 w-3.5" />
            <span>Pages ({pages.length})</span>
          </button>
          <button
            type="button"
            onClick={() => setSection("design")}
            className={cn(
              "flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition-colors cursor-pointer",
              section === "design"
                ? "bg-card text-foreground shadow-2xs border border-border/60"
                : "text-muted-foreground hover:text-foreground",
            )}
          >
            <Palette className="h-3.5 w-3.5" />
            <span>Design</span>
          </button>
        </div>

        <span className="inline-flex items-center gap-1 rounded-full border border-emerald-500/30 bg-emerald-500/10 px-2.5 py-0.5 text-[10px] font-medium text-emerald-700 dark:text-emerald-300">
          <Lock className="h-3 w-3" />
          <span>Core Immutable · Live Overlay</span>
        </span>
      </div>

      {section === "pages" ? (
        <div className="flex flex-1 min-h-0 overflow-hidden flex-col sm:flex-row">
          {/* Page Tree */}
          <aside className="w-full sm:w-56 shrink-0 border-b sm:border-b-0 sm:border-r border-border bg-background-lighter/30 flex flex-col min-h-0 max-h-48 sm:max-h-none">
            <div className="px-3 py-2 border-b border-border/60 space-y-1.5">
              <div className="flex items-center justify-between">
                <span className="text-[10px] font-semibold uppercase tracking-wider text-muted-foreground">
                  Site Pages
                </span>
                <button
                  type="button"
                  onClick={() => handleAddPage("blank")}
                  className="inline-flex items-center gap-1 rounded-md border border-border bg-card px-2 py-0.5 text-[11px] font-medium text-foreground hover:border-primary/40 transition-colors cursor-pointer"
                >
                  <FilePlus2 className="h-3 w-3" />
                  <span>Add</span>
                </button>
              </div>
              <div className="flex flex-wrap gap-1">
                {(["pricing", "faq", "changelog"] as const).map((bp) => (
                  <button
                    key={bp}
                    type="button"
                    onClick={() => handleAddPage(bp)}
                    className="rounded-md border border-border/80 bg-background px-1.5 py-0.5 text-[10px] font-medium capitalize text-muted-foreground hover:text-foreground hover:border-primary/40 cursor-pointer"
                  >
                    + {bp}
                  </button>
                ))}
              </div>
            </div>
            <div className="flex-1 overflow-y-auto p-2 space-y-1">
              {pages.map((p, idx) => {
                const selected = activePage?.slug === p.slug;
                return (
                  <div
                    key={p.slug}
                    className={cn(
                      "group flex items-center justify-between gap-1 rounded-lg border px-2.5 py-2 text-left transition-colors",
                      selected
                        ? "border-primary/40 bg-primary/8 text-foreground"
                        : "border-transparent hover:bg-muted/50 text-muted-foreground",
                    )}
                  >
                    <button
                      type="button"
                      onClick={() => setSelectedSlug(p.slug)}
                      className="min-w-0 flex-1 text-left cursor-pointer"
                    >
                      <div className="truncate text-xs font-medium text-foreground">
                        {p.title}
                      </div>
                      <div className="truncate font-mono text-[10px] text-muted-foreground">
                        /{p.slug}
                      </div>
                    </button>
                    <div className="flex items-center gap-0.5 opacity-70 group-hover:opacity-100">
                      <button
                        type="button"
                        disabled={idx === 0}
                        onClick={() => handleMovePage(idx, -1)}
                        aria-label={`Move ${p.title} up`}
                        className="p-0.5 hover:text-foreground disabled:opacity-25 cursor-pointer"
                      >
                        <ArrowUp className="h-3 w-3" />
                      </button>
                      <button
                        type="button"
                        disabled={idx === pages.length - 1}
                        onClick={() => handleMovePage(idx, 1)}
                        aria-label={`Move ${p.title} down`}
                        className="p-0.5 hover:text-foreground disabled:opacity-25 cursor-pointer"
                      >
                        <ArrowDown className="h-3 w-3" />
                      </button>
                    </div>
                  </div>
                );
              })}
            </div>
          </aside>

          {/* Active Page Inspector */}
          {activePage && (
            <div className="flex-1 min-h-0 overflow-y-auto p-4 space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <h3 className="text-sm font-semibold text-foreground">
                    {activePage.title}
                  </h3>
                  <p className="font-mono text-[11px] text-muted-foreground">
                    src/micro/pages.ts · /{activePage.slug}
                  </p>
                </div>
                <div className="flex items-center gap-1.5">
                  <button
                    type="button"
                    disabled={isStreaming}
                    onClick={() =>
                      onAskAgent(
                        `Rewrite and enrich the "${activePage.title}" (/${activePage.slug}) page in HEAV3NS-MICRO with sharper editorial copy.`,
                      )
                    }
                    className="inline-flex items-center gap-1.5 rounded-lg border border-primary/30 bg-primary/10 px-2.5 py-1 text-xs font-medium text-primary hover:bg-primary/15 disabled:opacity-50 cursor-pointer"
                  >
                    <Sparkles className="h-3.5 w-3.5" />
                    <span>Ask Agent</span>
                  </button>
                  <button
                    type="button"
                    onClick={() => handleDuplicatePage(activePage)}
                    title="Duplicate page"
                    aria-label="Duplicate page"
                    className="rounded-lg border border-border bg-card p-1.5 text-muted-foreground hover:text-foreground cursor-pointer"
                  >
                    <Copy className="h-3.5 w-3.5" />
                  </button>
                  <button
                    type="button"
                    disabled={pages.length <= 1}
                    onClick={() => handleDeletePage(activePage.slug)}
                    title="Delete page"
                    aria-label="Delete page"
                    className="rounded-lg border border-border bg-card p-1.5 text-muted-foreground hover:text-destructive disabled:opacity-30 cursor-pointer"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
              </div>

              <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                <label className="space-y-1 block">
                  <span className="text-[11px] font-medium text-muted-foreground">
                    Page Title
                  </span>
                  <input
                    type="text"
                    value={activePage.title}
                    onChange={(e) => updateActivePage({ title: e.target.value })}
                    className="w-full rounded-lg border border-border bg-card px-3 py-1.5 text-xs text-foreground focus:border-primary focus:outline-none"
                  />
                </label>
                <label className="space-y-1 block">
                  <span className="text-[11px] font-medium text-muted-foreground">
                    URL Slug
                  </span>
                  <input
                    type="text"
                    value={activePage.slug}
                    onChange={(e) =>
                      updateActivePage({ slug: slugifyPageTitle(e.target.value) })
                    }
                    className="w-full rounded-lg border border-border bg-card px-3 py-1.5 font-mono text-xs text-foreground focus:border-primary focus:outline-none"
                  />
                </label>
              </div>

              <label className="space-y-1 block">
                <span className="text-[11px] font-medium text-muted-foreground">
                  Section Badge
                </span>
                <input
                  type="text"
                  value={activePage.badge}
                  onChange={(e) => updateActivePage({ badge: e.target.value })}
                  className="w-full rounded-lg border border-border bg-card px-3 py-1.5 text-xs text-foreground focus:border-primary focus:outline-none"
                />
              </label>

              <label className="space-y-1 block">
                <span className="text-[11px] font-medium text-muted-foreground">
                  Lead Summary
                </span>
                <textarea
                  rows={2}
                  value={activePage.summary}
                  onChange={(e) => updateActivePage({ summary: e.target.value })}
                  className="w-full rounded-lg border border-border bg-card px-3 py-2 text-xs text-foreground focus:border-primary focus:outline-none"
                />
              </label>

              <label className="space-y-1 block">
                <span className="text-[11px] font-medium text-muted-foreground">
                  Body Paragraphs (blank line separates blocks)
                </span>
                <textarea
                  rows={5}
                  value={activePage.body.join("\n\n")}
                  onChange={(e) =>
                    updateActivePage({
                      body: e.target.value
                        .split(/\n{2,}/)
                        .map((b) => b.trim())
                        .filter(Boolean),
                    })
                  }
                  className="w-full rounded-lg border border-border bg-card px-3 py-2 text-xs leading-relaxed text-foreground focus:border-primary focus:outline-none"
                />
              </label>

              {/* Wix/Framer-style Section Blocks Builder */}
              <div className="space-y-2 border-t border-border/60 pt-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <span className="text-[11px] font-semibold text-foreground">
                    Page Sections ({activePage.sections?.length ?? 0})
                  </span>
                  <div className="flex flex-wrap gap-1">
                    {(["stats", "cards", "faq", "cta"] as const).map((kind) => (
                      <button
                        key={kind}
                        type="button"
                        onClick={() => handleAddSection(kind)}
                        className="rounded-md border border-border bg-card px-2 py-0.5 text-[10px] font-medium uppercase tracking-wide text-muted-foreground hover:text-foreground hover:border-primary/40 cursor-pointer"
                      >
                        + {kind}
                      </button>
                    ))}
                  </div>
                </div>
                {(activePage.sections ?? []).map((sec) => (
                  <CmsSectionEditor
                    key={sec.id}
                    section={sec}
                    onChange={handleUpdateSection}
                    onRemove={() => handleRemoveSection(sec.id)}
                  />
                ))}
              </div>
            </div>
          )}
        </div>
      ) : (
        /* Framer-style Design & Theme Inspector */
        <div className="flex-1 min-h-0 overflow-y-auto p-4 space-y-5">
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <label className="space-y-1 block">
              <span className="text-[11px] font-medium text-muted-foreground">
                Site Title
              </span>
              <input
                type="text"
                value={theme.siteTitle}
                onChange={(e) => updateTheme({ siteTitle: e.target.value })}
                className="w-full rounded-lg border border-border bg-card px-3 py-1.5 text-xs text-foreground focus:border-primary focus:outline-none"
              />
            </label>
            <label className="space-y-1 block">
              <span className="text-[11px] font-medium text-muted-foreground">
                Tagline / Subtitle
              </span>
              <input
                type="text"
                value={theme.subtitle}
                onChange={(e) => updateTheme({ subtitle: e.target.value })}
                className="w-full rounded-lg border border-border bg-card px-3 py-1.5 text-xs text-foreground focus:border-primary focus:outline-none"
              />
            </label>
          </div>

          <div className="space-y-2">
            <span className="text-[11px] font-medium text-muted-foreground block">
              Accent Palette
            </span>
            <div className="flex flex-wrap gap-2">
              {(Object.keys(ACCENT_HEX_MAP) as MicroAccent[]).map((key) => {
                const active = theme.accentClass === key;
                return (
                  <button
                    key={key}
                    type="button"
                    onClick={() => updateTheme({ accentClass: key })}
                    className={cn(
                      "flex items-center gap-2 rounded-lg border px-3 py-1.5 text-xs font-medium capitalize transition-colors cursor-pointer",
                      active
                        ? "border-primary bg-primary/10 text-foreground"
                        : "border-border bg-card text-muted-foreground hover:text-foreground",
                    )}
                  >
                    <span
                      className="h-3 w-3 rounded-full"
                      style={{ backgroundColor: ACCENT_HEX_MAP[key].primary }}
                    />
                    <span>{key}</span>
                  </button>
                );
              })}
            </div>
          </div>

          <div className="space-y-2">
            <span className="text-[11px] font-medium text-muted-foreground block">
              Surface Theme
            </span>
            <div className="grid grid-cols-3 gap-2">
              {(
                [
                  { id: "light", label: "Crisp Light" },
                  { id: "paper", label: "Warm Paper" },
                  { id: "dark", label: "Midnight" },
                ] as { id: MicroSurface; label: string }[]
              ).map((opt) => (
                <button
                  key={opt.id}
                  type="button"
                  onClick={() => updateTheme({ surface: opt.id })}
                  className={cn(
                    "rounded-lg border px-3 py-2 text-xs font-medium transition-colors cursor-pointer",
                    theme.surface === opt.id
                      ? "border-primary bg-primary/10 text-foreground"
                      : "border-border bg-card text-muted-foreground hover:text-foreground",
                  )}
                >
                  {opt.label}
                </button>
              ))}
            </div>
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
            <div className="space-y-2">
              <span className="text-[11px] font-medium text-muted-foreground block">
                Typography
              </span>
              <div className="flex gap-1.5">
                {(["sans", "serif", "mono"] as MicroFont[]).map((font) => (
                  <button
                    key={font}
                    type="button"
                    onClick={() => updateTheme({ font })}
                    className={cn(
                      "flex-1 rounded-lg border px-2.5 py-1.5 text-xs font-medium capitalize transition-colors cursor-pointer",
                      theme.font === font
                        ? "border-primary bg-primary/10 text-foreground"
                        : "border-border bg-card text-muted-foreground hover:text-foreground",
                    )}
                  >
                    {font}
                  </button>
                ))}
              </div>
            </div>

            <div className="space-y-2">
              <span className="text-[11px] font-medium text-muted-foreground block">
                Corner Radius
              </span>
              <div className="flex gap-1.5">
                {(["sharp", "rounded", "pill"] as MicroRadius[]).map((radius) => (
                  <button
                    key={radius}
                    type="button"
                    onClick={() => updateTheme({ radius })}
                    className={cn(
                      "flex-1 rounded-lg border px-2.5 py-1.5 text-xs font-medium capitalize transition-colors cursor-pointer",
                      theme.radius === radius
                        ? "border-primary bg-primary/10 text-foreground"
                        : "border-border bg-card text-muted-foreground hover:text-foreground",
                    )}
                  >
                    {radius}
                  </button>
                ))}
              </div>
            </div>
          </div>

          <div className="rounded-xl border border-border bg-background-lighter/60 p-3.5 text-xs space-y-1">
            <div className="flex items-center gap-1.5 font-semibold text-foreground">
              <Lock className="h-3.5 w-3.5 text-emerald-600" />
              <span>HEAV3NS-PRESS Core Runtime</span>
            </div>
            <p className="text-[11px] text-muted-foreground">
              <code>press.runtime.json</code> (CAS-SHA256, WAL-AppendOnly, Atom/RSS/Sitemap/llms.txt)
              is locked. All Framer-style theme & page edits stay isolated in{" "}
              <code>HEAV3NS-MICRO</code>.
            </p>
          </div>
        </div>
      )}
    </div>
  );
}

