// [LAYER: UI]
//! Dedicated SSR renderers for zero-maintenance Link-in-Bio pages (`/bio`)
//! and separate Admin Analytics dashboards (`/admin`) for published CMS sites.

use axum::response::Html;

use crate::domain::cms::{
    extract_bio_links_from_pages, extract_bio_profile, find_cms_locale, negotiate_cms_locale,
    resolve_page_fields, CmsAppRecord, CmsSiteAnalytics,
};
use crate::plumbing::escape_html;
use crate::ui::cms_theme_css::resolve_effective_micro_theme;

fn theme_vars(
    surface: &str,
    accent: &str,
    font: &str,
    radius: &str,
) -> (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
) {
    let (bg, card, text, muted, border) = match surface {
        "dark" => (
            "#09090b",
            "#18181b",
            "#fafafa",
            "#a1a1aa",
            "rgba(255,255,255,0.12)",
        ),
        "paper" => ("#faf7f2", "#ffffff", "#1c1917", "#57534e", "#e7e5e4"),
        _ => ("#f8fafc", "#ffffff", "#0f172a", "#64748b", "#e2e8f0"),
    };
    let accent_hex = match accent {
        "emerald" => "#047857",
        "rose" => "#be123c",
        "amber" => "#b45309",
        "violet" => "#6d28d9",
        _ => "#4f46e5",
    };
    let font_css = match font {
        "serif" => "Georgia, Cambria, 'Times New Roman', serif",
        "mono" => "ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace",
        _ => "system-ui, -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif",
    };
    let radius_css = match radius {
        "sharp" => "4px",
        "pill" => "9999px",
        _ => "14px",
    };
    (
        bg, card, text, muted, border, accent_hex, font_css, radius_css,
    )
}

fn platform_badge(platform: &str) -> &'static str {
    match platform.to_ascii_lowercase().as_str() {
        "instagram" | "ig" => "IG",
        "x" | "twitter" => "X",
        "youtube" | "yt" => "YT",
        "github" | "gh" => "GH",
        "tiktok" => "TT",
        "linkedin" => "IN",
        "discord" => "DC",
        "substack" => "SS",
        "spotify" => "SP",
        "twitch" => "TW",
        "email" | "mailto" => "@",
        _ => "WEB",
    }
}

/// Renders the Linktree-inspired Link-in-Bio page matching the published site's theme tokens.
#[allow(dead_code)]
pub fn render_link_in_bio_html(
    app: &CmsAppRecord,
    slug: &str,
    base_href: Option<&str>,
) -> Html<String> {
    render_link_in_bio_html_with_locale(app, slug, base_href, None, None)
}

/// Renders the Link-in-Bio page in the negotiated visitor locale (including RTL direction).
pub fn render_link_in_bio_html_with_locale(
    app: &CmsAppRecord,
    slug: &str,
    base_href: Option<&str>,
    requested_lang: Option<&str>,
    accept_lang: Option<&str>,
) -> Html<String> {
    let theme = resolve_effective_micro_theme(app);
    let active_code = negotiate_cms_locale(
        requested_lang,
        accept_lang,
        theme.default_locale.as_deref(),
        &theme.enabled_locales,
    );
    let locale_spec = find_cms_locale(active_code);
    let dir_attr = if locale_spec.rtl { "rtl" } else { "ltr" };
    let (bg, card, text, muted, border, accent, font_css, radius_css) = theme_vars(
        &theme.surface,
        &theme.accent_class,
        &theme.font,
        &theme.radius,
    );
    let mut localized_app = app.clone();
    localized_app.pages = app
        .pages
        .iter()
        .map(|p| {
            let (r_title, r_badge, r_summary, r_body) = resolve_page_fields(
                &p.title,
                &p.badge,
                &p.summary,
                &p.body,
                &p.translations,
                active_code,
            );
            let mut copy = p.clone();
            copy.title = r_title.to_string();
            copy.badge = r_badge.to_string();
            copy.summary = r_summary.to_string();
            copy.body = r_body.to_vec();
            copy
        })
        .collect();
    let (display_name, handle, bio_summary) = extract_bio_profile(&localized_app);
    let bio_links = extract_bio_links_from_pages(&localized_app.pages);
    let initials: String = display_name
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase();
    let initials = if initials.is_empty() {
        "H3".to_string()
    } else {
        initials
    };

    let base_site_href = base_href
        .map(ToString::to_string)
        .unwrap_or_else(|| format!("/v1/cms/sites/{slug}/preview"));
    let lang_suffix = if requested_lang.is_some() || active_code != "en" {
        format!("lang={}", escape_html(active_code))
    } else {
        String::new()
    };
    let site_overview_href = if lang_suffix.is_empty() {
        base_site_href.clone()
    } else {
        let sep = if base_site_href.contains('?') {
            '&'
        } else {
            '?'
        };
        format!("{base_site_href}{sep}{lang_suffix}")
    };

    let mut chips_html = String::new();
    let mut cards_html = String::new();

    if bio_links.is_empty() {
        for page in localized_app
            .pages
            .iter()
            .filter(|p| p.nav_placement.as_deref() != Some("hidden"))
            .take(6)
        {
            let page_sep = if base_site_href.contains('?') {
                '&'
            } else {
                '?'
            };
            let href = if lang_suffix.is_empty() {
                format!("{base_site_href}{page_sep}page={}", escape_html(&page.slug))
            } else {
                format!(
                    "{base_site_href}{page_sep}page={}&{lang_suffix}",
                    escape_html(&page.slug)
                )
            };
            cards_html.push_str(&format!(
                "<a class=\"bio-link\" href=\"{href}\"><span class=\"bio-icon\">PG</span><span class=\"bio-meta\"><strong>{}</strong><small>{}</small></span><span class=\"bio-arrow\">↗</span></a>",
                escape_html(&page.title),
                escape_html(&page.summary)
            ));
        }
    } else {
        for link in &bio_links {
            let badge = platform_badge(&link.platform);
            let go_href = if link.url.starts_with("mailto:") {
                escape_html(&link.url)
            } else {
                format!(
                    "/v1/cms/sites/{}/go/{}",
                    escape_html(slug),
                    escape_html(&link.id)
                )
            };
            let target_attr = if link.url.starts_with("mailto:") {
                ""
            } else {
                " target=\"_blank\" rel=\"noopener noreferrer\""
            };
            chips_html.push_str(&format!(
                "<a class=\"bio-chip\" href=\"{go_href}\"{target_attr} title=\"{}\">{}</a>",
                escape_html(&link.label),
                escape_html(badge)
            ));
            let sub = link.handle.as_deref().unwrap_or(&link.platform);
            cards_html.push_str(&format!(
                "<div class=\"bio-row\"><a class=\"bio-link\" href=\"{go_href}\"{target_attr}><span class=\"bio-icon\">{}</span><span class=\"bio-meta\"><strong>{}</strong><small>{}</small></span><span class=\"bio-arrow\">↗</span></a><button type=\"button\" class=\"bio-qr-btn\" data-qr-link=\"{}\" data-qr-label=\"{}\" data-qr-url=\"{}\" aria-label=\"Show QR code for {}\" title=\"Show in-person QR code\">QR</button></div>",
                escape_html(badge),
                escape_html(&link.label),
                escape_html(sub),
                escape_html(&link.id),
                escape_html(&link.label),
                escape_html(&link.url),
                escape_html(&link.label)
            ));
        }
    }

    let html = format!(
        r##"<!doctype html>
<html lang="{lang_code}" dir="{dir_attr}">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width,initial-scale=1" />
<title>{title} — Link in Bio</title>
<meta name="description" content="{bio_desc}" />
<style>
  :root {{ --bg:{bg}; --card:{card}; --text:{text}; --muted:{muted}; --border:{border}; --accent:{accent}; --radius:{radius_css}; }}
  * {{ box-sizing:border-box; }}
  body {{ margin:0; min-height:100vh; background:var(--bg); color:var(--text); font-family:{font_css}; display:flex; flex-direction:column; align-items:center; padding:40px 16px 56px; }}
  .bio-shell {{ width:100%; max-width:520px; display:flex; flex-direction:column; align-items:center; gap:18px; }}
  .avatar {{ width:84px; height:84px; border-radius:9999px; background:var(--accent); color:#fff; display:flex; align-items:center; justify-content:center; font-size:28px; font-weight:700; letter-spacing:-0.02em; box-shadow:0 10px 30px rgba(0,0,0,0.16); }}
  .profile {{ text-align:center; }}
  .profile h1 {{ margin:0 0 4px; font-size:24px; font-weight:700; letter-spacing:-0.02em; }}
  .handle {{ font-size:13px; color:var(--accent); font-weight:600; margin-bottom:8px; }}
  .bio-copy {{ margin:0; font-size:14px; line-height:1.5; color:var(--muted); max-width:420px; }}
  .chip-row {{ display:flex; flex-wrap:wrap; justify-content:center; gap:8px; }}
  .bio-chip {{ display:inline-flex; align-items:center; justify-content:center; width:36px; height:36px; border-radius:9999px; border:1px solid var(--border); background:var(--card); color:var(--text); text-decoration:none; font-size:11px; font-weight:700; transition:transform 120ms ease, border-color 120ms ease; }}
  .bio-chip:hover {{ transform:translateY(-2px); border-color:var(--accent); color:var(--accent); }}
  .link-stack {{ width:100%; display:flex; flex-direction:column; gap:12px; margin-top:6px; }}
  .bio-row {{ display:flex; align-items:stretch; gap:8px; }}
  .bio-link {{ flex:1; min-width:0; display:flex; align-items:center; gap:14px; padding:14px 16px; border-radius:var(--radius); border:1px solid var(--border); background:var(--card); color:var(--text); text-decoration:none; transition:transform 140ms ease, border-color 140ms ease, box-shadow 140ms ease; }}
  .bio-link:hover {{ transform:translateY(-2px); border-color:var(--accent); box-shadow:0 8px 24px rgba(0,0,0,0.08); }}
  .bio-qr-btn {{ width:48px; flex-shrink:0; border-radius:var(--radius); border:1px solid var(--border); background:var(--card); color:var(--muted); font-size:11px; font-weight:700; letter-spacing:0.04em; cursor:pointer; display:inline-flex; align-items:center; justify-content:center; transition:border-color 120ms ease, color 120ms ease; }}
  .bio-qr-btn:hover, .share-pill:hover {{ border-color:var(--accent); color:var(--text); }}
  .share-pill {{ display:inline-flex; align-items:center; gap:6px; padding:7px 14px; border-radius:9999px; border:1px solid var(--border); background:var(--card); color:var(--text); font-size:12px; font-weight:600; cursor:pointer; }}
  .qr-modal-backdrop {{ position:fixed; inset:0; background:rgba(0,0,0,0.68); display:none; align-items:center; justify-content:center; padding:16px; z-index:50; }}
  .qr-modal-backdrop[data-open="true"] {{ display:flex; }}
  .qr-modal {{ width:100%; max-width:360px; background:var(--card); color:var(--text); border:1px solid var(--border); border-radius:20px; padding:22px; text-align:center; display:flex; flex-direction:column; gap:14px; box-shadow:0 24px 48px rgba(0,0,0,0.35); }}
  .qr-frame {{ background:#ffffff; padding:14px; border-radius:14px; display:inline-flex; margin:0 auto; }}
  .qr-frame img {{ display:block; width:220px; height:220px; }}
  .qr-url {{ font-size:11px; color:var(--muted); word-break:break-all; margin:0; }}
  .qr-actions {{ display:flex; gap:8px; justify-content:center; flex-wrap:wrap; }}
  .qr-act {{ padding:8px 14px; border-radius:10px; border:1px solid var(--border); background:var(--bg); color:var(--text); font-size:12px; font-weight:600; cursor:pointer; text-decoration:none; }}
  .qr-act.primary {{ background:var(--accent); border-color:var(--accent); color:#fff; }}
  .qr-toggle {{ display:flex; align-items:center; justify-content:center; gap:8px; font-size:12px; color:var(--muted); cursor:pointer; }}
  .bio-icon {{ width:38px; height:38px; border-radius:10px; background:var(--accent); color:#fff; display:inline-flex; align-items:center; justify-content:center; font-size:11px; font-weight:700; flex-shrink:0; }}
  .bio-meta {{ flex:1; min-width:0; display:flex; flex-direction:column; gap:2px; }}
  .bio-meta strong {{ font-size:15px; font-weight:600; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }}
  .bio-meta small {{ font-size:12px; color:var(--muted); white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }}
  .bio-arrow {{ color:var(--muted); font-size:15px; font-weight:600; }}
  .bio-footer {{ margin-top:20px; display:flex; flex-wrap:wrap; justify-content:center; gap:14px; font-size:12px; color:var(--muted); }}
  .bio-footer a {{ color:var(--muted); text-decoration:none; border-bottom:1px solid transparent; }}
  .bio-footer a:hover {{ color:var(--text); border-bottom-color:var(--accent); }}
</style>
</head>
<body>
  <main class="bio-shell">
    <div class="avatar" aria-hidden="true">{initials}</div>
    <div class="profile">
      <h1>{title}</h1>
      <div class="handle">{handle}</div>
      <p class="bio-copy">{bio_desc}</p>
    </div>
    <button type="button" class="share-pill" id="share-bio-qr-btn">Share Bio QR / NFC</button>
    <a class="share-pill" style="text-decoration:none;margin-top:-8px;" href="/v1/cms/sites/{slug_escaped}/contact.vcf" download="{slug_escaped}.vcf">Save Contact (.vcf)</a>
    {chips_section}
    <section class="link-stack" aria-label="Links">{cards_html}</section>
    <footer class="bio-footer">
      <a href="{site_overview_href}">Full Website</a>
      <span>Zero-maintenance HEAV3NS-PRESS</span>
    </footer>
  </main>
  <div class="qr-modal-backdrop" id="qr-modal-backdrop" data-default-title="{title}" role="dialog" aria-modal="true" aria-labelledby="qr-modal-title" data-open="false">
    <div class="qr-modal">
      <div style="display:flex;align-items:center;justify-content:space-between;gap:8px;">
        <strong id="qr-modal-title" style="font-size:15px;">{title}</strong>
        <button type="button" class="qr-act" id="qr-close-btn" aria-label="Close QR dialog">✕</button>
      </div>
      <div class="qr-frame"><img id="qr-img" src="/v1/cms/sites/{slug_escaped}/qr.svg" alt="Scannable QR code" width="220" height="220" /></div>
      <p class="qr-url" id="qr-url-text"></p>
      <label class="qr-toggle" id="qr-track-wrap" style="display:none;">
        <input type="checkbox" id="qr-track-toggle" />
        <span>Count QR scans in Analytics</span>
      </label>
      <div class="qr-actions">
        <button type="button" class="qr-act primary" id="qr-copy-btn">Copy Link</button>
        <button type="button" class="qr-act" id="qr-nfc-btn">Write NFC Tag</button>
        <button type="button" class="qr-act" id="qr-nfc-read-btn" style="display:none;">Verify Tag</button>
        <a class="qr-act" id="qr-download-btn" href="/v1/cms/sites/{slug_escaped}/qr.svg" download="{slug_escaped}-qr.svg">SVG</a>
        <button type="button" class="qr-act" id="qr-png-btn">PNG</button>
      </div>
      <p class="qr-url" id="qr-nfc-status" aria-live="polite"></p>
    </div>
  </div>
  <script>
    (function() {{
      var slug = {slug_js};
      var backdrop = document.getElementById("qr-modal-backdrop");
      var img = document.getElementById("qr-img");
      var titleEl = document.getElementById("qr-modal-title");
      var urlEl = document.getElementById("qr-url-text");
      var trackWrap = document.getElementById("qr-track-wrap");
      var trackToggle = document.getElementById("qr-track-toggle");
      var copyBtn = document.getElementById("qr-copy-btn");
      var nfcBtn = document.getElementById("qr-nfc-btn");
      var nfcReadBtn = document.getElementById("qr-nfc-read-btn");
      var nfcStatus = document.getElementById("qr-nfc-status");
      var dlBtn = document.getElementById("qr-download-btn");
      var closeBtn = document.getElementById("qr-close-btn");
      var activeLinkId = "";
      var activeDirectUrl = window.location.origin + "/v1/cms/sites/" + encodeURIComponent(slug) + "/bio";
      var hasWebNfc = typeof window !== "undefined" && "NDEFReader" in window;
      var nfcAbort = null;
      function cancelNfcOp() {{
        if (nfcAbort) {{ try {{ nfcAbort.abort(); }} catch (e) {{}} nfcAbort = null; }}
      }}
      function buildChannelUrl(via) {{
        var tracked = Boolean(trackToggle.checked);
        if (activeLinkId) {{
          if (!tracked || activeDirectUrl.startsWith("mailto:")) return activeDirectUrl;
          return window.location.origin + "/v1/cms/sites/" + encodeURIComponent(slug) + "/go/" + encodeURIComponent(activeLinkId) + (via ? "?via=" + via : "");
        }}
        return window.location.origin + "/v1/cms/sites/" + encodeURIComponent(slug) + "/bio" + (tracked && via ? "?via=" + via : "");
      }}
      function updateNfcHint() {{
        if (hasWebNfc) {{
          nfcBtn.textContent = "Write NFC Tag";
          nfcReadBtn.style.display = "inline-flex";
          nfcStatus.textContent = "NFC ready: tap Write NFC Tag or Verify Tag to read back an existing tag.";
        }} else {{
          nfcBtn.textContent = "Copy NFC URL";
          nfcReadBtn.style.display = "none";
          nfcStatus.textContent = "Direct Web NFC requires Android Chrome. Tap Copy NFC URL for iOS Shortcuts or NFC Tools.";
        }}
      }}
      function renderQr() {{
        var tracked = Boolean(trackToggle.checked);
        var svgSrc = "/v1/cms/sites/" + encodeURIComponent(slug) + "/qr.svg" + (activeLinkId ? "?link=" + encodeURIComponent(activeLinkId) + (tracked ? "&mode=tracked" : "") : (tracked ? "?mode=tracked" : ""));
        var displayUrl = buildChannelUrl("qr");
        img.src = svgSrc;
        dlBtn.href = svgSrc;
        dlBtn.download = slug + (activeLinkId ? "-" + activeLinkId : "-bio") + "-qr.svg";
        urlEl.textContent = displayUrl;
        updateNfcHint();
      }}
      function openQr(linkId, label, directUrl) {{
        cancelNfcOp();
        activeLinkId = linkId || "";
        activeDirectUrl = directUrl || (window.location.origin + "/v1/cms/sites/" + encodeURIComponent(slug) + "/bio");
        titleEl.textContent = label || backdrop.getAttribute("data-default-title") || "QR Code";
        copyBtn.textContent = "Copy Link";
        trackWrap.style.display = !activeDirectUrl.startsWith("mailto:") ? "flex" : "none";
        renderQr();
        backdrop.setAttribute("data-open", "true");
        closeBtn.focus();
      }}
      function closeQr() {{ cancelNfcOp(); backdrop.setAttribute("data-open", "false"); }}
      document.getElementById("share-bio-qr-btn").addEventListener("click", function() {{ openQr("", "", ""); }});
      document.querySelectorAll(".bio-qr-btn").forEach(function(btn) {{
        btn.addEventListener("click", function() {{
          openQr(btn.getAttribute("data-qr-link"), btn.getAttribute("data-qr-label"), btn.getAttribute("data-qr-url"));
        }});
      }});
      trackToggle.addEventListener("change", renderQr);
      closeBtn.addEventListener("click", closeQr);
      backdrop.addEventListener("click", function(e) {{ if (e.target === backdrop) closeQr(); }});
      document.addEventListener("keydown", function(e) {{ if (e.key === "Escape") closeQr(); }});
      nfcBtn.addEventListener("click", async function() {{
        var targetUrl = buildChannelUrl("nfc");
        if (!targetUrl) return;
        if (!hasWebNfc) {{
          if (navigator.clipboard) {{
            await navigator.clipboard.writeText(targetUrl);
            nfcStatus.textContent = "NFC URL copied ✓ (" + targetUrl + ")";
          }}
          return;
        }}
        try {{
          cancelNfcOp();
          nfcAbort = typeof AbortController !== "undefined" ? new AbortController() : null;
          nfcStatus.textContent = "Hold your NFC tag near the back of your device...";
          var ndef = new window.NDEFReader();
          await ndef.write({{ records: [{{ recordType: "url", data: targetUrl }}] }}, nfcAbort ? {{ signal: nfcAbort.signal }} : undefined);
          nfcAbort = null;
          nfcStatus.textContent = "NFC tag written ✓ Ready to tap and share.";
        }} catch (err) {{
          nfcAbort = null;
          if (err && err.name === "AbortError") return;
          nfcStatus.textContent = "NFC write failed: " + (err && err.message ? err.message : "Tag not writable or cancelled.");
        }}
      }});
      nfcReadBtn.addEventListener("click", async function() {{
        if (!hasWebNfc) return;
        try {{
          cancelNfcOp();
          nfcAbort = typeof AbortController !== "undefined" ? new AbortController() : null;
          nfcStatus.textContent = "Tap an NFC tag to verify its stored URL...";
          var ndef = new window.NDEFReader();
          await ndef.scan(nfcAbort ? {{ signal: nfcAbort.signal }} : undefined);
          ndef.onreading = function(ev) {{
            var dec = new TextDecoder();
            var urls = [];
            (ev.message && ev.message.records || []).forEach(function(r) {{
              if (r.recordType === "url" && r.data) urls.push(dec.decode(r.data));
            }});
            nfcStatus.textContent = urls.length ? ("Verified NFC tag ✓ -> " + urls[0]) : "NFC tag read, no URL record found.";
            cancelNfcOp();
          }};
        }} catch (err) {{
          nfcAbort = null;
          if (err && err.name === "AbortError") return;
          nfcStatus.textContent = "NFC scan failed: " + (err && err.message ? err.message : "Permission denied.");
        }}
      }});
      document.getElementById("qr-png-btn").addEventListener("click", function() {{
        var canvas = document.createElement("canvas");
        canvas.width = 512;
        canvas.height = 512;
        var ctx = canvas.getContext("2d");
        if (!ctx || !img.complete) return;
        ctx.fillStyle = "#ffffff";
        ctx.fillRect(0, 0, 512, 512);
        ctx.imageSmoothingEnabled = false;
        ctx.drawImage(img, 0, 0, 512, 512);
        var a = document.createElement("a");
        a.href = canvas.toDataURL("image/png");
        a.download = slug + (activeLinkId ? "-" + activeLinkId : "-bio") + "-qr.png";
        a.click();
      }});
      copyBtn.addEventListener("click", function() {{
        if (navigator.clipboard && urlEl.textContent) {{
          navigator.clipboard.writeText(urlEl.textContent);
          copyBtn.textContent = "Copied ✓";
          setTimeout(function() {{ copyBtn.textContent = "Copy Link"; }}, 1500);
        }}
      }});
    }})();
  </script>
</body>
</html>"##,
        title = escape_html(&display_name),
        bio_desc = escape_html(&bio_summary),
        handle = escape_html(&handle),
        initials = escape_html(&initials),
        chips_section = if chips_html.is_empty() {
            String::new()
        } else {
            format!("<nav class=\"chip-row\" aria-label=\"Social accounts\">{chips_html}</nav>")
        },
        cards_html = cards_html,
        site_overview_href = escape_html(&site_overview_href),
        slug_escaped = escape_html(slug),
        slug_js = serde_json::to_string(slug)
            .unwrap_or_else(|_| "\"\"".to_string())
            .replace('<', "\\u003c")
            .replace('>', "\\u003e")
            .replace('&', "\\u0026")
            .replace('\u{2028}', "\\u2028")
            .replace('\u{2029}', "\\u2029"),
        lang_code = escape_html(locale_spec.code),
        dir_attr = dir_attr,
    );
    Html(html)
}

fn escape_vcard_value(raw: &str) -> String {
    raw.replace('\\', "\\\\")
        .replace('\n', " ")
        .replace('\r', "")
        .replace(';', "\\;")
        .replace(',', "\\,")
}

/// Renders a standard vCard 3.0 `.vcf` contact file for NFC / in-person contact sharing.
pub fn render_bio_vcard(app: &CmsAppRecord, slug: &str, origin: &str) -> String {
    let (display_name, handle, bio_summary) = extract_bio_profile(app);
    let bio_links = extract_bio_links_from_pages(&app.pages);
    let safe_origin = origin.replace(['\r', '\n'], "");
    let safe_slug = slug.replace(['\r', '\n'], "");
    let mut lines = vec![
        "BEGIN:VCARD".to_string(),
        "VERSION:3.0".to_string(),
        format!("FN:{}", escape_vcard_value(&display_name)),
        format!("NICKNAME:{}", escape_vcard_value(&handle)),
        format!("NOTE:{}", escape_vcard_value(&bio_summary)),
        format!("URL:{safe_origin}/v1/cms/sites/{safe_slug}/bio"),
    ];
    for link in bio_links {
        let clean_url = link.url.replace(['\r', '\n'], "");
        let clean_type: String = link
            .platform
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect();
        let safe_link_escaped = escape_vcard_value(&clean_url);
        if let Some(mail) = clean_url.strip_prefix("mailto:") {
            lines.push(format!("EMAIL:{}", escape_vcard_value(mail)));
        } else if clean_type.is_empty() {
            lines.push(format!("URL:{safe_link_escaped}"));
        } else {
            lines.push(format!("URL;TYPE={clean_type}:{safe_link_escaped}"));
        }
    }
    lines.push("END:VCARD".to_string());
    lines.join("\r\n")
}

/// Renders the separate zero-maintenance Admin Analytics HTML dashboard for a published site.
pub fn render_admin_analytics_html(
    app: &CmsAppRecord,
    analytics: &CmsSiteAnalytics,
) -> Html<String> {
    let slug = &analytics.slug;
    let bio_links = extract_bio_links_from_pages(&app.pages);
    let ctr = if analytics.bio_visits > 0 {
        (analytics.total_link_clicks as f64 / analytics.bio_visits as f64) * 100.0
    } else if analytics.total_visits > 0 {
        (analytics.total_link_clicks as f64 / analytics.total_visits as f64) * 100.0
    } else {
        0.0
    };

    let mut page_rows: Vec<(&String, &u64)> = analytics.page_views.iter().collect();
    page_rows.sort_by(|a, b| b.1.cmp(a.1));
    let pages_html = if page_rows.is_empty() {
        "<tr><td colspan=\"2\" class=\"muted\">No page visits recorded yet. Open your live site or bio page to start counting.</td></tr>".to_string()
    } else {
        page_rows
            .into_iter()
            .take(10)
            .map(|(p, count)| {
                format!(
                    "<tr><td><code>/{}</code></td><td class=\"num\">{}</td></tr>",
                    escape_html(p),
                    count
                )
            })
            .collect()
    };

    let mut link_rows_html = String::new();
    let max_clicks = analytics
        .link_clicks
        .values()
        .copied()
        .max()
        .unwrap_or(1)
        .max(1);
    if bio_links.is_empty() {
        link_rows_html.push_str(
            "<tr><td colspan=\"3\" class=\"muted\">No Link-in-Bio accounts configured yet. Chat with the builder to add your accounts.</td></tr>",
        );
    } else {
        for link in &bio_links {
            let clicks = analytics.link_clicks.get(&link.id).copied().unwrap_or(0);
            let pct = ((clicks as f64 / max_clicks as f64) * 100.0).round() as u64;
            link_rows_html.push_str(&format!(
                "<tr><td><strong>{}</strong> <span class=\"tag\">{}</span></td><td><div class=\"bar-track\"><div class=\"bar-fill\" style=\"width:{pct}%\"></div></div></td><td class=\"num\">{}</td></tr>",
                escape_html(&link.label),
                escape_html(&link.platform),
                clicks
            ));
        }
    }

    let max_daily = analytics
        .daily_visits
        .iter()
        .map(|d| d.visits + d.clicks)
        .max()
        .unwrap_or(1)
        .max(1);
    let daily_html = if analytics.daily_visits.is_empty() {
        "<p class=\"muted\">Daily traffic will appear here as visitors arrive.</p>".to_string()
    } else {
        let bars: String = analytics
            .daily_visits
            .iter()
            .rev()
            .take(14)
            .rev()
            .map(|b| {
                let h = (((b.visits + b.clicks) as f64 / max_daily as f64) * 100.0)
                    .round()
                    .max(8.0) as u64;
                format!(
                    "<div class=\"day-col\" title=\"{}: {} visits, {} clicks\"><div class=\"day-bar\" style=\"height:{h}%\"></div><span>{}</span></div>",
                    escape_html(&b.date),
                    b.visits,
                    b.clicks,
                    escape_html(b.date.get(5..).unwrap_or(&b.date))
                )
            })
            .collect();
        format!("<div class=\"day-chart\">{bars}</div>")
    };

    let html = format!(
        r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width,initial-scale=1" />
<title>{site_name} — Admin Analytics</title>
<style>
  * {{ box-sizing:border-box; }}
  body {{ margin:0; background:#09090b; color:#fafafa; font-family:system-ui,-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif; padding:32px 20px 64px; }}
  .wrap {{ max-width:960px; margin:0 auto; display:flex; flex-direction:column; gap:20px; }}
  .top {{ display:flex; flex-wrap:wrap; align-items:center; justify-content:space-between; gap:12px; border-bottom:1px solid #27272a; padding-bottom:16px; }}
  .top h1 {{ margin:0; font-size:22px; }}
  .sub {{ color:#a1a1aa; font-size:13px; margin-top:4px; }}
  .actions {{ display:flex; flex-wrap:wrap; gap:8px; }}
  .btn {{ display:inline-flex; align-items:center; padding:8px 14px; border-radius:10px; border:1px solid #3f3f46; background:#18181b; color:#fafafa; text-decoration:none; font-size:13px; font-weight:500; }}
  .btn:hover {{ border-color:#7c3aed; }}
  .btn.primary {{ background:#4f46e5; border-color:#4f46e5; }}
  .kpi-grid {{ display:grid; grid-template-columns:repeat(auto-fit,minmax(180px,1fr)); gap:12px; }}
  .kpi {{ background:#18181b; border:1px solid #27272a; border-radius:14px; padding:16px; }}
  .kpi-lbl {{ font-size:12px; color:#a1a1aa; text-transform:uppercase; letter-spacing:0.06em; }}
  .kpi-val {{ font-size:28px; font-weight:700; margin-top:6px; }}
  .panel {{ background:#18181b; border:1px solid #27272a; border-radius:14px; padding:18px; }}
  .panel h2 {{ margin:0 0 12px; font-size:15px; }}
  table {{ width:100%; border-collapse:collapse; font-size:13px; }}
  th, td {{ text-align:left; padding:10px 8px; border-bottom:1px solid #27272a; }}
  .num {{ text-align:right; font-variant-numeric:tabular-nums; font-weight:600; }}
  .muted {{ color:#a1a1aa; font-size:13px; }}
  .tag {{ display:inline-block; font-size:11px; padding:2px 8px; border-radius:999px; background:#27272a; color:#d4d4d8; margin-left:6px; }}
  .bar-track {{ height:8px; background:#27272a; border-radius:999px; overflow:hidden; min-width:120px; }}
  .bar-fill {{ height:100%; background:#7c3aed; border-radius:999px; }}
  .day-chart {{ display:flex; align-items:flex-end; gap:10px; height:120px; padding-top:12px; }}
  .day-col {{ flex:1; display:flex; flex-direction:column; align-items:center; gap:6px; height:100%; justify-content:flex-end; }}
  .day-bar {{ width:100%; max-width:34px; background:linear-gradient(180deg,#8b5cf6,#4f46e5); border-radius:6px 6px 2px 2px; }}
  .day-col span {{ font-size:11px; color:#a1a1aa; }}
</style>
</head>
<body>
  <main class="wrap">
    <header class="top">
      <div>
        <h1>{site_name} · Admin Analytics</h1>
        <div class="sub">Zero-maintenance visitor &amp; Link-in-Bio telemetry for <code>/{slug}</code></div>
      </div>
      <nav class="actions">
        <a class="btn primary" href="/v1/cms/sites/{slug}/bio">Open Link in Bio</a>
        <a class="btn" href="/v1/cms/sites/{slug}/preview">View Full Site</a>
        <a class="btn" href="/v1/cms/sites/{slug}/admin">Refresh</a>
      </nav>
    </header>

    <section class="kpi-grid">
      <div class="kpi"><div class="kpi-lbl">Total Visits</div><div class="kpi-val">{total_visits}</div></div>
      <div class="kpi"><div class="kpi-lbl">Unique Visitors</div><div class="kpi-val">{unique_visitors}</div></div>
      <div class="kpi"><div class="kpi-lbl">Bio Page Views</div><div class="kpi-val">{bio_visits}</div></div>
      <div class="kpi"><div class="kpi-lbl">Link Clicks ({ctr:.1}%)</div><div class="kpi-val">{total_clicks}</div></div>
    </section>

    <section class="kpi-grid">
      <div class="kpi"><div class="kpi-lbl">QR Scans</div><div class="kpi-val">{qr_scans}</div></div>
      <div class="kpi"><div class="kpi-lbl">NFC Taps</div><div class="kpi-val">{nfc_taps}</div></div>
      <div class="kpi"><div class="kpi-lbl">Direct Web</div><div class="kpi-val">{web_hits}</div></div>
    </section>

    <section class="panel">
      <h2>Daily Traffic (Last 14 Days)</h2>
      {daily_html}
    </section>

    <section class="panel">
      <h2>Link-in-Bio Account Clicks</h2>
      <table>
        <thead><tr><th>Account / Link</th><th>Share</th><th class="num">Clicks</th></tr></thead>
        <tbody>{link_rows_html}</tbody>
      </table>
    </section>

    <section class="panel">
      <h2>Page Views</h2>
      <table>
        <thead><tr><th>Route</th><th class="num">Visits</th></tr></thead>
        <tbody>{pages_html}</tbody>
      </table>
    </section>
  </main>
</body>
</html>"##,
        site_name = escape_html(&app.name),
        slug = escape_html(slug),
        total_visits = analytics.total_visits,
        unique_visitors = analytics.unique_visitors,
        bio_visits = analytics.bio_visits,
        total_clicks = analytics.total_link_clicks,
        qr_scans = analytics.channel_counts.get("qr").copied().unwrap_or(0),
        nfc_taps = analytics.channel_counts.get("nfc").copied().unwrap_or(0),
        web_hits = analytics.channel_counts.get("web").copied().unwrap_or(0),
        ctr = ctr,
        daily_html = daily_html,
        link_rows_html = link_rows_html,
        pages_html = pages_html,
    );
    Html(html)
}
