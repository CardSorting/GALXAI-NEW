// [LAYER: UI]
import type {
  AppFile,
  ChatMode,
  FileAction,
  PromptAttachment,
  SelectedElementTarget,
} from "@/types/galxai";
import {
  buildBrandCmsApp,
  buildDocsCmsApp,
  buildEditorialCmsApp,
  buildKnowledgeCmsApp,
  buildLinkInBioCmsApp,
  deriveAppName,
  type GeneratedAppBundle,
} from "./cms-templates.ts";
import { parseBioChatIntent } from "./cms-bio.ts";
import { getCmsLocaleSpec, parseLocaleIntentFromPrompt } from "./cms-i18n.ts";
import { BUILTIN_CMS_THEMES, manifestToMicroThemeConfig } from "./cms-theme-catalog.ts";
import {
  applyMicroThemePatch,
  buildMicroStylesCss,
  createBlueprintPage,
  createDefaultSection,
  extractMicroPagesFromFiles,
  extractMicroThemeFromFiles,
  serializeMicroPagesFile,
  slugifyPageTitle,
  type MicroAccent,
  type MicroDensity,
  type MicroFont,
  type MicroLayout,
  type MicroRadius,
  type MicroSurface,
  type MicroThemeConfig,
} from "./micro-cms-sync.ts";
import { buildPreviewHtml, transpileTsxToJs } from "./tsx-preview.ts";

export {
  buildPreviewHtml,
  deriveAppName,
  extractMicroPagesFromFiles,
  transpileTsxToJs,
  type GeneratedAppBundle,
};

export function generateAppFromPrompt(
  prompt: string,
  mode: ChatMode,
  existingFiles?: AppFile[],
  targetElement?: SelectedElementTarget | null,
  options?: {
    knowledge?: string;
    attachments?: PromptAttachment[];
  },
): GeneratedAppBundle {
  const knowledge = options?.knowledge?.trim() ?? "";
  const attachments = options?.attachments ?? [];
  const combinedPrompt = [prompt, knowledge].filter(Boolean).join("\n");
  const lower = combinedPrompt.toLowerCase();

  let bundle: GeneratedAppBundle;

  if (existingFiles && existingFiles.length > 0 && mode === "build") {
    bundle = mutateExistingApp(prompt, existingFiles, targetElement, knowledge);
  } else if (lower.includes("link in bio") || lower.includes("linktree") || lower.includes("bio page")) {
    bundle = buildLinkInBioCmsApp(prompt);
  } else if (lower.includes("editorial") || lower.includes("journal") || lower.includes("essay") || lower.includes("blog")) {
    bundle = buildEditorialCmsApp(prompt);
  } else if (lower.includes("docs") || lower.includes("changelog") || lower.includes("documentation") || lower.includes("api")) {
    bundle = buildDocsCmsApp(prompt);
  } else if (lower.includes("launch") || lower.includes("brand") || lower.includes("marketing") || lower.includes("pricing")) {
    bundle = buildBrandCmsApp(prompt);
  } else {
    bundle = buildKnowledgeCmsApp(prompt);
  }

  const contextNotes: string[] = [];
  if (knowledge) contextNotes.push("Applied Project Knowledge instructions.");
  if (attachments.length > 0) {
    contextNotes.push(
      `Included ${attachments.length} attachment${attachments.length === 1 ? "" : "s"} (${attachments.map((a) => a.name).join(", ")}).`,
    );
  }
  if (contextNotes.length > 0) {
    bundle = {
      ...bundle,
      summary: `${bundle.summary}\n\n${contextNotes.join(" ")}`,
    };
  }
  return bundle;
}

function mutateExistingApp(
  prompt: string,
  existingFiles: AppFile[],
  targetElement?: SelectedElementTarget | null,
  knowledge?: string,
): GeneratedAppBundle {
  const lower = `${prompt} ${knowledge ?? ""}`.toLowerCase();
  // Never mutate press.runtime.json — HEAV3NS-PRESS core runtime is immutable.
  const nextFiles = existingFiles.map((f) => ({ ...f }));
  const actions: FileAction[] = [];

  const cssFile = nextFiles.find((f) => f.path === "src/styles.css");
  const pagesFile = nextFiles.find((f) => f.path === "src/micro/pages.ts");
  const appFile = nextFiles.find((f) => f.path === "src/App.tsx");

  if (targetElement && cssFile) {
    const sel = targetElement.selector || targetElement.tag;
    const extraCss =
      lower.includes("larger") || lower.includes("bigger")
        ? `${sel} { font-size: 1.125rem !important; padding: 0.625rem 1.25rem !important; }`
        : lower.includes("pill") || lower.includes("round")
          ? `${sel} { border-radius: 9999px !important; }`
          : `${sel} { outline: 2px solid #7c3aed; outline-offset: 2px; transition: all 0.15s ease; }`;
    cssFile.content += `\n/* HEAV3NS-MICRO Visual Edit: ${sel} */\n${extraCss}`;
    actions.push({
      path: "src/styles.css",
      action: "updated",
      summary: `HEAV3NS-MICRO targeted visual edit on <${targetElement.tag}> (${sel})`,
    });
  }

  let theme = extractMicroThemeFromFiles(nextFiles);
  const pages = extractMicroPagesFromFiles(nextFiles);
  let themeChanged = false;
  const themePatch: Partial<MicroThemeConfig> = {};

  if (!targetElement) {
    const matchedManifest = BUILTIN_CMS_THEMES.find(
      (m) =>
        lower.includes(m.theme_id.toLowerCase()) ||
        (lower.includes(m.name.toLowerCase()) &&
          /\b(theme|apply|switch|style|use|make)\b/.test(lower)),
    );
    if (matchedManifest) {
      theme = manifestToMicroThemeConfig(matchedManifest, theme);
      themeChanged = true;
    }

    const surfaceMatch: [string, MicroSurface][] = [
      ["dark", "dark"],
      ["midnight", "dark"],
      ["paper", "paper"],
      ["warm", "paper"],
      ["light", "light"],
    ];
    for (const [kw, val] of surfaceMatch) {
      if (lower.includes(kw)) {
        themePatch.surface = val;
        themeChanged = true;
        break;
      }
    }

    const accentMatch: [string[], MicroAccent][] = [
      [["emerald", "green", "teal"], "emerald"],
      [["rose", "pink", "coral"], "rose"],
      [["amber", "gold", "orange"], "amber"],
      [["violet", "purple"], "violet"],
      [["indigo", "blue"], "indigo"],
    ];
    for (const [kws, val] of accentMatch) {
      if (kws.some((kw) => lower.includes(kw))) {
        themePatch.accentClass = val;
        themeChanged = true;
        break;
      }
    }

    const fontMatch: [string, MicroFont][] = [
      ["serif", "serif"],
      ["editorial", "serif"],
      ["mono", "mono"],
      ["sans", "sans"],
    ];
    for (const [kw, val] of fontMatch) {
      if (lower.includes(kw)) {
        themePatch.font = val;
        themeChanged = true;
        break;
      }
    }

    const radiusMatch: [string, MicroRadius][] = [
      ["pill", "pill"],
      ["sharp", "sharp"],
      ["rounded", "rounded"],
    ];
    for (const [kw, val] of radiusMatch) {
      if (lower.includes(kw)) {
        themePatch.radius = val;
        themeChanged = true;
        break;
      }
    }

    const layoutMatch: [string[], MicroLayout][] = [
      [["split hero", "split_hero"], "split_hero"],
      [["magazine", "broadsheet"], "magazine"],
      [["storefront", "storefront_grid", "lookbook"], "storefront_grid"],
      [["studio bento", "studio_bento", "bento"], "studio_bento"],
      [["editorial layout", "single column", "editorial ink"], "editorial"],
      [["docs layout", "documentation layout", "technical docs"], "docs"],
      [["garden layout", "knowledge garden", "card matrix"], "garden"],
      [["showcase layout", "modern studio", "noir launch"], "showcase"],
    ];
    for (const [kws, val] of layoutMatch) {
      if (kws.some((kw) => lower.includes(kw))) {
        themePatch.layout = val;
        themeChanged = true;
        break;
      }
    }

    const densityMatch: [string[], MicroDensity][] = [
      [["compact density", "compact spacing", "dense"], "compact"],
      [["airy density", "airy spacing", "spacious"], "airy"],
      [["comfortable density", "comfortable spacing"], "comfortable"],
    ];
    for (const [kws, val] of densityMatch) {
      if (kws.some((kw) => lower.includes(kw))) {
        themePatch.density = val;
        themeChanged = true;
        break;
      }
    }

    if (Object.keys(themePatch).length > 0) {
      theme = applyMicroThemePatch(theme, themePatch);
    }
  }

  if (themeChanged && pagesFile && cssFile) {
    const visualEditsIdx = cssFile.content.indexOf("/* HEAV3NS-MICRO Visual Edit:");
    const preservedVisualEdits =
      visualEditsIdx >= 0 ? `\n${cssFile.content.slice(visualEditsIdx)}` : "";
    pagesFile.content = serializeMicroPagesFile(theme, pages);
    cssFile.content = `${buildMicroStylesCss(theme)}${preservedVisualEdits}`;
    actions.push({
      path: "src/micro/pages.ts",
      action: "updated",
      summary: `HEAV3NS-MICRO updated theme (${theme.surface}, ${theme.accentClass}, ${theme.font})`,
    });
    actions.push({
      path: "src/styles.css",
      action: "updated",
      summary: "HEAV3NS-MICRO synced CSS variables without touching HEAV3NS-PRESS core",
    });
  } else if (!targetElement && pagesFile) {
    const localeIntent = parseLocaleIntentFromPrompt(prompt);
    const bioIntent = parseBioChatIntent(prompt, pages, theme.siteTitle);
    const wantsSection =
      (lower.includes("section") || lower.includes("strip") || lower.includes("banner")) &&
      !lower.includes("page");
    if (localeIntent) {
      const mergedEnabled = Array.from(
        new Set([...(theme.enabledLocales ?? ["en"]), ...localeIntent.locales]),
      );
      const nextTheme = {
        ...theme,
        enabledLocales: localeIntent.enableAll ? localeIntent.locales : mergedEnabled,
        ...(localeIntent.setDefaultLocale
          ? { defaultLocale: localeIntent.setDefaultLocale }
          : {}),
      };
      pagesFile.content = serializeMicroPagesFile(nextTheme, pages);
      const labels = (nextTheme.enabledLocales ?? [])
        .slice(0, 5)
        .map((c) => getCmsLocaleSpec(c).nativeName)
        .join(", ");
      const suffix =
        (nextTheme.enabledLocales?.length ?? 0) > 5
          ? ` (+${(nextTheme.enabledLocales?.length ?? 0) - 5} more)`
          : "";
      actions.push({
        path: "src/micro/pages.ts",
        action: "updated",
        summary: `HEAV3NS-MICRO enabled ${nextTheme.enabledLocales?.length ?? 1} site languages: ${labels}${suffix}`,
      });
    } else if (bioIntent.matched) {
      pagesFile.content = serializeMicroPagesFile(theme, bioIntent.pages);
      actions.push({
        path: "src/micro/pages.ts",
        action: "updated",
        summary: bioIntent.summary,
      });
    } else if (wantsSection && pages.length > 0) {
      const sectionType = lower.includes("faq")
        ? "faq"
        : lower.includes("stat") || lower.includes("metric")
          ? "stats"
          : lower.includes("cta") || lower.includes("callout")
            ? "cta"
            : "cards";
      const newSection = createDefaultSection(sectionType);
      const nextPages = pages.map((p, idx) =>
        idx === 0
          ? { ...p, sections: [...(p.sections ?? []), newSection] }
          : p,
      );
      pagesFile.content = serializeMicroPagesFile(theme, nextPages);
      actions.push({
        path: "src/micro/pages.ts",
        action: "updated",
        summary: `HEAV3NS-MICRO added "${sectionType}" section to "${pages[0].title}"`,
      });
    } else if (lower.includes("pricing") && lower.includes("page")) {
      const bp = createBlueprintPage(
        "pricing",
        pages.map((p) => p.slug),
      );
      const nextPages = [{ ...bp, title: deriveAppName(prompt) }, ...pages];
      pagesFile.content = serializeMicroPagesFile(theme, nextPages);
      actions.push({
        path: "src/micro/pages.ts",
        action: "updated",
        summary: `HEAV3NS-MICRO published Pricing page (/${bp.slug})`,
      });
    } else {
      const cleanTitle = deriveAppName(prompt);
      const baseSlug = slugifyPageTitle(cleanTitle);
      const slug = pages.some((p) => p.slug === baseSlug)
        ? `${baseSlug}-${pages.length + 1}`
        : baseSlug;
      const summaryText = prompt.trim().slice(0, 140);
      const nextPages = [
        {
          slug,
          title: cleanTitle,
          badge: "HEAV3NS-MICRO Page",
          summary: summaryText,
          body: [
            `Published via HEAV3NS-MICRO overlay: ${summaryText}`,
            "HEAV3NS-PRESS core runtime (CAS + WAL) remained untouched during this page update.",
          ],
          sections: [],
        },
        ...pages,
      ];
      pagesFile.content = serializeMicroPagesFile(theme, nextPages);
      actions.push({
        path: "src/micro/pages.ts",
        action: "updated",
        summary: `HEAV3NS-MICRO published page "${cleanTitle}" (/${slug})`,
      });
    }
  } else if (appFile) {
    const note = prompt.trim().slice(0, 90);
    appFile.content += `\n// HEAV3NS-MICRO update: ${note}\n`;
    actions.push({
      path: "src/App.tsx",
      action: "updated",
      summary: `HEAV3NS-MICRO refined React + TypeScript client for: ${note}`,
    });
  }

  if (actions.length === 0) {
    actions.push({
      path: "src/micro/pages.ts",
      action: "updated",
      summary: "HEAV3NS-MICRO applied page customization without editing HEAV3NS-PRESS core",
    });
  }

  return {
    appName: deriveAppName(prompt),
    summary: `**HEAV3NS-MICRO** published your update for **"${prompt.trim()}"** to the React + TypeScript client while keeping the **HEAV3NS-PRESS** core runtime immutable.`,
    files: nextFiles,
    fileActions: actions,
  };
}
