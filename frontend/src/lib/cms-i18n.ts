// [LAYER: UI]
import type { CmsPageOverlay, CmsPageTranslation } from "@/types/galxai";

export type CmsLocaleCode =
  | "en"
  | "zh-CN"
  | "ja-JP"
  | "vi"
  | "id"
  | "ko-KR"
  | "es-419"
  | "pt-BR"
  | "ru"
  | "uk"
  | "fr"
  | "de"
  | "zh-TW"
  | "hi"
  | "tr"
  | "it"
  | "pl"
  | "ar"
  | "ca";

export interface CmsLocaleSpec {
  code: CmsLocaleCode;
  nativeName: string;
  englishName: string;
  rtl: boolean;
}

export const CMS_LOCALES: readonly CmsLocaleSpec[] = [
  { code: "en", nativeName: "English", englishName: "English", rtl: false },
  { code: "zh-CN", nativeName: "简体中文", englishName: "Chinese (Simplified)", rtl: false },
  { code: "ja-JP", nativeName: "日本語", englishName: "Japanese", rtl: false },
  { code: "vi", nativeName: "Tiếng Việt", englishName: "Vietnamese", rtl: false },
  { code: "id", nativeName: "Bahasa Indonesia", englishName: "Indonesian", rtl: false },
  { code: "ko-KR", nativeName: "한국어", englishName: "Korean", rtl: false },
  { code: "es-419", nativeName: "Español", englishName: "Spanish", rtl: false },
  { code: "pt-BR", nativeName: "Português", englishName: "Portuguese", rtl: false },
  { code: "ru", nativeName: "Русский", englishName: "Russian", rtl: false },
  { code: "uk", nativeName: "Українська", englishName: "Ukrainian", rtl: false },
  { code: "fr", nativeName: "Français", englishName: "French", rtl: false },
  { code: "de", nativeName: "Deutsch", englishName: "German", rtl: false },
  { code: "zh-TW", nativeName: "繁體中文", englishName: "Chinese (Traditional)", rtl: false },
  { code: "hi", nativeName: "हिन्दी", englishName: "Hindi", rtl: false },
  { code: "tr", nativeName: "Türkçe", englishName: "Turkish", rtl: false },
  { code: "it", nativeName: "Italiano", englishName: "Italian", rtl: false },
  { code: "pl", nativeName: "Polski", englishName: "Polish", rtl: false },
  { code: "ar", nativeName: "العربية", englishName: "Arabic", rtl: true },
  { code: "ca", nativeName: "Català", englishName: "Catalan", rtl: false },
] as const;

export const ALL_CMS_LOCALE_CODES: CmsLocaleCode[] = CMS_LOCALES.map((l) => l.code);

export function normalizeCmsLocale(raw?: string | null): CmsLocaleCode {
  const tag = (raw ?? "").trim().replace(/_/g, "-").toLowerCase();
  if (!tag) return "en";
  if (tag.startsWith("zh-tw") || tag.startsWith("zh-hk") || tag.startsWith("zh-hant")) {
    return "zh-TW";
  }
  if (tag === "zh" || tag.startsWith("zh-cn") || tag.startsWith("zh-sg") || tag.startsWith("zh-hans")) {
    return "zh-CN";
  }
  if (tag === "ja" || tag.startsWith("ja-")) return "ja-JP";
  if (tag === "ko" || tag.startsWith("ko-")) return "ko-KR";
  if (tag === "es" || tag.startsWith("es-")) return "es-419";
  if (tag === "pt" || tag.startsWith("pt-")) return "pt-BR";
  const primary = tag.split("-")[0];
  const matched = CMS_LOCALES.find(
    (l) => l.code.toLowerCase() === tag || l.code.toLowerCase() === primary,
  );
  return matched ? matched.code : "en";
}

export function getCmsLocaleSpec(raw?: string | null): CmsLocaleSpec {
  const code = normalizeCmsLocale(raw);
  return CMS_LOCALES.find((l) => l.code === code) ?? CMS_LOCALES[0];
}

export function resolveLocalizedPageCopy(
  page: CmsPageOverlay,
  locale: string,
): CmsPageTranslation {
  const norm = normalizeCmsLocale(locale);
  const tr = page.translations?.[norm];
  if (!tr) {
    return {
      title: page.title,
      badge: page.badge,
      summary: page.summary,
      body: page.body,
    };
  }
  return {
    title: tr.title.trim() ? tr.title : page.title,
    badge: tr.badge.trim() ? tr.badge : page.badge,
    summary: tr.summary.trim() ? tr.summary : page.summary,
    body: tr.body && tr.body.length > 0 ? tr.body : page.body,
  };
}

const PROMPT_LOCALE_HINTS: { patterns: string[]; code: CmsLocaleCode }[] = [
  { patterns: ["zh-tw", "繁體", "traditional chinese"], code: "zh-TW" },
  { patterns: ["zh-cn", "简体", "simplified chinese", "chinese", "中文"], code: "zh-CN" },
  { patterns: ["ja-jp", "japanese", "日本語"], code: "ja-JP" },
  { patterns: ["vi", "vietnamese", "tiếng việt"], code: "vi" },
  { patterns: ["bahasa indonesia", "indonesian"], code: "id" },
  { patterns: ["ko-kr", "korean", "한국어"], code: "ko-KR" },
  { patterns: ["es-419", "spanish", "español", "espanol"], code: "es-419" },
  { patterns: ["pt-br", "portuguese", "português", "portugues"], code: "pt-BR" },
  { patterns: ["russian", "русский"], code: "ru" },
  { patterns: ["ukrainian", "українська"], code: "uk" },
  { patterns: ["french", "français", "francais"], code: "fr" },
  { patterns: ["german", "deutsch"], code: "de" },
  { patterns: ["hindi", "हिन्दी"], code: "hi" },
  { patterns: ["turkish", "türkçe", "turkce"], code: "tr" },
  { patterns: ["italian", "italiano"], code: "it" },
  { patterns: ["polish", "polski"], code: "pl" },
  { patterns: ["arabic", "العربية"], code: "ar" },
  { patterns: ["catalan", "català", "catala"], code: "ca" },
  { patterns: ["english"], code: "en" },
];

export interface LocalePromptIntent {
  enableAll?: boolean;
  locales: CmsLocaleCode[];
  setDefaultLocale?: CmsLocaleCode;
}

export function parseLocaleIntentFromPrompt(prompt: string): LocalePromptIntent | null {
  const lower = prompt.toLowerCase();
  const mentionsI18n =
    lower.includes("multilingual") ||
    lower.includes("multi-language") ||
    lower.includes("languages") ||
    lower.includes("language") ||
    lower.includes("locale") ||
    lower.includes("translate") ||
    lower.includes("i18n");

  const found: CmsLocaleCode[] = [];
  for (const hint of PROMPT_LOCALE_HINTS) {
    if (hint.patterns.some((p) => lower.includes(p))) {
      if (!found.includes(hint.code)) found.push(hint.code);
    }
  }

  if (
    lower.includes("all 19") ||
    lower.includes("all 18") ||
    lower.includes("all languages") ||
    (mentionsI18n && found.length === 0)
  ) {
    return { enableAll: true, locales: [...ALL_CMS_LOCALE_CODES] };
  }

  if (found.length === 0) return null;
  const setsDefault =
    lower.includes("default language") ||
    lower.includes("default locale") ||
    lower.includes("switch language to") ||
    lower.includes("make the site");
  return {
    locales: found.includes("en") ? found : ["en", ...found],
    ...(setsDefault ? { setDefaultLocale: found[0] } : {}),
  };
}
