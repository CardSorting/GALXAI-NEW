// [LAYER: UI]
import type { AppFile, FileAction } from "@/types/galxai";
import {
  buildMicroStylesCss,
  createDefaultSection,
  serializeMicroPagesFile,
  type MicroThemeConfig,
} from "./micro-cms-sync.ts";

export interface GeneratedAppBundle {
  appName: string;
  summary: string;
  files: AppFile[];
  fileActions: FileAction[];
}

export function deriveAppName(prompt: string): string {
  const clean = prompt
    .replace(/^(build|create|make|design|generate|publish|launch)\s+(an|a|me\s+a|the)?\s*/i, "")
    .trim();
  const words = clean.split(/\s+/).slice(0, 4).join(" ");
  if (!words) return "Untitled CMS App";
  return words.charAt(0).toUpperCase() + words.slice(1);
}

function buildCoreRuntimeFile(siteTitle: string): AppFile {
  return {
    path: "press.runtime.json",
    language: "json",
    readOnly: true,
    layer: "press-core",
    content: JSON.stringify(
      {
        runtime: "HEAV3NS-PRESS",
        version: "1.0.0",
        coreImmutable: true,
        siteTitle,
        storage: ["CAS-SHA256", "WAL-AppendOnly"],
        syndication: ["Atom", "RSS", "Sitemap", "llms.txt"],
        customizationEngine: "HEAV3NS-MICRO",
        clientStack: "React 19 + TypeScript",
      },
      null,
      2,
    ),
  };
}

function buildCmsAppBundle(params: {
  siteTitle: string;
  subtitle: string;
  accentClass: string;
  pages: { slug: string; title: string; badge: string; summary: string; body: string[] }[];
  summaryText: string;
}): GeneratedAppBundle {
  const theme: MicroThemeConfig = {
    siteTitle: params.siteTitle,
    subtitle: params.subtitle,
    accentClass: params.accentClass,
    surface: "light",
    font: "sans",
    radius: "rounded",
  };

  const enrichedPages = params.pages.map((p, idx) =>
    idx === 0
      ? {
          ...p,
          sections: [createDefaultSection("stats"), createDefaultSection("cards")],
        }
      : p,
  );

  const files: AppFile[] = [
    buildCoreRuntimeFile(params.siteTitle),
    {
      path: "src/micro/pages.ts",
      language: "tsx",
      layer: "micro-overlay",
      content: serializeMicroPagesFile(theme, enrichedPages),
    },
    {
      path: "src/App.tsx",
      language: "tsx",
      layer: "react-client",
      content: `import React, { useState } from "react";
import { CMS_PAGES, MICRO_THEME, type CmsPage, type CmsSectionBlock } from "./micro/pages";

export function App(): React.ReactElement {
  const [activeSlug, setActiveSlug] = useState<string>(CMS_PAGES[0]?.slug ?? "home");
  const [query, setQuery] = useState<string>("");
  const [openFaq, setOpenFaq] = useState<string | null>(null);
  const [ctaClicked, setCtaClicked] = useState<string | null>(null);

  const filteredPages = CMS_PAGES.filter((p: CmsPage) => {
    const q = query.trim().toLowerCase();
    if (!q) return true;
    return (
      p.title.toLowerCase().includes(q) ||
      p.summary.toLowerCase().includes(q) ||
      p.badge.toLowerCase().includes(q)
    );
  });

  const activePage =
    filteredPages.find((p: CmsPage) => p.slug === activeSlug) ??
    filteredPages[0] ??
    CMS_PAGES[0];

  const activeIdx = filteredPages.findIndex((p: CmsPage) => p.slug === activePage?.slug);
  const nextPage =
    filteredPages.length > 1 && activeIdx >= 0
      ? filteredPages[(activeIdx + 1) % filteredPages.length]
      : null;

  return (
    <div className="cms-shell min-h-screen flex flex-col">
      <header className="cms-surface sticky top-0 z-10 border-b px-6 py-3.5 backdrop-blur-md">
        <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-4">
          <div className="flex items-center gap-3">
            <div className="accent-btn flex h-8 w-8 items-center justify-center text-xs font-bold shadow-xs">
              {MICRO_THEME.siteTitle.slice(0, 2).toUpperCase()}
            </div>
            <div>
              <div className="flex items-center gap-2">
                <h1 className="text-base font-semibold tracking-tight">{MICRO_THEME.siteTitle}</h1>
                <span className="accent-badge rounded-full px-2 py-0.5 font-mono text-[10px] font-semibold">
                  HEAV3NS-PRESS
                </span>
              </div>
              <p className="cms-muted text-[11px]">{MICRO_THEME.subtitle}</p>
            </div>
          </div>

          <nav className="flex flex-wrap items-center gap-1.5">
            {CMS_PAGES.map((page: CmsPage) => {
              const isActive = activePage && activePage.slug === page.slug;
              return (
                <button
                  key={page.slug}
                  type="button"
                  onClick={() => setActiveSlug(page.slug)}
                  className={
                    isActive
                      ? "accent-btn px-3 py-1.5 text-xs font-medium shadow-xs"
                      : "cms-surface cms-muted border px-3 py-1.5 text-xs font-medium hover:opacity-80"
                  }
                >
                  {page.title}
                </button>
              );
            })}
          </nav>

          <input
            type="text"
            value={query}
            onChange={(e: React.ChangeEvent<HTMLInputElement>) => setQuery(e.target.value)}
            placeholder="Search pages..."
            className="cms-surface border px-3 py-1.5 text-xs focus:outline-none"
          />
        </div>
      </header>

      <main className="mx-auto w-full max-w-6xl flex-1 space-y-8 px-6 py-8">
        {activePage ? (
          <section className="cms-surface border p-8 shadow-sm">
            <div className="flex flex-wrap items-center justify-between gap-2 pb-4">
              <span className="accent-badge rounded-full px-2.5 py-0.5 text-[11px] font-semibold">
                {activePage.badge}
              </span>
              <span className="cms-muted font-mono text-[11px]">
                /{activePage.slug}
              </span>
            </div>
            <h2 className="text-3xl font-bold tracking-tight sm:text-4xl">
              {activePage.title}
            </h2>
            <p className="cms-muted mt-3 max-w-3xl text-base leading-relaxed">
              {activePage.summary}
            </p>
            <div className="mt-6 grid gap-4 border-t border-current/10 pt-6 text-sm leading-relaxed">
              {activePage.body.map((para: string, idx: number) => (
                <p key={idx} className="leading-7">
                  {para}
                </p>
              ))}
            </div>
            {(activePage.sections ?? []).map((sec: CmsSectionBlock) => (
              <div key={sec.id} className="mt-8 border-t border-current/10 pt-6 space-y-3">
                <h3 className="text-sm font-semibold tracking-tight">{sec.heading}</h3>
                {sec.type === "stats" && (
                  <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
                    {sec.items.map((item, idx) => (
                      <div key={idx} className="cms-surface border p-4">
                        <div className="cms-muted text-[11px] font-medium">{item.label}</div>
                        <div className="mt-1 text-xl font-bold tracking-tight">{item.value}</div>
                      </div>
                    ))}
                  </div>
                )}
                {sec.type === "cards" && (
                  <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
                    {sec.items.map((item, idx) => (
                      <div key={idx} className="cms-surface border p-4 space-y-1.5">
                        <span className="accent-badge inline-block rounded-full px-2 py-0.5 text-[10px] font-semibold">
                          {item.tag}
                        </span>
                        <div className="text-sm font-semibold">{item.title}</div>
                        <p className="cms-muted text-xs leading-relaxed">{item.description}</p>
                      </div>
                    ))}
                  </div>
                )}
                {sec.type === "faq" && (
                  <div className="space-y-2">
                    {sec.items.map((item, idx) => {
                      const faqKey = sec.id + "_" + idx;
                      const isOpen = openFaq === faqKey;
                      return (
                        <div key={idx} className="cms-surface border p-3.5">
                          <button
                            type="button"
                            onClick={() => setOpenFaq(isOpen ? null : faqKey)}
                            className="flex w-full items-center justify-between text-left text-xs font-semibold"
                          >
                            <span>{item.question}</span>
                            <span className="cms-muted font-mono">{isOpen ? "−" : "+"}</span>
                          </button>
                          {isOpen && (
                            <p className="cms-muted mt-2 text-xs leading-relaxed">{item.answer}</p>
                          )}
                        </div>
                      );
                    })}
                  </div>
                )}
                {sec.type === "cta" && (
                  <div className="cms-surface border p-5 flex flex-wrap items-center justify-between gap-4">
                    <div>
                      <div className="text-sm font-semibold">{sec.heading}</div>
                      <p className="cms-muted mt-0.5 text-xs">{sec.subtext}</p>
                    </div>
                    <button
                      type="button"
                      onClick={() => setCtaClicked(sec.id)}
                      className="accent-btn px-4 py-2 text-xs font-semibold shadow-xs"
                    >
                      {ctaClicked === sec.id ? "Ready to Publish ✓" : sec.buttonLabel}
                    </button>
                  </div>
                )}
              </div>
            ))}
            {nextPage && (
              <div className="mt-8 flex items-center justify-between border-t border-current/10 pt-5">
                <span className="cms-muted text-xs">
                  Continue exploring {MICRO_THEME.siteTitle}
                </span>
                <button
                  type="button"
                  onClick={() => setActiveSlug(nextPage.slug)}
                  className="accent-btn px-4 py-2 text-xs font-semibold shadow-xs"
                >
                  Next: {nextPage.title} →
                </button>
              </div>
            )}
          </section>
        ) : (
          <section className="cms-surface border p-8 text-center">
            <p className="cms-muted text-sm">No pages match &ldquo;{query}&rdquo;.</p>
          </section>
        )}

        <section className="space-y-3">
          <div className="flex items-center justify-between">
            <h3 className="cms-muted text-xs font-semibold uppercase tracking-wider">
              All Published Pages ({filteredPages.length})
            </h3>
            <span className="cms-muted font-mono text-[11px]">
              HEAV3NS-MICRO Overlay
            </span>
          </div>
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
            {filteredPages.map((page: CmsPage) => {
              const isActive = activePage && activePage.slug === page.slug;
              return (
                <button
                  key={page.slug}
                  type="button"
                  onClick={() => setActiveSlug(page.slug)}
                  className={
                    isActive
                      ? "cms-surface border-2 p-5 text-left shadow-sm"
                      : "cms-surface border p-5 text-left transition-transform hover:-translate-y-0.5"
                  }
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="accent-badge rounded-full px-2 py-0.5 text-[10px] font-semibold">
                      {page.badge}
                    </span>
                    <span className="cms-muted font-mono text-[10px]">/{page.slug}</span>
                  </div>
                  <div className="mt-3 text-sm font-semibold">{page.title}</div>
                  <p className="cms-muted mt-1.5 line-clamp-2 text-xs leading-relaxed">
                    {page.summary}
                  </p>
                </button>
              );
            })}
          </div>
        </section>
      </main>

      <footer className="cms-surface mt-auto border-t px-6 py-4">
        <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-3 text-[11px]">
          <span className="cms-muted">
            Core: <strong>HEAV3NS-PRESS</strong> (Immutable CAS + WAL) · Overlay:{" "}
            <strong>HEAV3NS-MICRO</strong>
          </span>
          <div className="cms-muted flex items-center gap-3 font-mono">
            <span>/atom.xml</span>
            <span>/rss.xml</span>
            <span>/sitemap.xml</span>
            <span>/llms.txt</span>
          </div>
        </div>
      </footer>
    </div>
  );
}`,
    },
    {
      path: "src/styles.css",
      language: "css",
      layer: "react-client",
      content: buildMicroStylesCss(theme),
    },
    {
      path: "index.html",
      language: "html",
      layer: "react-client",
      content: `<div id="root"></div>`,
    },
  ];

  return {
    appName: params.siteTitle,
    summary: params.summaryText,
    files,
    fileActions: files.map((f) => ({
      path: f.path,
      action: "created",
      summary:
        f.layer === "press-core"
          ? "Locked HEAV3NS-PRESS core CMS container manifest"
          : f.layer === "micro-overlay"
            ? "Created HEAV3NS-MICRO editable page & theme overlay"
            : `Created React + TypeScript client file (${f.path})`,
    })),
  };
}

export function buildEditorialCmsApp(prompt: string): GeneratedAppBundle {
  return buildCmsAppBundle({
    siteTitle: "HEAV3NS Editorial",
    subtitle: "Long-form essays & syndication · React + TypeScript client",
    accentClass: "bg-indigo-600",
    pages: [
      {
        slug: "sovereign-publishing",
        title: "Sovereign Publishing Without Plugins",
        badge: "Featured Essay · 4 min read",
        summary:
          "How HEAV3NS-PRESS stores every essay in content-addressable storage while HEAV3NS-MICRO delivers instant page customizations.",
        body: [
          "Traditional CMS stacks accumulate fragile plugins and SQL migrations. HEAV3NS-PRESS replaces them with a single immutable Rust binary backed by SHA-256 CAS and an append-only WAL.",
          "With HEAV3NS-MICRO, authors publish new pages, refine layouts, and customize React + TypeScript client components without ever altering the core publishing runtime.",
        ],
      },
      {
        slug: "architecture-notes",
        title: "Separating Core Runtime from Client Pages",
        badge: "Engineering · 3 min read",
        summary:
          "Why keeping the CMS core container locked makes React + TypeScript frontends safer and easier to evolve.",
        body: [
          "Every page update in this app lives inside src/micro/pages.ts and src/App.tsx.",
          "Ask GALXAI to add a new essay, switch to dark mode, or click any element in Visual Edit mode to customize the client.",
        ],
      },
      {
        slug: "syndication",
        title: "Atom, RSS & llms.txt Feeds",
        badge: "Syndication · Live",
        summary:
          "Built-in syndication endpoints exposed automatically by the HEAV3NS-PRESS container.",
        body: [
          "Every published CMS snapshot automatically exposes Atom/RSS feeds, XML sitemaps, and /llms.txt discovery metadata.",
        ],
      },
    ],
    summaryText: `Created **HEAV3NS Editorial**, a modern **React + TypeScript** CMS app targeting **HEAV3NS-PRESS** for "${prompt.trim()}". Use **HEAV3NS-MICRO** in chat or edit \`src/micro/pages.ts\` to publish page updates without touching \`press.runtime.json\`.`,
  });
}

export function buildDocsCmsApp(prompt: string): GeneratedAppBundle {
  return buildCmsAppBundle({
    siteTitle: "HEAV3NS Docs & Changelog",
    subtitle: "Versioned documentation CMS · React + TypeScript client",
    accentClass: "bg-indigo-600",
    pages: [
      {
        slug: "getting-started",
        title: "Getting Started with HEAV3NS-PRESS",
        badge: "Docs · v1.0",
        summary:
          "Deploy your immutable CMS container and publish page updates via HEAV3NS-MICRO.",
        body: [
          "HEAV3NS-PRESS is the sole publishable runtime target. Its core storage engine (CAS + WAL) is locked in press.runtime.json.",
          "Use HEAV3NS-MICRO to publish documentation pages, release notes, and React + TypeScript UI customizations.",
        ],
      },
      {
        slug: "changelog-v1",
        title: "Release v1.0.0 — React + TypeScript Client",
        badge: "Changelog · Latest",
        summary:
          "Modern typed React client rendering with zero-plugin syndication and instant page filtering.",
        body: [
          "Added typed CmsPage contracts in src/micro/pages.ts and interactive search in src/App.tsx.",
        ],
      },
    ],
    summaryText: `Created **HEAV3NS Docs & Changelog**, a **React + TypeScript** documentation CMS for **HEAV3NS-PRESS** based on "${prompt.trim()}".`,
  });
}

export function buildBrandCmsApp(prompt: string): GeneratedAppBundle {
  return buildCmsAppBundle({
    siteTitle: "HEAV3NS Launch CMS",
    subtitle: "Product story & landing pages · React + TypeScript client",
    accentClass: "bg-indigo-600",
    pages: [
      {
        slug: "overview",
        title: "One Container. Infinite Page Updates.",
        badge: "Home · Live",
        summary:
          "Publish your brand site on HEAV3NS-PRESS and iterate on copy, sections, and themes with HEAV3NS-MICRO.",
        body: [
          "Your core CMS runtime stays untouched while HEAV3NS-MICRO pushes new campaign pages and React + TypeScript layout updates.",
        ],
      },
      {
        slug: "pricing",
        title: "Transparent Publishing Tiers",
        badge: "Pricing · Updated",
        summary:
          "Zero-maintenance hosting with built-in CAS snapshots and instant rollback.",
        body: [
          "Every published revision is content-addressed and verifiable.",
        ],
      },
    ],
    summaryText: `Created **HEAV3NS Launch CMS**, a **React + TypeScript** marketing CMS on **HEAV3NS-PRESS** for "${prompt.trim()}".`,
  });
}

export function buildKnowledgeCmsApp(prompt: string): GeneratedAppBundle {
  const title = deriveAppName(prompt);
  return buildCmsAppBundle({
    siteTitle: title,
    subtitle: "HEAV3NS-PRESS CMS · React + TypeScript client",
    accentClass: "bg-indigo-600",
    pages: [
      {
        slug: "home",
        title,
        badge: "Published Page · Live",
        summary: prompt.trim(),
        body: [
          "This CMS application runs on an immutable HEAV3NS-PRESS container.",
          "All page edits, new routes, and visual customizations are published by HEAV3NS-MICRO in modern React + TypeScript.",
        ],
      },
      {
        slug: "about",
        title: "About This CMS",
        badge: "HEAV3NS-MICRO",
        summary: "How page updates and customizations work without modifying the core runtime.",
        body: [
          "Edit src/micro/pages.ts or describe a change in chat to publish a new page revision instantly.",
        ],
      },
    ],
    summaryText: `Created **${title}**, a modern **React + TypeScript** CMS app on **HEAV3NS-PRESS** for "${prompt.trim()}".`,
  });
}
