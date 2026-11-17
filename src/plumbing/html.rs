// [LAYER: PLUMBING]
//! Pure, stateless HTML/XML attribute and text escaping helper (zero upward dependencies).

/// Escapes HTML and XML special characters (`&`, `<`, `>`, `"`, `'`) into safe entities.
pub fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Serializes any `Serialize` value to JSON safe for inline `<script>` interpolation,
/// escaping `<`, `>`, `&`, U+2028, and U+2029 so `</script>` or `<!--` cannot break out.
pub fn safe_script_json<T: serde::Serialize + ?Sized>(val: &T) -> String {
    let raw = serde_json::to_string(val).unwrap_or_else(|_| "null".to_string());
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '<' => out.push_str("\\u003c"),
            '>' => out.push_str("\\u003e"),
            '&' => out.push_str("\\u0026"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            _ => out.push(ch),
        }
    }
    out
}
