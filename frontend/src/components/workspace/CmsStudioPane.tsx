// [LAYER: UI]
import { useEffect, useMemo, useState } from "react";
import {
  ArrowDown,
  ArrowUp,
  Copy,
  ExternalLink,
  Eye,
  FilePlus2,
  GripVertical,
  LayoutTemplate,
  Lock,
  Palette,
  QrCode,
  RotateCcw,
  Search,
  Sparkles,
  Trash2,
} from "lucide-react";
import { BioQrModal, type BioQrTarget } from "@/components/workspace/BioQrModal";
import { CmsDesignPanel } from "@/components/workspace/CmsDesignPanel";
import { CmsPageNavControls } from "@/components/workspace/CmsPageNavControls";
import { CmsPageTranslationBar } from "@/components/workspace/CmsPageTranslationBar";
import { CmsSectionEditor } from "@/components/workspace/CmsSectionEditor";
import { resolveSiteNavigation } from "@/lib/cms-nav";
import { getCmsLocaleSpec, normalizeCmsLocale } from "@/lib/cms-i18n";
import {
  buildMicroStylesCss,
  createBlueprintPage,
  createDefaultSection,
  ensureStandardSitePages,
  extractMicroPagesFromFiles,
  extractMicroThemeFromFiles,
  findMissingStandardBlueprints,
  serializeMicroPagesFile,
  slugifyPageTitle,
  type MicroThemeConfig,
  type PageBlueprintKind,
} from "@/lib/micro-cms-sync";
import { cn } from "@/lib/utils";
import type { AppFile, CmsPageOverlay, CmsSectionBlock } from "@/types/galxai";

export type StudioSection = "pages" | "design";

interface CmsStudioPaneProps {
  files: AppFile[];
  isStreaming?: boolean;
  publishedSlug?: string;
  syncStatus?: "idle" | "saving" | "saved" | "local";
  activeSection?: StudioSection;
  previewLocale?: string;
  onSelectSection?: (section: StudioSection) => void;
  onPreviewLocaleChange?: (locale: string) => void;
  onOpenPreview?: () => void;
  onUpdateFile: (path: string, content: string) => void;
  onAskAgent: (prompt: string) => void;
}

export function CmsStudioPane({
  files,
  isStreaming = false,
  publishedSlug,
  syncStatus = "idle",
  activeSection,
  previewLocale,
  onSelectSection,
  onPreviewLocaleChange,
  onOpenPreview,
  onUpdateFile,
  onAskAgent,
}: CmsStudioPaneProps) {
  const [internalSection, setInternalSection] = useState<StudioSection>("pages");
  const section = activeSection ?? internalSection;
  const setSection = (next: StudioSection) => {
    setInternalSection(next);
    onSelectSection?.(next);
  };
  const [pageQuery, setPageQuery] = useState("");
  const [lastDeletedPage, setLastDeletedPage] = useState<CmsPageOverlay | null>(null);
  const [draggedPageIdx, setDraggedPageIdx] = useState<number | null>(null);
  const [dragOverPageIdx, setDragOverPageIdx] = useState<number | null>(null);
  const [draggedSecIdx, setDraggedSecIdx] = useState<number | null>(null);
  const [dragOverSecIdx, setDragOverSecIdx] = useState<number | null>(null);
  const [qrTarget, setQrTarget] = useState<BioQrTarget | null>(null);
  const [editingLocale, setEditingLocale] = useState<string>("base");
  const pages = useMemo(() => extractMicroPagesFromFiles(files), [files]);
  const theme = useMemo(() => extractMicroThemeFromFiles(files), [files]);
  const navPlan = useMemo(() => resolveSiteNavigation(pages), [pages]);
  const missingStandardPages = useMemo(
    () => findMissingStandardBlueprints(pages),
    [pages],
  );
  const [selectedSlug, setSelectedSlug] = useState<string>(pages[0]?.slug ?? "");

  const filteredPages = useMemo(() => {
    const q = pageQuery.trim().toLowerCase();
    if (!q) return pages;
    return pages.filter(
      (p) =>
        p.title.toLowerCase().includes(q) ||
        p.slug.toLowerCase().includes(q) ||
        p.badge.toLowerCase().includes(q),
    );
  }, [pages, pageQuery]);

  useEffect(() => {
    if (pages.length > 0 && !pages.some((p) => p.slug === selectedSlug)) {
      setSelectedSlug(pages[0].slug);
    }
  }, [pages, selectedSlug]);

  const activePageIdx = Math.max(
    0,
    pages.findIndex((p) => p.slug === selectedSlug),
  );
  const activePage = pages[activePageIdx] ?? null;
  const isDuplicateSlug = Boolean(
    activePage &&
      pages.some(
        (p, i) => i !== activePageIdx && p.slug.trim() === activePage.slug.trim(),
      ),
  );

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
      theme.siteTitle,
    );
    commitOverlay(theme, [...pages, newPage]);
    setSelectedSlug(newPage.slug);
  };

  const handleAddMissingStandardPages = () => {
    const nextPages = ensureStandardSitePages(pages, theme.siteTitle);
    if (nextPages.length === pages.length) return;
    commitOverlay(theme, nextPages);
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

  const handleMoveSection = (index: number, delta: -1 | 1) => {
    handleReorderSection(index, index + delta);
  };

  const handleReorderSection = (fromIndex: number, toIndex: number) => {
    if (!activePage) return;
    const list = [...(activePage.sections ?? [])];
    if (
      fromIndex === toIndex ||
      fromIndex < 0 ||
      toIndex < 0 ||
      fromIndex >= list.length ||
      toIndex >= list.length
    ) {
      return;
    }
    const [moved] = list.splice(fromIndex, 1);
    list.splice(toIndex, 0, moved);
    updateActivePage({ sections: list });
  };

  const handleDuplicateSection = (index: number) => {
    if (!activePage) return;
    const list = [...(activePage.sections ?? [])];
    const source = list[index];
    if (!source) return;
    const clone: CmsSectionBlock = {
      ...JSON.parse(JSON.stringify(source)),
      id: `sec_${Date.now().toString(36)}_${Math.random().toString(36).slice(2, 6)}`,
      heading: source.heading ? `${source.heading} (Copy)` : "Section (Copy)",
    };
    list.splice(index + 1, 0, clone);
    updateActivePage({ sections: list });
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
    const deleted = pages.find((p) => p.slug === slug) ?? null;
    const next = pages.filter((p) => p.slug !== slug);
    setLastDeletedPage(deleted);
    commitOverlay(theme, next);
    if (selectedSlug === slug && next[0]) {
      setSelectedSlug(next[0].slug);
    }
  };

  const handleRestoreDeletedPage = () => {
    if (!lastDeletedPage) return;
    const slug = pages.some((p) => p.slug === lastDeletedPage.slug)
      ? `${lastDeletedPage.slug}-restored`
      : lastDeletedPage.slug;
    const restored = { ...lastDeletedPage, slug };
    commitOverlay(theme, [...pages, restored]);
    setSelectedSlug(restored.slug);
    setLastDeletedPage(null);
  };

  const handleMovePage = (index: number, delta: -1 | 1) => {
    handleReorderPage(index, index + delta);
  };

  const handleReorderPage = (fromIndex: number, toIndex: number) => {
    if (
      fromIndex === toIndex ||
      fromIndex < 0 ||
      toIndex < 0 ||
      fromIndex >= pages.length ||
      toIndex >= pages.length
    ) {
      return;
    }
    const next = [...pages];
    const [moved] = next.splice(fromIndex, 1);
    next.splice(toIndex, 0, moved);
    commitOverlay(theme, next);
  };

  const updateActivePage = (patch: Partial<CmsPageOverlay>) => {
    if (!activePage) return;
    const next = pages.map((p, i) =>
      i === activePageIdx ? { ...p, ...patch } : p,
    );
    commitOverlay(theme, next);
    if (patch.slug !== undefined) setSelectedSlug(patch.slug);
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
            Initialize <code>src/micro/pages.ts</code> to edit pages, sections,
            and design tokens visually.
          </p>
        </div>
        <button
          type="button"
          onClick={() => handleAddPage("blank")}
          className="inline-flex items-center gap-1.5 rounded-lg border border-primary/40 bg-primary/10 px-3 py-1.5 text-xs font-medium text-primary hover:bg-primary/15 transition-colors cursor-pointer"
        >
          <FilePlus2 className="h-3.5 w-3.5" />
          <span>Initialize HEAV3NS-MICRO Overlay</span>
        </button>
      </div>
    );
  }

  return (
    <div className="flex flex-1 min-h-0 flex-col overflow-hidden bg-background">
      {/* Studio Sub-header */}
      <div className="flex items-center justify-between gap-2 border-b border-border px-4 py-2 bg-background-lighter/60 shrink-0">
        <div
          role="tablist"
          aria-label="CMS Studio sections"
          className="flex items-center gap-1 rounded-lg border border-border bg-background p-0.5"
        >
          <button
            type="button"
            role="tab"
            aria-selected={section === "pages"}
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
            role="tab"
            aria-selected={section === "design"}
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

        <div className="flex items-center gap-2 flex-wrap">
          {syncStatus !== "idle" && (
            <span
              aria-live="polite"
              className={cn(
                "rounded-full border px-2 py-0.5 text-[10px] font-medium",
                syncStatus === "saving" &&
                  "border-amber-500/30 bg-amber-500/10 text-amber-700 dark:text-amber-300",
                syncStatus === "saved" &&
                  "border-emerald-500/30 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300",
                syncStatus === "local" &&
                  "border-border bg-muted/60 text-muted-foreground",
              )}
            >
              {syncStatus === "saving"
                ? "Syncing…"
                : syncStatus === "saved"
                  ? "Synced"
                  : "Local draft"}
            </span>
          )}
          {onOpenPreview && (
            <button
              type="button"
              onClick={onOpenPreview}
              className="inline-flex items-center gap-1 rounded-full border border-border bg-card px-2.5 py-0.5 text-[10px] font-medium text-foreground hover:border-primary/40 transition-colors cursor-pointer"
            >
              <Eye className="h-2.5 w-2.5 text-primary" />
              <span>Open Canvas</span>
            </button>
          )}
          {publishedSlug && (
            <>
              <a
                href={`/v1/cms/sites/${encodeURIComponent(publishedSlug)}/preview`}
                target="_blank"
                rel="noreferrer"
                className="inline-flex items-center gap-1 rounded-full border border-primary/30 bg-primary/10 px-2.5 py-0.5 text-[10px] font-medium text-primary hover:bg-primary/15 transition-colors"
              >
                <span>Preview Site</span>
                <ExternalLink className="h-2.5 w-2.5" />
              </a>
              <a
                href={`/v1/cms/sites/${encodeURIComponent(publishedSlug)}/bio`}
                target="_blank"
                rel="noreferrer"
                className="inline-flex items-center gap-1 rounded-full border border-border bg-card px-2.5 py-0.5 text-[10px] font-medium text-foreground hover:border-primary/40 transition-colors"
              >
                <span>Link in Bio</span>
                <ExternalLink className="h-2.5 w-2.5" />
              </a>
              <button
                type="button"
                onClick={() =>
                  setQrTarget({
                    label: `${theme.siteTitle} · Link in Bio`,
                    url: `${window.location.origin}/v1/cms/sites/${encodeURIComponent(publishedSlug)}/bio`,
                    publishedSlug,
                  })
                }
                className="inline-flex items-center gap-1 rounded-full border border-border bg-card px-2.5 py-0.5 text-[10px] font-medium text-foreground hover:border-primary/40 transition-colors cursor-pointer"
              >
                <QrCode className="h-2.5 w-2.5 text-primary" />
                <span>Bio QR</span>
              </button>
              <a
                href={`/v1/cms/sites/${encodeURIComponent(publishedSlug)}/admin`}
                target="_blank"
                rel="noreferrer"
                className="inline-flex items-center gap-1 rounded-full border border-border bg-card px-2.5 py-0.5 text-[10px] font-medium text-foreground hover:border-primary/40 transition-colors"
              >
                <span>Analytics</span>
                <ExternalLink className="h-2.5 w-2.5" />
              </a>
            </>
          )}
          <span className="hidden sm:inline-flex items-center gap-1 rounded-full border border-emerald-500/30 bg-emerald-500/10 px-2.5 py-0.5 text-[10px] font-medium text-emerald-700 dark:text-emerald-300">
            <Lock className="h-3 w-3" />
            <span>Core Immutable</span>
          </span>
        </div>
      </div>

      {lastDeletedPage && (
        <div className="flex items-center justify-between gap-2 border-b border-amber-500/25 bg-amber-500/10 px-4 py-1.5 text-xs text-amber-800 dark:text-amber-200">
          <span>
            Removed page <strong>{lastDeletedPage.title}</strong>.
          </span>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={handleRestoreDeletedPage}
              className="inline-flex items-center gap-1 font-medium underline underline-offset-2 hover:opacity-80 cursor-pointer"
            >
              <RotateCcw className="h-3 w-3" />
              <span>Restore</span>
            </button>
            <button
              type="button"
              onClick={() => setLastDeletedPage(null)}
              className="text-[11px] opacity-75 hover:opacity-100 cursor-pointer"
            >
              Dismiss
            </button>
          </div>
        </div>
      )}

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
                {(["bio", "contact", "pricing", "faq", "changelog", "about", "privacy", "cookies", "terms"] as const).map((bp) => (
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
              {missingStandardPages.length > 0 && (
                <button
                  type="button"
                  onClick={handleAddMissingStandardPages}
                  className="w-full rounded-md border border-primary/30 bg-primary/8 px-2 py-1 text-[10px] font-medium text-primary hover:bg-primary/14 transition-colors cursor-pointer text-left"
                >
                  + Add missing standard ({missingStandardPages.join(", ")})
                </button>
              )}
              <div className="relative">
                <Search className="pointer-events-none absolute left-2 top-1/2 h-3 w-3 -translate-y-1/2 text-muted-foreground" />
                <input
                  value={pageQuery}
                  onChange={(e) => setPageQuery(e.target.value)}
                  placeholder="Filter pages..."
                  aria-label="Filter site pages"
                  className="w-full rounded-md border border-border bg-background pl-6 pr-2 py-1 text-[11px] text-foreground placeholder:text-muted-foreground focus:outline-none focus:border-ring"
                />
              </div>
            </div>
            <div className="flex-1 overflow-y-auto p-2 space-y-1">
              {filteredPages.length === 0 ? (
                <div className="px-2 py-4 text-center text-[11px] text-muted-foreground space-y-1">
                  <p>No pages match "{pageQuery}".</p>
                  <button
                    type="button"
                    onClick={() => setPageQuery("")}
                    className="text-primary underline underline-offset-2 cursor-pointer"
                  >
                    Clear filter
                  </button>
                </div>
              ) : (
                filteredPages.map((p) => {
                  const idx = pages.indexOf(p);
                  const selected = idx === activePageIdx;
                  return (
                    <div
                      key={`${p.slug}-${idx}`}
                    draggable={pages.length > 1}
                    onDragStart={(e) => {
                      setDraggedPageIdx(idx);
                      e.dataTransfer.effectAllowed = "move";
                      e.dataTransfer.setData("text/plain", p.slug);
                    }}
                    onDragOver={(e) => {
                      if (draggedPageIdx === null) return;
                      e.preventDefault();
                      setDragOverPageIdx(idx);
                    }}
                    onDrop={(e) => {
                      e.preventDefault();
                      if (draggedPageIdx !== null) {
                        handleReorderPage(draggedPageIdx, idx);
                      }
                      setDraggedPageIdx(null);
                      setDragOverPageIdx(null);
                    }}
                    onDragEnd={() => {
                      setDraggedPageIdx(null);
                      setDragOverPageIdx(null);
                    }}
                    className={cn(
                      "group flex items-center justify-between gap-1 rounded-lg border px-2 py-2 text-left transition-colors",
                      selected
                        ? "border-primary/40 bg-primary/8 text-foreground"
                        : "border-transparent hover:bg-muted/50 text-muted-foreground",
                      dragOverPageIdx === idx &&
                        draggedPageIdx !== idx &&
                        "ring-2 ring-primary/50 border-primary/60",
                    )}
                  >
                    {pages.length > 1 && (
                      <GripVertical
                        aria-hidden="true"
                        className="h-3.5 w-3.5 shrink-0 cursor-grab text-muted-foreground/50 group-hover:text-muted-foreground"
                      />
                    )}
                    <button
                      type="button"
                      onClick={() => setSelectedSlug(p.slug)}
                      className="min-w-0 flex-1 text-left cursor-pointer"
                    >
                      <div className="flex items-center gap-1.5">
                        <span className="truncate text-xs font-medium text-foreground">
                          {p.title}
                        </span>
                        {p.translations && Object.keys(p.translations).length > 0 && (
                          <span className="rounded bg-primary/10 px-1 py-0.5 font-mono text-[9px] font-semibold text-primary shrink-0">
                            {Object.keys(p.translations).length}L
                          </span>
                        )}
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
              }))}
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

              <CmsPageTranslationBar
                enabledLocales={theme.enabledLocales}
                defaultLocale={theme.defaultLocale}
                editingLocale={editingLocale}
                translatedKeys={Object.keys(activePage.translations ?? {})}
                hasOverride={
                  editingLocale !== "base" &&
                  Boolean(activePage.translations?.[editingLocale])
                }
                onChangeLocale={(loc) => {
                  setEditingLocale(loc);
                  if (loc === "base") {
                    onPreviewLocaleChange?.(normalizeCmsLocale(theme.defaultLocale));
                  } else {
                    onPreviewLocaleChange?.(loc);
                  }
                }}
                onCopyBase={() => {
                  if (editingLocale === "base") return;
                  updateActivePage({
                    translations: {
                      ...(activePage.translations ?? {}),
                      [editingLocale]: {
                        title: activePage.title,
                        badge: activePage.badge,
                        summary: activePage.summary,
                        body: [...activePage.body],
                      },
                    },
                  });
                }}
                onAskAiTranslate={() => {
                  if (editingLocale === "base" || isStreaming) return;
                  const spec = getCmsLocaleSpec(editingLocale);
                  onAskAgent(
                    `Translate page "${activePage.title}" (/${activePage.slug}) into ${spec.nativeName} (${spec.code}) inside activePage.translations["${spec.code}"], keeping the tone natural and concise.`,
                  );
                }}
                onPreviewLocale={() => {
                  if (editingLocale !== "base") {
                    onPreviewLocaleChange?.(editingLocale);
                  }
                  onOpenPreview?.();
                }}
                onClearTranslation={() => {
                  if (editingLocale === "base" || !activePage.translations) return;
                  const nextMap = { ...activePage.translations };
                  delete nextMap[editingLocale];
                  updateActivePage({
                    translations:
                      Object.keys(nextMap).length > 0 ? nextMap : undefined,
                  });
                }}
              />

              {(() => {
                const isTranslation = editingLocale !== "base";
                const tr = isTranslation
                  ? activePage.translations?.[editingLocale]
                  : undefined;
                const displayTitle = isTranslation ? (tr?.title ?? "") : activePage.title;
                const displayBadge = isTranslation ? (tr?.badge ?? "") : activePage.badge;
                const displaySummary = isTranslation
                  ? (tr?.summary ?? "")
                  : activePage.summary;
                const displayBody = isTranslation
                  ? (tr?.body ?? []).join("\n\n")
                  : activePage.body.join("\n\n");

                const patchCopy = (
                  field: "title" | "badge" | "summary" | "body",
                  value: string | string[],
                ) => {
                  if (!isTranslation) {
                    updateActivePage({ [field]: value } as Partial<CmsPageOverlay>);
                    return;
                  }
                  const current = activePage.translations?.[editingLocale] ?? {
                    title: activePage.title,
                    badge: activePage.badge,
                    summary: activePage.summary,
                    body: [...activePage.body],
                  };
                  updateActivePage({
                    translations: {
                      ...(activePage.translations ?? {}),
                      [editingLocale]: { ...current, [field]: value },
                    },
                  });
                };

                return (
                  <>
                    <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                      <label className="space-y-1 block">
                        <span className="text-[11px] font-medium text-muted-foreground">
                          {isTranslation ? `Page Title (${editingLocale})` : "Page Title"}
                        </span>
                        <input
                          type="text"
                          value={displayTitle}
                          placeholder={activePage.title}
                          onChange={(e) => patchCopy("title", e.target.value)}
                          className="w-full rounded-lg border border-border bg-card px-3 py-1.5 text-xs text-foreground focus:border-primary focus:outline-none"
                        />
                      </label>
                      <label className="space-y-1 block">
                        <div className="flex items-center justify-between gap-2">
                          <span className="text-[11px] font-medium text-muted-foreground">
                            URL Slug
                          </span>
                          {isDuplicateSlug && (
                            <span role="alert" className="text-[10px] font-medium text-destructive">
                              Duplicate slug
                            </span>
                          )}
                        </div>
                        <input
                          type="text"
                          value={activePage.slug}
                          aria-invalid={isDuplicateSlug}
                          onChange={(e) =>
                            updateActivePage({
                              slug: e.target.value
                                .toLowerCase()
                                .replace(/[^a-z0-9-]+/g, "-"),
                            })
                          }
                          onBlur={() =>
                            updateActivePage({
                              slug: slugifyPageTitle(activePage.slug),
                            })
                          }
                          className={cn(
                            "w-full rounded-lg border bg-card px-3 py-1.5 font-mono text-xs text-foreground focus:outline-none",
                            isDuplicateSlug
                              ? "border-destructive focus:border-destructive"
                              : "border-border focus:border-primary",
                          )}
                        />
                      </label>
                    </div>

                    <label className="space-y-1 block">
                      <span className="text-[11px] font-medium text-muted-foreground">
                        {isTranslation ? `Section Badge (${editingLocale})` : "Section Badge"}
                      </span>
                      <input
                        type="text"
                        value={displayBadge}
                        placeholder={activePage.badge}
                        onChange={(e) => patchCopy("badge", e.target.value)}
                        className="w-full rounded-lg border border-border bg-card px-3 py-1.5 text-xs text-foreground focus:border-primary focus:outline-none"
                      />
                    </label>

                    <CmsPageNavControls
                      page={activePage}
                      navPlan={navPlan}
                      onUpdate={updateActivePage}
                    />

                    <label className="space-y-1 block">
                      <span className="text-[11px] font-medium text-muted-foreground">
                        {isTranslation ? `Lead Summary (${editingLocale})` : "Lead Summary"}
                      </span>
                      <textarea
                        rows={2}
                        value={displaySummary}
                        placeholder={activePage.summary}
                        onChange={(e) => patchCopy("summary", e.target.value)}
                        className="w-full rounded-lg border border-border bg-card px-3 py-2 text-xs text-foreground focus:border-primary focus:outline-none"
                      />
                    </label>

                    <label className="space-y-1 block">
                      <span className="text-[11px] font-medium text-muted-foreground">
                        {isTranslation
                          ? `Body Paragraphs (${editingLocale})`
                          : "Body Paragraphs (blank line separates blocks)"}
                      </span>
                      <textarea
                        rows={5}
                        value={displayBody}
                        placeholder={activePage.body.join("\n\n")}
                        onChange={(e) =>
                          patchCopy(
                            "body",
                            e.target.value
                              .split(/\n{2,}/)
                              .map((b) => b.trim())
                              .filter(Boolean),
                          )
                        }
                        className="w-full rounded-lg border border-border bg-card px-3 py-2 text-xs leading-relaxed text-foreground focus:border-primary focus:outline-none"
                      />
                    </label>
                  </>
                );
              })()}

              {/* Wix/Framer-style Section Blocks Builder */}
              <div className="space-y-2 border-t border-border/60 pt-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <span className="text-[11px] font-semibold text-foreground">
                    Page Sections ({activePage.sections?.length ?? 0})
                  </span>
                  <div className="flex flex-wrap gap-1">
                    {(["stats", "cards", "faq", "cta", "links"] as const).map((kind) => (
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
                {(activePage.sections ?? []).map((sec, sIdx, allSecs) => (
                  <CmsSectionEditor
                    key={sec.id}
                    section={sec}
                    onOpenQr={(t) => setQrTarget({ ...t, publishedSlug })}
                    canMoveUp={sIdx > 0}
                    canMoveDown={sIdx < allSecs.length - 1}
                    draggable={allSecs.length > 1}
                    isDragOver={dragOverSecIdx === sIdx && draggedSecIdx !== sIdx}
                    onDragStart={(e) => {
                      setDraggedSecIdx(sIdx);
                      e.dataTransfer.effectAllowed = "move";
                      e.dataTransfer.setData("text/plain", sec.id);
                    }}
                    onDragOver={(e) => {
                      if (draggedSecIdx === null) return;
                      e.preventDefault();
                      setDragOverSecIdx(sIdx);
                    }}
                    onDrop={(e) => {
                      e.preventDefault();
                      if (draggedSecIdx !== null) {
                        handleReorderSection(draggedSecIdx, sIdx);
                      }
                      setDraggedSecIdx(null);
                      setDragOverSecIdx(null);
                    }}
                    onDragEnd={() => {
                      setDraggedSecIdx(null);
                      setDragOverSecIdx(null);
                    }}
                    onMove={(delta) => handleMoveSection(sIdx, delta)}
                    onDuplicate={() => handleDuplicateSection(sIdx)}
                    onChange={handleUpdateSection}
                    onRemove={() => handleRemoveSection(sec.id)}
                  />
                ))}
              </div>
            </div>
          )}
        </div>
      ) : (
        <CmsDesignPanel
          theme={theme}
          pageCount={pages.length}
          pages={pages}
          previewLocale={previewLocale}
          onSelectPreviewLocale={(loc) => {
            onPreviewLocaleChange?.(loc);
            onOpenPreview?.();
          }}
          onUpdateTheme={updateTheme}
        />
      )}
      <BioQrModal target={qrTarget} onClose={() => setQrTarget(null)} />
    </div>
  );
}

