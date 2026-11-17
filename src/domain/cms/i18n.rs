// [LAYER: DOMAIN]
//! Multi-language locale catalog, normalization, negotiation, and native UI chrome strings (0% I/O).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Translated copy for a single CMS page overlay in a target locale.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalizedPageCopy {
    pub title: String,
    #[serde(default)]
    pub badge: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub body: Vec<String>,
}

/// Metadata describing a supported CMS display locale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CmsLocaleSpec {
    pub code: &'static str,
    pub native_name: &'static str,
    pub english_name: &'static str,
    pub rtl: bool,
}

#[path = "i18n_ui_strings.rs"]
mod i18n_ui_strings;
pub use i18n_ui_strings::CmsUiStrings;

pub const SUPPORTED_CMS_LOCALES: [CmsLocaleSpec; 19] = [
    CmsLocaleSpec {
        code: "en",
        native_name: "English",
        english_name: "English",
        rtl: false,
    },
    CmsLocaleSpec {
        code: "zh-CN",
        native_name: "简体中文",
        english_name: "Chinese (Simplified)",
        rtl: false,
    },
    CmsLocaleSpec {
        code: "ja-JP",
        native_name: "日本語",
        english_name: "Japanese",
        rtl: false,
    },
    CmsLocaleSpec {
        code: "vi",
        native_name: "Tiếng Việt",
        english_name: "Vietnamese",
        rtl: false,
    },
    CmsLocaleSpec {
        code: "id",
        native_name: "Bahasa Indonesia",
        english_name: "Indonesian",
        rtl: false,
    },
    CmsLocaleSpec {
        code: "ko-KR",
        native_name: "한국어",
        english_name: "Korean",
        rtl: false,
    },
    CmsLocaleSpec {
        code: "es-419",
        native_name: "Español",
        english_name: "Spanish",
        rtl: false,
    },
    CmsLocaleSpec {
        code: "pt-BR",
        native_name: "Português",
        english_name: "Portuguese (Brazil)",
        rtl: false,
    },
    CmsLocaleSpec {
        code: "ru",
        native_name: "Русский",
        english_name: "Russian",
        rtl: false,
    },
    CmsLocaleSpec {
        code: "uk",
        native_name: "Українська",
        english_name: "Ukrainian",
        rtl: false,
    },
    CmsLocaleSpec {
        code: "fr",
        native_name: "Français",
        english_name: "French",
        rtl: false,
    },
    CmsLocaleSpec {
        code: "de",
        native_name: "Deutsch",
        english_name: "German",
        rtl: false,
    },
    CmsLocaleSpec {
        code: "zh-TW",
        native_name: "繁體中文",
        english_name: "Chinese (Traditional)",
        rtl: false,
    },
    CmsLocaleSpec {
        code: "hi",
        native_name: "हिन्दी",
        english_name: "Hindi",
        rtl: false,
    },
    CmsLocaleSpec {
        code: "tr",
        native_name: "Türkçe",
        english_name: "Turkish",
        rtl: false,
    },
    CmsLocaleSpec {
        code: "it",
        native_name: "Italiano",
        english_name: "Italian",
        rtl: false,
    },
    CmsLocaleSpec {
        code: "pl",
        native_name: "Polski",
        english_name: "Polish",
        rtl: false,
    },
    CmsLocaleSpec {
        code: "ar",
        native_name: "العربية",
        english_name: "Arabic",
        rtl: true,
    },
    CmsLocaleSpec {
        code: "ca",
        native_name: "Català",
        english_name: "Catalan",
        rtl: false,
    },
];

pub fn supported_cms_locales() -> &'static [CmsLocaleSpec] {
    &SUPPORTED_CMS_LOCALES
}

/// Normalizes BCP-47 locale tags and common short aliases into a canonical supported locale code.
pub fn normalize_cms_locale(raw: Option<&str>) -> &'static str {
    let cleaned = raw
        .unwrap_or("")
        .trim()
        .replace('_', "-")
        .to_ascii_lowercase();
    let tag = cleaned.split(';').next().unwrap_or("").trim();
    if tag.is_empty() {
        return "en";
    }
    if tag.starts_with("zh-tw") || tag.starts_with("zh-hk") || tag.starts_with("zh-hant") {
        return "zh-TW";
    }
    if tag == "zh"
        || tag.starts_with("zh-cn")
        || tag.starts_with("zh-sg")
        || tag.starts_with("zh-hans")
    {
        return "zh-CN";
    }
    if tag == "ja" || tag.starts_with("ja-") {
        return "ja-JP";
    }
    if tag == "ko" || tag.starts_with("ko-") {
        return "ko-KR";
    }
    if tag == "es" || tag.starts_with("es-") {
        return "es-419";
    }
    if tag == "pt" || tag.starts_with("pt-") {
        return "pt-BR";
    }
    let primary = tag.split('-').next().unwrap_or("");
    for spec in SUPPORTED_CMS_LOCALES {
        if spec.code.eq_ignore_ascii_case(tag) || spec.code.eq_ignore_ascii_case(primary) {
            return spec.code;
        }
    }
    "en"
}

pub fn find_cms_locale(code: &str) -> &'static CmsLocaleSpec {
    let norm = normalize_cms_locale(Some(code));
    SUPPORTED_CMS_LOCALES
        .iter()
        .find(|s| s.code == norm)
        .unwrap_or(&SUPPORTED_CMS_LOCALES[0])
}

/// Resolves the effective display locale for a request using explicit `?lang=`,
/// optional `Accept-Language`, and site default/enabled locales.
pub fn negotiate_cms_locale(
    query_lang: Option<&str>,
    accept_lang: Option<&str>,
    default_locale: Option<&str>,
    enabled_locales: &[String],
) -> &'static str {
    if let Some(q) = query_lang.map(str::trim).filter(|s| !s.is_empty()) {
        return normalize_cms_locale(Some(q));
    }
    let def = normalize_cms_locale(default_locale);
    if !enabled_locales.is_empty() {
        if let Some(hdr) = accept_lang {
            for part in hdr.split(',') {
                let candidate = normalize_cms_locale(Some(part));
                if enabled_locales
                    .iter()
                    .any(|l| normalize_cms_locale(Some(l)) == candidate)
                {
                    return candidate;
                }
            }
        }
    }
    def
}

/// Resolves localized page title, badge, summary, and body paragraphs for `locale`,
/// falling back cleanly to base page copy if a specific page lacks a translation entry.
pub fn resolve_page_fields<'a>(
    title: &'a str,
    badge: &'a str,
    summary: &'a str,
    body: &'a [String],
    translations: &'a BTreeMap<String, LocalizedPageCopy>,
    locale: &str,
) -> (&'a str, &'a str, &'a str, &'a [String]) {
    let norm = normalize_cms_locale(Some(locale));
    if let Some(t) = translations.get(norm).or_else(|| {
        translations
            .iter()
            .find(|(k, _)| normalize_cms_locale(Some(k)) == norm)
            .map(|(_, v)| v)
    }) {
        (
            if t.title.trim().is_empty() {
                title
            } else {
                t.title.as_str()
            },
            if t.badge.trim().is_empty() {
                badge
            } else {
                t.badge.as_str()
            },
            if t.summary.trim().is_empty() {
                summary
            } else {
                t.summary.as_str()
            },
            if t.body.is_empty() {
                body
            } else {
                t.body.as_slice()
            },
        )
    } else {
        (title, badge, summary, body)
    }
}

pub fn ui_strings_for_locale(locale: &str) -> CmsUiStrings {
    i18n_ui_strings::ui_strings_for_normalized_locale(normalize_cms_locale(Some(locale)))
}
