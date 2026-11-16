// [LAYER: UI]
import type { AppFile, CmsNavPlacement, FileAction } from "@/types/galxai";
import { buildCmsAppTsxSource } from "./cms-app-source.ts";
import { createBioPageOverlay, parseBioChatIntent } from "./cms-bio.ts";
import {
  buildMicroStylesCss,
  createDefaultSection,
  ensureStandardSitePages,
  serializeMicroPagesFile,
  type MicroDensity,
  type MicroFont,
  type MicroLayout,
  type MicroRadius,
  type MicroSurface,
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
  surface?: MicroSurface;
  font?: MicroFont;
  radius?: MicroRadius;
  layout?: MicroLayout;
  density?: MicroDensity;
  pages: {
    slug: string;
    title: string;
    badge: string;
    summary: string;
    body: string[];
    nav_placement?: CmsNavPlacement;
    nav_group?: string;
  }[];
  summaryText: string;
}): GeneratedAppBundle {
  const theme: MicroThemeConfig = {
    siteTitle: params.siteTitle,
    subtitle: params.subtitle,
    accentClass: params.accentClass,
    surface: params.surface ?? "light",
    font: params.font ?? "sans",
    radius: params.radius ?? "rounded",
    layout: params.layout ?? "showcase",
    density: params.density ?? "comfortable",
  };

  const enrichedPages = ensureStandardSitePages(
    params.pages.map((p, idx) =>
      idx === 0
        ? {
            ...p,
            sections: [createDefaultSection("stats"), createDefaultSection("cards")],
          }
        : p,
    ),
    params.siteTitle,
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
      content: buildCmsAppTsxSource(),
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
    accentClass: "indigo",
    surface: "paper",
    font: "serif",
    radius: "sharp",
    layout: "editorial",
    density: "airy",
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
        nav_group: "Essays",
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
        nav_group: "Architecture",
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
        nav_group: "Platform",
      },
    ],
    summaryText: `Created **HEAV3NS Editorial**, a modern **React + TypeScript** CMS app targeting **HEAV3NS-PRESS** for "${prompt.trim()}". Use **HEAV3NS-MICRO** in chat or edit \`src/micro/pages.ts\` to publish page updates without touching \`press.runtime.json\`.`,
  });
}

export function buildDocsCmsApp(prompt: string): GeneratedAppBundle {
  return buildCmsAppBundle({
    siteTitle: "HEAV3NS Docs & Changelog",
    subtitle: "Versioned documentation CMS · React + TypeScript client",
    accentClass: "emerald",
    surface: "light",
    font: "sans",
    radius: "sharp",
    layout: "docs",
    density: "compact",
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
        nav_group: "Guides",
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
        nav_group: "Releases",
      },
    ],
    summaryText: `Created **HEAV3NS Docs & Changelog**, a **React + TypeScript** documentation CMS for **HEAV3NS-PRESS** based on "${prompt.trim()}".`,
  });
}

export function buildBrandCmsApp(prompt: string): GeneratedAppBundle {
  return buildCmsAppBundle({
    siteTitle: "HEAV3NS Launch CMS",
    subtitle: "Product story & landing pages · React + TypeScript client",
    accentClass: "violet",
    surface: "dark",
    font: "sans",
    radius: "pill",
    layout: "showcase",
    density: "comfortable",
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
        nav_group: "Product",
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
        nav_group: "Product",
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
    accentClass: "amber",
    surface: "paper",
    font: "sans",
    radius: "rounded",
    layout: "garden",
    density: "comfortable",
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
        nav_group: "Overview",
      },
      {
        slug: "about",
        title: "About This CMS",
        badge: "HEAV3NS-MICRO",
        summary: "How page updates and customizations work without modifying the core runtime.",
        body: [
          "Edit src/micro/pages.ts or describe a change in chat to publish a new page revision instantly.",
        ],
        nav_group: "Company",
      },
    ],
    summaryText: `Created **${title}**, a modern **React + TypeScript** CMS app on **HEAV3NS-PRESS** for "${prompt.trim()}".`,
  });
}

export function buildLinkInBioCmsApp(prompt: string): GeneratedAppBundle {
  const title = deriveAppName(prompt) || "Creator Link in Bio";
  const base = buildCmsAppBundle({
    siteTitle: title,
    subtitle: "Zero-maintenance Link in Bio · Analytics enabled",
    accentClass: "violet",
    surface: "dark",
    font: "sans",
    radius: "pill",
    layout: "showcase",
    density: "comfortable",
    pages: [
      {
        slug: "about",
        title: "About",
        badge: "Profile",
        summary: `About ${title} and connected social channels.`,
        body: [
          "Hosted on HEAV3NS-PRESS with automatic visitor and outbound link analytics.",
          "Chat with the builder anytime to add, update, or remove your social links.",
        ],
        nav_group: "Company",
      },
    ],
    summaryText: `Created **${title}**, a zero-maintenance **Link in Bio** CMS site with built-in visitor & click analytics.`,
  });

  const bioPage = createBioPageOverlay(title, []);
  const pagesFile = base.files.find((f) => f.path === "src/micro/pages.ts");
  if (pagesFile) {
    const parsed = parseBioChatIntent(prompt, [bioPage], title);
    const initialBio = parsed.matched ? parsed.pages[0] : bioPage;
    const theme: MicroThemeConfig = {
      siteTitle: title,
      subtitle: "Zero-maintenance Link in Bio · Analytics enabled",
      accentClass: "violet",
      surface: "dark",
      font: "sans",
      radius: "pill",
      layout: "showcase",
      density: "comfortable",
    };
    const existingPages = ensureStandardSitePages(
      [
        initialBio,
        {
          slug: "about",
          title: "About",
          badge: "Profile",
          summary: `About ${title} and connected social channels.`,
          body: [
            "Hosted on HEAV3NS-PRESS with automatic visitor and outbound link analytics.",
            "Chat with the builder anytime to add, update, or remove your social links.",
          ],
          nav_group: "Company",
        },
      ],
      title,
    );
    pagesFile.content = serializeMicroPagesFile(theme, existingPages);
  }
  return base;
}
