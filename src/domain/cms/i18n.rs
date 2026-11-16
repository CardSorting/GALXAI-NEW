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

/// Native-script UI & Messenger widget labels rendered by SSR and client bundles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CmsUiStrings {
    pub skip_to_content: &'static str,
    pub theme: &'static str,
    pub language_label: &'static str,
    pub overview: &'static str,
    pub all_pages: &'static str,
    pub previous: &'static str,
    pub next: &'static str,
    pub more_prefix: &'static str,
    pub explore: &'static str,
    pub discovery_and_feeds: &'static str,
    pub not_found_badge: &'static str,
    pub not_found_action: &'static str,
    pub messenger_sub: &'static str,
    pub messenger_welcome: &'static str,
    pub messenger_placeholder: &'static str,
    pub messenger_send: &'static str,
    pub messenger_chat_btn: &'static str,
}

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
    match normalize_cms_locale(Some(locale)) {
        "zh-CN" => CmsUiStrings {
            skip_to_content: "跳到正文",
            theme: "主题",
            language_label: "语言",
            overview: "概览",
            all_pages: "全部页面",
            previous: "上一页",
            next: "下一页",
            more_prefix: "更多",
            explore: "探索",
            discovery_and_feeds: "索引与订阅",
            not_found_badge: "404 · 页面未找到",
            not_found_action: "返回首页概览",
            messenger_sub: "在线实时聊天",
            messenger_welcome: "你好！欢迎咨询，请随时在此发送消息。",
            messenger_placeholder: "输入消息…",
            messenger_send: "发送",
            messenger_chat_btn: "💬 在线客服",
        },
        "ja-JP" => CmsUiStrings {
            skip_to_content: "本文へスキップ",
            theme: "テーマ",
            language_label: "言語",
            overview: "概要",
            all_pages: "すべてのページ",
            previous: "前へ",
            next: "次へ",
            more_prefix: "その他",
            explore: "ページ一覧",
            discovery_and_feeds: "フィード・サイトマップ",
            not_found_badge: "404 · ページが見つかりません",
            not_found_action: "トップへ戻る",
            messenger_sub: "ライブチャット",
            messenger_welcome: "こんにちは！ご質問があればこちらからお気軽にお送りください。",
            messenger_placeholder: "メッセージを入力…",
            messenger_send: "送信",
            messenger_chat_btn: "💬 チャット",
        },
        "vi" => CmsUiStrings {
            skip_to_content: "Chuyển đến nội dung",
            theme: "Giao diện",
            language_label: "Ngôn ngữ",
            overview: "Tổng quan",
            all_pages: "Tất cả trang",
            previous: "Trang trước",
            next: "Trang sau",
            more_prefix: "Thêm",
            explore: "Khám phá",
            discovery_and_feeds: "Khám phá & Nguồn cấp",
            not_found_badge: "404 · Không tìm thấy trang",
            not_found_action: "Quay lại Tổng quan",
            messenger_sub: "Trò chuyện trực tuyến",
            messenger_welcome:
                "Xin chào! Gửi tin nhắn bất cứ lúc nào và chúng tôi sẽ phản hồi ngay tại đây.",
            messenger_placeholder: "Nhập tin nhắn...",
            messenger_send: "Gửi",
            messenger_chat_btn: "💬 Trò chuyện",
        },
        "id" => CmsUiStrings {
            skip_to_content: "Lewati ke konten",
            theme: "Tema",
            language_label: "Bahasa",
            overview: "Ringkasan",
            all_pages: "Semua Halaman",
            previous: "Sebelumnya",
            next: "Berikutnya",
            more_prefix: "Lainnya",
            explore: "Jelajahi",
            discovery_and_feeds: "Penemuan & Feed",
            not_found_badge: "404 · Halaman Tidak Ditemukan",
            not_found_action: "Kembali ke Beranda",
            messenger_sub: "Obrolan langsung",
            messenger_welcome: "Halo! Kirim pesan kapan saja dan kami akan membalas di sini.",
            messenger_placeholder: "Tulis pesan...",
            messenger_send: "Kirim",
            messenger_chat_btn: "💬 Obrolan",
        },
        "ko-KR" => CmsUiStrings {
            skip_to_content: "본문으로 건너뛰기",
            theme: "테마",
            language_label: "언어",
            overview: "개요",
            all_pages: "전체 페이지",
            previous: "이전",
            next: "다음",
            more_prefix: "더보기",
            explore: "둘러보기",
            discovery_and_feeds: "피드 및 사이트맵",
            not_found_badge: "404 · 페이지를 찾을 수 없음",
            not_found_action: "개요로 돌아가기",
            messenger_sub: "실시간 메신저 상담",
            messenger_welcome: "안녕하세요! 궁금한 점이 있으시면 여기에 메시지를 남겨주세요.",
            messenger_placeholder: "메시지 입력...",
            messenger_send: "보내기",
            messenger_chat_btn: "💬 실시간 채팅",
        },
        "es-419" => CmsUiStrings {
            skip_to_content: "Ir al contenido",
            theme: "Tema",
            language_label: "Idioma",
            overview: "Resumen",
            all_pages: "Todas las páginas",
            previous: "Anterior",
            next: "Siguiente",
            more_prefix: "Más",
            explore: "Explorar",
            discovery_and_feeds: "Descubrimiento y Feeds",
            not_found_badge: "404 · Página no encontrada",
            not_found_action: "Volver al inicio",
            messenger_sub: "Chat en vivo",
            messenger_welcome:
                "¡Hola! Envíanos un mensaje cuando quieras y te responderemos aquí mismo.",
            messenger_placeholder: "Escribe un mensaje...",
            messenger_send: "Enviar",
            messenger_chat_btn: "💬 Chat",
        },
        "pt-BR" => CmsUiStrings {
            skip_to_content: "Pular para o conteúdo",
            theme: "Tema",
            language_label: "Idioma",
            overview: "Visão geral",
            all_pages: "Todas as páginas",
            previous: "Anterior",
            next: "Próxima",
            more_prefix: "Mais",
            explore: "Explorar",
            discovery_and_feeds: "Descoberta e Feeds",
            not_found_badge: "404 · Página não encontrada",
            not_found_action: "Voltar ao início",
            messenger_sub: "Chat ao vivo",
            messenger_welcome: "Olá! Envie uma mensagem a qualquer momento e responderemos aqui.",
            messenger_placeholder: "Escreva uma mensagem...",
            messenger_send: "Enviar",
            messenger_chat_btn: "💬 Chat",
        },
        "ru" => CmsUiStrings {
            skip_to_content: "Перейти к содержимому",
            theme: "Тема",
            language_label: "Язык",
            overview: "Обзор",
            all_pages: "Все страницы",
            previous: "Назад",
            next: "Далее",
            more_prefix: "Ещё",
            explore: "Разделы",
            discovery_and_feeds: "Индексы и ленты",
            not_found_badge: "404 · Страница не найдена",
            not_found_action: "Вернуться к обзору",
            messenger_sub: "Онлайн-чат",
            messenger_welcome: "Здравствуйте! Напишите нам здесь, и мы скоро ответим.",
            messenger_placeholder: "Введите сообщение...",
            messenger_send: "Отправить",
            messenger_chat_btn: "💬 Чат",
        },
        "uk" => CmsUiStrings {
            skip_to_content: "Перейти до вмісту",
            theme: "Тема",
            language_label: "Мова",
            overview: "Огляд",
            all_pages: "Усі сторінки",
            previous: "Назад",
            next: "Далі",
            more_prefix: "Більше",
            explore: "Огляд",
            discovery_and_feeds: "Стрічки та карта сайту",
            not_found_badge: "404 · Сторінку не знайдено",
            not_found_action: "Назад до огляду",
            messenger_sub: "Чат наживо",
            messenger_welcome: "Вітаємо! Надішліть повідомлення тут, і ми відповімо.",
            messenger_placeholder: "Написати повідомлення...",
            messenger_send: "Надіслати",
            messenger_chat_btn: "💬 Чат",
        },
        "fr" => CmsUiStrings {
            skip_to_content: "Aller au contenu",
            theme: "Thème",
            language_label: "Langue",
            overview: "Aperçu",
            all_pages: "Toutes les pages",
            previous: "Précédent",
            next: "Suivant",
            more_prefix: "Plus",
            explore: "Explorer",
            discovery_and_feeds: "Flux & Découverte",
            not_found_badge: "404 · Page introuvable",
            not_found_action: "Retour à l’accueil",
            messenger_sub: "Messagerie en direct",
            messenger_welcome: "Bonjour ! Envoyez un message et nous vous répondrons ici.",
            messenger_placeholder: "Écrire un message...",
            messenger_send: "Envoyer",
            messenger_chat_btn: "💬 Discuter",
        },
        "de" => CmsUiStrings {
            skip_to_content: "Zum Inhalt springen",
            theme: "Design",
            language_label: "Sprache",
            overview: "Übersicht",
            all_pages: "Alle Seiten",
            previous: "Zurück",
            next: "Weiter",
            more_prefix: "Mehr",
            explore: "Entdecken",
            discovery_and_feeds: "Feeds & Verzeichnis",
            not_found_badge: "404 · Seite nicht gefunden",
            not_found_action: "Zur Übersicht",
            messenger_sub: "Live-Chat",
            messenger_welcome: "Hallo! Schreiben Sie uns gerne jederzeit direkt hier.",
            messenger_placeholder: "Nachricht eingeben...",
            messenger_send: "Senden",
            messenger_chat_btn: "💬 Chat",
        },
        "zh-TW" => CmsUiStrings {
            skip_to_content: "跳至主要內容",
            theme: "佈景主題",
            language_label: "語言",
            overview: "總覽",
            all_pages: "所有頁面",
            previous: "上一頁",
            next: "下一頁",
            more_prefix: "更多",
            explore: "探索",
            discovery_and_feeds: "索引與訂閱",
            not_found_badge: "404 · 找不到頁面",
            not_found_action: "返回首頁總覽",
            messenger_sub: "即時線上對話",
            messenger_welcome: "您好！歡迎隨時在此傳送訊息，我們會即時回覆。",
            messenger_placeholder: "輸入訊息…",
            messenger_send: "傳送",
            messenger_chat_btn: "💬 線上客服",
        },
        "hi" => CmsUiStrings {
            skip_to_content: "सामग्री पर जाएं",
            theme: "थीम",
            language_label: "भाषा",
            overview: "अवलोकन",
            all_pages: "सभी पृष्ठ",
            previous: "पिछला",
            next: "अगला",
            more_prefix: "अधिक",
            explore: "अन्वेषण करें",
            discovery_and_feeds: "फ़ीड और साइटमैप",
            not_found_badge: "404 · पृष्ठ नहीं मिला",
            not_found_action: "अवलोकन पर लौटें",
            messenger_sub: "लाइव मैसेंजर चैट",
            messenger_welcome: "नमस्ते! अपना संदेश यहाँ भेजें, हम शीघ्र उत्तर देंगे।",
            messenger_placeholder: "संदेश लिखें...",
            messenger_send: "भेजें",
            messenger_chat_btn: "💬 चैट",
        },
        "tr" => CmsUiStrings {
            skip_to_content: "İçeriğe atla",
            theme: "Tema",
            language_label: "Dil",
            overview: "Genel Bakış",
            all_pages: "Tüm Sayfalar",
            previous: "Önceki",
            next: "Sonraki",
            more_prefix: "Diğer",
            explore: "Keşfet",
            discovery_and_feeds: "Akışlar ve Dizin",
            not_found_badge: "404 · Sayfa Bulunamadı",
            not_found_action: "Ana Sayfaya Dön",
            messenger_sub: "Canlı Sohbet",
            messenger_welcome: "Merhaba! Bize buradan dilediğiniz zaman yazabilirsiniz.",
            messenger_placeholder: "Mesaj yazın...",
            messenger_send: "Gönder",
            messenger_chat_btn: "💬 Sohbet",
        },
        "it" => CmsUiStrings {
            skip_to_content: "Vai al contenuto",
            theme: "Tema",
            language_label: "Lingua",
            overview: "Panoramica",
            all_pages: "Tutte le pagine",
            previous: "Precedente",
            next: "Successivo",
            more_prefix: "Altro",
            explore: "Esplora",
            discovery_and_feeds: "Feed e Mappa del sito",
            not_found_badge: "404 · Pagina non trovata",
            not_found_action: "Torna alla panoramica",
            messenger_sub: "Chat dal vivo",
            messenger_welcome: "Ciao! Scrivici qui in qualsiasi momento e ti risponderemo.",
            messenger_placeholder: "Scrivi un messaggio...",
            messenger_send: "Invia",
            messenger_chat_btn: "💬 Chat",
        },
        "pl" => CmsUiStrings {
            skip_to_content: "Przejdź do treści",
            theme: "Motyw",
            language_label: "Język",
            overview: "Przegląd",
            all_pages: "Wszystkie strony",
            previous: "Poprzednia",
            next: "Następna",
            more_prefix: "Więcej",
            explore: "Przeglądaj",
            discovery_and_feeds: "Kanały i Mapa strony",
            not_found_badge: "404 · Nie znaleziono strony",
            not_found_action: "Wróć do przeglądu",
            messenger_sub: "Czat na żywo",
            messenger_welcome: "Cześć! Wyślij wiadomość tutaj, a wkrótce odpowiemy.",
            messenger_placeholder: "Napisz wiadomość...",
            messenger_send: "Wyślij",
            messenger_chat_btn: "💬 Czat",
        },
        "ar" => CmsUiStrings {
            skip_to_content: "تخطى إلى المحتوى",
            theme: "المظهر",
            language_label: "اللغة",
            overview: "نظرة عامة",
            all_pages: "جميع الصفحات",
            previous: "السابق",
            next: "التالي",
            more_prefix: "المزيد",
            explore: "استكشف",
            discovery_and_feeds: "الخلاصات وخريطة الموقع",
            not_found_badge: "404 · الصفحة غير موجودة",
            not_found_action: "العودة إلى النظرة العامة",
            messenger_sub: "محادثة فورية مباشرة",
            messenger_welcome: "مرحبًا! أرسل رسالتك في أي وقت وسنرد عليك هنا.",
            messenger_placeholder: "اكتب رسالتك...",
            messenger_send: "إرسال",
            messenger_chat_btn: "💬 محادثة",
        },
        "ca" => CmsUiStrings {
            skip_to_content: "Ves al contingut",
            theme: "Tema",
            language_label: "Idioma",
            overview: "Resum",
            all_pages: "Totes les pàgines",
            previous: "Anterior",
            next: "Següent",
            more_prefix: "Més",
            explore: "Explora",
            discovery_and_feeds: "Canals i Mapa del lloc",
            not_found_badge: "404 · Pàgina no trobada",
            not_found_action: "Torna a l'inici",
            messenger_sub: "Xat en directe",
            messenger_welcome: "Hola! Envia'ns un missatge aquí i et respondrem de seguida.",
            messenger_placeholder: "Escriu un missatge...",
            messenger_send: "Envia",
            messenger_chat_btn: "💬 Xat",
        },
        _ => CmsUiStrings {
            skip_to_content: "Skip to content",
            theme: "Theme",
            language_label: "Language",
            overview: "Overview",
            all_pages: "All Pages",
            previous: "Previous",
            next: "Next",
            more_prefix: "More",
            explore: "Explore",
            discovery_and_feeds: "Discovery & Feeds",
            not_found_badge: "404 · Route Not Found",
            not_found_action: "Return to Overview",
            messenger_sub: "Live Messenger chat",
            messenger_welcome:
                "Hi there! Pick a topic or send a message — we usually reply right away.",
            messenger_placeholder: "Aa · Message...",
            messenger_send: "Send",
            messenger_chat_btn: "💬 Chat",
        },
    }
}
