// [LAYER: UI]
import type { AppFile } from "@/types/galxai";
import { extractMicroThemeFromFiles } from "./micro-cms-sync.ts";
import { PREVIEW_OFFLINE_CSS } from "./preview-css.ts";

function escapeHtmlAttr(input: string): string {
  return input
    .replace(/&/g, "&amp;")
    .replace(/"/g, "&quot;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;");
}

function stripTopLevelTypeDeclarations(source: string): string {
  const lines = source.split("\n");
  const out: string[] = [];
  let skipping: "interface" | "type" | null = null;
  let braceDepth = 0;

  for (const line of lines) {
    if (!skipping) {
      if (/^\s*(?:export\s+)?interface\s+\w+/.test(line)) {
        skipping = "interface";
        braceDepth = (line.match(/\{/g)?.length ?? 0) - (line.match(/\}/g)?.length ?? 0);
        if (braceDepth <= 0 && line.includes("}")) skipping = null;
        continue;
      }
      if (/^\s*(?:export\s+)?type\s+\w+(?:<[^>]*>)?\s*=/.test(line)) {
        skipping = "type";
        braceDepth = (line.match(/\{/g)?.length ?? 0) - (line.match(/\}/g)?.length ?? 0);
        if (braceDepth <= 0 && line.trimEnd().endsWith(";")) skipping = null;
        continue;
      }
      out.push(line);
      continue;
    }

    braceDepth += (line.match(/\{/g)?.length ?? 0) - (line.match(/\}/g)?.length ?? 0);
    if (skipping === "interface" && braceDepth <= 0) {
      skipping = null;
    } else if (skipping === "type" && braceDepth <= 0 && line.trimEnd().endsWith(";")) {
      skipping = null;
    }
  }
  return out.join("\n");
}

/**
 * Lightweight, zero-dependency TSX -> JS transpiler for the sandboxed preview iframe.
 * Strips TypeScript-only syntax (`import`, `export`, `interface`, `type`, type annotations)
 * and transforms JSX tags into `__h(tag, props, ...children)` calls.
 */
export function transpileTsxToJs(source: string): string {
  let code = stripTopLevelTypeDeclarations(source)
    // Remove import statements
    .replace(/^\s*import\s+(?:type\s+)?[\s\S]*?from\s+["'][^"']+["'];?\s*$/gm, "")
    .replace(/^\s*import\s+["'][^"']+["'];?\s*$/gm, "")
    // Strip `export default` / `export `
    .replace(/\bexport\s+default\s+/g, "")
    .replace(/\bexport\s+(?=(?:const|let|var|function|async\s+function)\b)/g, "")
    // Strip generic type arguments on hooks
    .replace(/\b(useState|useEffect|useMemo|useRef)<[^>]+>\(/g, "$1(")
    // Strip variable type annotations: `const foo: Type =`
    .replace(/\b(const|let|var)\s+(\w+)\s*:\s*[^=;\n]+=/g, "$1 $2 =")
    // Strip function return type annotations before `{`
    .replace(/\)\s*:\s*[A-Za-z0-9_$.<>\[\]|&\s]+\s*\{/g, ") {")
    // Strip parameter type annotations inside `(...)`
    .replace(/\(([^()]*)\)\s*(?=\{|=>)/g, (full, params: string) => {
      if (!params.includes(":")) return full;
      const cleaned = params
        .split(",")
        .map((p) => p.replace(/:\s*[^=]+(?==|$)/, "").trim())
        .join(", ");
      return full.replace(`(${params})`, `(${cleaned})`);
    });

  code = transformJsxInCode(code);
  return code;
}

function transformJsxInCode(input: string): string {
  let i = 0;
  const n = input.length;

  function skipString(quote: string): string {
    let out = quote;
    i++;
    while (i < n) {
      const ch = input[i];
      out += ch;
      if (ch === "\\" && i + 1 < n) {
        i++;
        out += input[i];
        i++;
        continue;
      }
      if (quote === "`" && ch === "$" && input[i + 1] === "{") {
        i++;
        out += "{";
        out += readBalancedBraces();
        continue;
      }
      i++;
      if (ch === quote) break;
    }
    return out;
  }

  function readBalancedBraces(): string {
    let depth = 1;
    let out = "";
    while (i < n && depth > 0) {
      const ch = input[i];
      if (ch === "'" || ch === '"' || ch === "`") {
        out += skipString(ch);
        continue;
      }
      if (ch === "/" && input[i + 1] === "/") {
        while (i < n && input[i] !== "\n") {
          out += input[i++];
        }
        continue;
      }
      if (ch === "/" && input[i + 1] === "*") {
        out += "/*";
        i += 2;
        while (i < n && !(input[i] === "*" && input[i + 1] === "/")) {
          out += input[i++];
        }
        if (i < n) {
          out += "*/";
          i += 2;
        }
        continue;
      }
      if (ch === "{") {
        depth++;
        out += ch;
        i++;
        continue;
      }
      if (ch === "}") {
        depth--;
        out += ch;
        i++;
        if (depth === 0) break;
        continue;
      }
      if (ch === "<" && isJsxStart(i)) {
        out += parseJsxElement();
        continue;
      }
      out += ch;
      i++;
    }
    return out;
  }

  function isJsxStart(pos: number): boolean {
    const next = input[pos + 1];
    if (!next) return false;
    if (next === ">") return true; // Fragment <>
    if (!/[A-Za-z_$]/.test(next)) return false;
    // Look back at previous non-whitespace char to distinguish `<` comparison from JSX
    let k = pos - 1;
    while (k >= 0 && /\s/.test(input[k])) k--;
    if (k < 0) return true;
    const prev = input[k];
    if ("(=,[!&|?:;{}>".includes(prev)) return true;
    const tail = input.slice(Math.max(0, k - 7), k + 1);
    return /\b(return|case|throw|yield|await|else)$/.test(tail);
  }

  function skipWs() {
    while (i < n && /\s/.test(input[i])) i++;
  }

  function parseJsxElement(): string {
    // Assumes input[i] === '<'
    i++; // consume '<'
    if (input[i] === ">") {
      // Fragment <>...</>
      i++; // consume '>'
      const children = parseJsxChildren("");
      return `__h(__Fragment, null${children.length ? ", " + children.join(", ") : ""})`;
    }

    let tag = "";
    while (i < n && /[A-Za-z0-9_$.]/.test(input[i])) {
      tag += input[i++];
    }
    const tagExpr = /^[a-z]/.test(tag) ? JSON.stringify(tag) : tag;

    const props: string[] = [];
    while (i < n) {
      skipWs();
      if (input[i] === "/" && input[i + 1] === ">") {
        i += 2;
        const propObj = props.length ? `{ ${props.join(", ")} }` : "null";
        return `__h(${tagExpr}, ${propObj})`;
      }
      if (input[i] === ">") {
        i++;
        break;
      }
      if (input[i] === "{") {
        i++;
        const spread = readBalancedBraces().slice(0, -1).trim();
        if (spread.startsWith("...")) {
          props.push(spread);
        }
        continue;
      }
      let attr = "";
      while (i < n && /[A-Za-z0-9_-]/.test(input[i])) {
        attr += input[i++];
      }
      if (!attr) {
        i++;
        continue;
      }
      skipWs();
      if (input[i] === "=") {
        i++;
        skipWs();
        if (input[i] === '"' || input[i] === "'") {
          const val = skipString(input[i]);
          props.push(`${JSON.stringify(attr)}: ${val}`);
        } else if (input[i] === "{") {
          i++;
          const expr = readBalancedBraces().slice(0, -1).trim();
          props.push(`${JSON.stringify(attr)}: ${expr}`);
        }
      } else {
        props.push(`${JSON.stringify(attr)}: true`);
      }
    }

    const children = parseJsxChildren(tag);
    const propObj = props.length ? `{ ${props.join(", ")} }` : "null";
    return `__h(${tagExpr}, ${propObj}${children.length ? ", " + children.join(", ") : ""})`;
  }

  function parseJsxChildren(closingTag: string): string[] {
    const children: string[] = [];
    let textBuf = "";

    const decodeEntities = (text: string): string =>
      text
        .replace(/&amp;/g, "&")
        .replace(/&lt;/g, "<")
        .replace(/&gt;/g, ">")
        .replace(/&quot;/g, '"')
        .replace(/&#39;|&apos;/g, "'")
        .replace(/&ldquo;/g, "\u201c")
        .replace(/&rdquo;/g, "\u201d")
        .replace(/&lsquo;/g, "\u2018")
        .replace(/&rsquo;/g, "\u2019")
        .replace(/&rarr;/g, "\u2192")
        .replace(/&larr;/g, "\u2190")
        .replace(/&mdash;/g, "\u2014")
        .replace(/&ndash;/g, "\u2013")
        .replace(/&bull;/g, "\u2022")
        .replace(/&middot;/g, "\u00b7")
        .replace(/&nbsp;/g, "\u00a0");

    const flushText = () => {
      const normalized = decodeEntities(textBuf.replace(/\s*\n\s*/g, " "));
      if (normalized.trim().length > 0) {
        children.push(JSON.stringify(normalized.replace(/^\s+|\s+$/g, (m) => (m.includes("\n") ? "" : " "))));
      }
      textBuf = "";
    };

    while (i < n) {
      if (input[i] === "<" && input[i + 1] === "/") {
        flushText();
        i += 2;
        while (i < n && input[i] !== ">") i++;
        if (input[i] === ">") i++;
        break;
      }
      if (input[i] === "<" && isJsxStart(i)) {
        flushText();
        children.push(parseJsxElement());
        continue;
      }
      if (input[i] === "{") {
        flushText();
        i++;
        const expr = readBalancedBraces().slice(0, -1).trim();
        if (expr && !expr.startsWith("/*")) {
          children.push(expr);
        }
        continue;
      }
      textBuf += input[i++];
    }
    void closingTag;
    return children;
  }

  let out = "";
  while (i < n) {
    const ch = input[i];
    if (ch === "'" || ch === '"' || ch === "`") {
      out += skipString(ch);
      continue;
    }
    if (ch === "/" && input[i + 1] === "/") {
      while (i < n && input[i] !== "\n") out += input[i++];
      continue;
    }
    if (ch === "/" && input[i + 1] === "*") {
      out += "/*";
      i += 2;
      while (i < n && !(input[i] === "*" && input[i + 1] === "/")) {
        out += input[i++];
      }
      if (i < n) {
        out += "*/";
        i += 2;
      }
      continue;
    }
    if (ch === "<" && isJsxStart(i)) {
      out += parseJsxElement();
      continue;
    }
    out += ch;
    i++;
  }
  return out;
}

function extractHtmlBodyFragment(rawHtml: string): string {
  const bodyMatch = /<body[^>]*>([\s\S]*?)<\/body>/i.exec(rawHtml);
  if (bodyMatch) return bodyMatch[1].trim();
  return rawHtml
    .replace(/<!doctype[^>]*>/gi, "")
    .replace(/<\/?(?:html|head)[^>]*>/gi, "")
    .trim();
}

export function buildPreviewHtml(
  files: AppFile[],
  previewId?: string,
  visualEditMode = false,
  previewLocale?: string,
  publishedSlug?: string,
): string {
  const htmlFile = files.find((f) => f.path === "index.html");
  const cssFile = files.find((f) => f.path === "src/styles.css" || f.path === "styles.css");
  const pagesFile = files.find((f) => f.path === "src/micro/pages.ts");
  const appFile = files.find((f) => f.path === "src/App.tsx");

  const rawBody = htmlFile?.content
    ? extractHtmlBodyFragment(htmlFile.content) || '<div id="root"></div>'
    : '<div id="root"></div>';
  const css = cssFile?.content ?? "";
  const themeMeta = extractMicroThemeFromFiles(files);
  const resolvedLocale = (previewLocale || themeMeta.defaultLocale || "en").trim() || "en";
  const resolvedDir = resolvedLocale.toLowerCase().startsWith("ar") ? "rtl" : "ltr";
  const seoTitle = escapeHtmlAttr(themeMeta.siteTitle || "HEAV3NS-PRESS Site");
  const seoDesc = escapeHtmlAttr(themeMeta.subtitle || "Published on HEAV3NS-PRESS + HEAV3NS-MICRO");
  const pagesJs = pagesFile ? transpileTsxToJs(pagesFile.content) : "";
  const appJs = appFile ? transpileTsxToJs(appFile.content) : "";
  const combinedScript = [pagesJs, appJs]
    .filter(Boolean)
    .join("\n")
    .replace(/<\/script/gi, "<\\/script");
  const safeId = JSON.stringify(previewId ?? "");
  const safeLocale = JSON.stringify(resolvedLocale);

  const visualEditBridge = visualEditMode
    ? `
    (function() {
      var pid = ${safeId};
      var hovered = null;
      var badge = document.createElement("div");
      badge.style.cssText = "position:fixed;z-index:99999;pointer-events:none;background:#7c3aed;color:#fff;font:600 10px/1.2 monospace;padding:2px 6px;border-radius:4px;display:none;box-shadow:0 2px 6px rgba(0,0,0,0.2);";
      document.body.appendChild(badge);
      document.addEventListener("mouseover", function(e) {
        var el = e.target;
        if (!el || el === document.body || el === document.documentElement || el === badge) return;
        if (hovered) hovered.style.outline = "";
        hovered = el;
        el.style.outline = "2px solid #7c3aed";
        el.style.outlineOffset = "2px";
        var rect = el.getBoundingClientRect();
        badge.textContent = "<" + el.tagName.toLowerCase() + ">";
        badge.style.left = Math.max(4, rect.left) + "px";
        badge.style.top = Math.max(4, rect.top - 20) + "px";
        badge.style.display = "block";
      }, true);
      document.addEventListener("mouseout", function(e) {
        if (e.target && e.target.style) { e.target.style.outline = ""; }
        badge.style.display = "none";
      }, true);
      document.addEventListener("click", function(e) {
        var el = e.target;
        if (!el || el === document.body || el === document.documentElement || el === badge) return;
        e.preventDefault();
        e.stopPropagation();
        var tag = el.tagName.toLowerCase();
        var cls = typeof el.className === "string" ? el.className.trim() : "";
        var sel = el.id ? "#" + el.id : tag + (cls ? "." + cls.split(/\\s+/).slice(0, 2).join(".") : "");
        var txt = (el.innerText || el.textContent || "").trim().slice(0, 60);
        try {
          window.parent.postMessage({
            source: "galxai-preview",
            previewId: pid,
            type: "element-selected",
            target: { tag: tag, text: txt, classes: cls, selector: sel }
          }, "*");
        } catch (_) {}
      }, true);
    })();`
    : "";

  const siteSlugAttr = publishedSlug ? ` data-galxai-site-slug="${escapeHtmlAttr(publishedSlug)}"` : "";

  return `<!doctype html>
<html lang="${escapeHtmlAttr(resolvedLocale)}" dir="${resolvedDir}" data-galxai-preview-locale="${escapeHtmlAttr(resolvedLocale)}"${siteSlugAttr}>
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <title>${seoTitle}</title>
  <meta name="description" content="${seoDesc}" />
  <meta property="og:type" content="website" />
  <meta property="og:title" content="${seoTitle}" />
  <meta property="og:description" content="${seoDesc}" />
  <meta name="twitter:card" content="summary" />
  <style>
    ${PREVIEW_OFFLINE_CSS}
  </style>
  <style>
    ${css}
  </style>
</head>
<body class="min-h-screen bg-slate-50 text-slate-900 antialiased">
  ${rawBody}
  <script>
    window.__GALXAI_PREVIEW_LOCALE__ = ${safeLocale};
    (function() {
      var pid = ${safeId};
      function emit(level, message) {
        try {
          window.parent.postMessage({ source: "galxai-preview", previewId: pid, level: level, message: String(message) }, "*");
        } catch (_) {}
      }
      ["log", "warn", "error"].forEach(function(lvl) {
        var orig = console[lvl];
        console[lvl] = function() {
          var msg = Array.prototype.slice.call(arguments).map(function(a) {
            if (typeof a === "object") { try { return JSON.stringify(a); } catch (_) { return String(a); } }
            return String(a);
          }).join(" ");
          emit(lvl, msg);
          if (orig) orig.apply(console, arguments);
        };
      });
      window.addEventListener("error", function(ev) {
        emit("error", ev.message || "Uncaught runtime error");
      });
      window.addEventListener("unhandledrejection", function(ev) {
        emit("error", "Unhandled promise rejection: " + (ev.reason && ev.reason.message ? ev.reason.message : ev.reason));
      });
    })();

    // Lightweight React-compatible runtime for modern React + TypeScript CMS previews
    var __Fragment = Symbol("Fragment");
    var __hooks = [];
    var __hookIdx = 0;
    var __effects = [];
    var __effectIdx = 0;
    var __pendingEffects = [];
    var __rootRender = null;

    function useState(initial) {
      var idx = __hookIdx++;
      if (__hooks.length <= idx) {
        __hooks[idx] = typeof initial === "function" ? initial() : initial;
      }
      var setState = function(next) {
        __hooks[idx] = typeof next === "function" ? next(__hooks[idx]) : next;
        if (__rootRender) __rootRender();
      };
      return [__hooks[idx], setState];
    }

    function useRef(initial) {
      var idx = __hookIdx++;
      if (__hooks.length <= idx) {
        __hooks[idx] = { current: initial };
      }
      return __hooks[idx];
    }

    function useEffect(effect, deps) {
      var idx = __effectIdx++;
      var prev = __effects[idx];
      var changed = !prev || !deps || !prev.deps || deps.length !== prev.deps.length || deps.some(function(d, i) { return !Object.is(d, prev.deps[i]); });
      if (changed) {
        __pendingEffects.push({ idx: idx, effect: effect, deps: deps });
      }
    }

    function __flushEffects() {
      var list = __pendingEffects.slice();
      __pendingEffects = [];
      list.forEach(function(item) {
        var prev = __effects[item.idx];
        if (prev && typeof prev.cleanup === "function") {
          try { prev.cleanup(); } catch (_) {}
        }
        var cleanup = item.effect();
        __effects[item.idx] = { deps: item.deps, cleanup: typeof cleanup === "function" ? cleanup : null };
      });
    }

    function useMemo(factory) {
      return factory();
    }

    var React = { useState: useState, useEffect: useEffect, useMemo: useMemo, useRef: useRef, Fragment: __Fragment, createElement: __h };

    function __h(tag, props) {
      var children = Array.prototype.slice.call(arguments, 2);
      return { tag: tag, props: props || {}, children: children };
    }

    function __mountNode(vnode) {
      if (vnode === null || vnode === undefined || vnode === false || vnode === true) {
        return document.createTextNode("");
      }
      if (typeof vnode === "string" || typeof vnode === "number") {
        return document.createTextNode(String(vnode));
      }
      if (Array.isArray(vnode)) {
        var frag = document.createDocumentFragment();
        vnode.forEach(function(c) { frag.appendChild(__mountNode(c)); });
        return frag;
      }
      if (vnode.tag === __Fragment) {
        return __mountNode(vnode.children);
      }
      if (typeof vnode.tag === "function") {
        var compProps = Object.assign({}, vnode.props, { children: vnode.children });
        return __mountNode(vnode.tag(compProps));
      }
      var __tagLower = String(vnode.tag || "div").toLowerCase();
      if (__tagLower === "script" || __tagLower === "iframe" || __tagLower === "object" || __tagLower === "embed" || __tagLower === "base" || __tagLower === "meta") {
        return document.createComment("blocked-tag:" + __tagLower);
      }
      var el = document.createElement(vnode.tag);
      var props = vnode.props || {};
      Object.keys(props).forEach(function(k) {
        var v = props[k];
        if (k === "key" || k === "children" || k === "dangerouslySetInnerHTML" || v === undefined || v === null) return;
        if (k === "className") {
          el.className = String(v);
        } else if (k === "htmlFor") {
          el.setAttribute("for", String(v));
        } else if (k === "onChange" && (vnode.tag === "input" || vnode.tag === "textarea") && typeof v === "function") {
          el.addEventListener("input", v);
        } else if (k.slice(0, 2).toLowerCase() === "on") {
          if (typeof v === "function") {
            el.addEventListener(k.slice(2).toLowerCase(), v);
          }
        } else if (k === "value" && ("value" in el)) {
          el.value = String(v);
        } else if (typeof v === "boolean") {
          if (v) el.setAttribute(k, "");
        } else if (k === "style" && typeof v === "object") {
          Object.assign(el.style, v);
        } else {
          var __kl = k.toLowerCase();
          var __sv = String(v);
          if (__kl === "href" || __kl === "src" || __kl === "action" || __kl === "formaction" || __kl === "xlink:href") {
            var __norm = __sv.replace(/[\\u0000-\\u0020]+/g, "").toLowerCase();
            if (__norm.indexOf("javascript:") === 0 || __norm.indexOf("vbscript:") === 0 || __norm.indexOf("data:text/html") === 0 || __norm.indexOf("data:image/svg") === 0) {
              __sv = "#";
            }
          }
          el.setAttribute(k, __sv);
        }
      });
      (vnode.children || []).forEach(function(c) {
        el.appendChild(__mountNode(c));
      });
      if (vnode.tag === "select" && props.value !== undefined && props.value !== null) {
        el.value = String(props.value);
      }
      return el;
    }

    try {
      ${combinedScript}
      if (typeof App === "function") {
        var __mountTarget = document.getElementById("root") || document.getElementById("app") || document.body;
        __rootRender = function() {
          var __activeEl = document.activeElement;
          var __focusTag = __activeEl && __activeEl.tagName ? __activeEl.tagName.toLowerCase() : "";
          var __focusAria = __activeEl && __activeEl.getAttribute ? __activeEl.getAttribute("aria-label") : null;
          var __focusId = __activeEl && __activeEl.getAttribute ? __activeEl.getAttribute("id") : null;
          var __focusPlaceholder = __activeEl && __activeEl.getAttribute ? __activeEl.getAttribute("placeholder") : null;
          var __focusType = __activeEl && __activeEl.getAttribute ? __activeEl.getAttribute("type") : null;
          var __selStart = __activeEl && typeof __activeEl.selectionStart === "number" ? __activeEl.selectionStart : null;
          var __selEnd = __activeEl && typeof __activeEl.selectionEnd === "number" ? __activeEl.selectionEnd : null;
          __hookIdx = 0;
          __effectIdx = 0;
          var tree = App();
          __mountTarget.innerHTML = "";
          __mountTarget.appendChild(__mountNode(tree));
          if (__focusTag === "input" || __focusTag === "textarea" || __focusTag === "select") {
            var __restore = null;
            if (__focusId) {
              __restore = __mountTarget.querySelector(__focusTag + '[id="' + __focusId.replace(/"/g, '\\"') + '"]');
            }
            if (!__restore && __focusAria) {
              __restore = __mountTarget.querySelector(__focusTag + '[aria-label="' + __focusAria.replace(/"/g, '\\"') + '"]');
            }
            if (!__restore && __focusPlaceholder) {
              var __sel = __focusTag + (__focusType ? '[type="' + __focusType.replace(/"/g, '\\"') + '"]' : '') + '[placeholder="' + __focusPlaceholder.replace(/"/g, '\\"') + '"]';
              __restore = __mountTarget.querySelector(__sel);
            }
            if (__restore) {
              __restore.focus();
              if (__selStart !== null && typeof __restore.setSelectionRange === "function") {
                try { __restore.setSelectionRange(__selStart, __selEnd !== null ? __selEnd : __selStart); } catch (_) {}
              }
            }
          }
          __flushEffects();
        };
        __rootRender();
      } else if (typeof MICRO_THEME !== "undefined" && typeof CMS_PAGES !== "undefined" && Array.isArray(CMS_PAGES)) {
        var __esc = function(s) {
          return String(s || "").replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
        };
        var __t = MICRO_THEME || {};
        var __accents = { indigo: "#4f46e5", emerald: "#047857", rose: "#be123c", amber: "#b45309", violet: "#6d28d9" };
        var __acKey = Object.keys(__accents).find(function(k) { return String(__t.accentClass || "").indexOf(k) !== -1; }) || "indigo";
        var __ac = __accents[__acKey];
        var __dark = __t.surface === "dark";
        var __paper = __t.surface === "paper";
        var __bg = __dark ? "#080c14" : (__paper ? "#fbf9f5" : "#f8fafc");
        var __card = __dark ? "#101726" : "#ffffff";
        var __fg = __dark ? "#f1f5f9" : "#0f172a";
        var __muted = __dark ? "#94a3b8" : "#475569";
        var __bd = __dark ? "rgba(148,163,184,0.2)" : "rgba(15,23,42,0.12)";
        var __rad = __t.radius === "sharp" ? "4px" : (__t.radius === "pill" ? "22px" : "14px");
        var __font = __t.font === "serif" ? "Georgia,serif" : (__t.font === "mono" ? "ui-monospace,monospace" : "system-ui,-apple-system,sans-serif");
        var __layout = __t.layout || "showcase";
        var __pad = __t.density === "compact" ? "14px" : (__t.density === "airy" ? "26px" : "18px");
        var __maxW = __layout === "editorial" ? "740px" : "1040px";
        var __publicPages = CMS_PAGES.filter(function(p) { return p.nav_placement !== "hidden"; });
        var __headerCandidates = __publicPages.filter(function(p) { return p.nav_placement === "header"; }).concat(
          __publicPages.filter(function(p) { return !p.nav_placement || p.nav_placement === "auto"; })
        );
        var __primary = __headerCandidates.length <= 5 ? __headerCandidates : __headerCandidates.slice(0, 4);
        var __overflow = __headerCandidates.length <= 5 ? [] : __headerCandidates.slice(4);
        var __nav = __primary.map(function(p) {
          return '<a href="#page-' + __esc(p.slug) + '" style="color:' + __muted + ';text-decoration:none;font-size:12px;font-weight:500;padding:4px 8px;border-radius:6px;white-space:nowrap;">' + __esc(p.title) + '</a>';
        }).join("") + (__overflow.length > 0
          ? '<details style="position:relative;display:inline-block;"><summary style="list-style:none;cursor:pointer;font-size:12px;font-weight:500;padding:4px 8px;border:1px solid ' + __bd + ';border-radius:6px;color:' + __fg + ';">More (' + __overflow.length + ') &#9662;</summary><div style="position:absolute;right:0;top:calc(100% + 6px);min-width:190px;padding:6px;border:1px solid ' + __bd + ';background:' + __card + ';border-radius:' + __rad + ';box-shadow:0 10px 25px rgba(0,0,0,0.16);z-index:30;display:flex;flex-direction:column;gap:3px;">' + __overflow.map(function(p) { return '<a href="#page-' + __esc(p.slug) + '" style="color:' + __fg + ';text-decoration:none;font-size:12px;padding:5px 8px;border-radius:6px;">' + __esc(p.title) + '</a>'; }).join("") + '</div></details>'
          : '');
        var __footerGroups = Object.create(null);
        __publicPages.forEach(function(p) {
          var grp = (p.nav_group && String(p.nav_group).trim()) || (p.nav_placement === "footer" ? "Directory" : "Pages");
          if (!__footerGroups[grp]) __footerGroups[grp] = [];
          __footerGroups[grp].push(p);
        });
        var __footerCols = Object.keys(__footerGroups).slice(0, 3).map(function(grp) {
          return '<div><div style="font-size:10px;font-weight:700;text-transform:uppercase;letter-spacing:0.06em;margin-bottom:6px;color:' + __fg + ';">' + __esc(grp) + '</div><div style="display:flex;flex-direction:column;gap:4px;">' + __footerGroups[grp].map(function(p) { return '<a href="#page-' + __esc(p.slug) + '" style="color:' + __muted + ';text-decoration:none;font-size:12px;">' + __esc(p.title) + '</a>'; }).join("") + '</div></div>';
        }).join("");
        var __cardsHtml = __publicPages.map(function(p, idx) {
          var __body = (p.body || []).map(function(b) { return '<p style="margin:6px 0 0;color:' + __muted + ';font-size:14px;line-height:1.55;">' + __esc(b) + '</p>'; }).join("");
          var __secs = (p.sections || []).map(function(s) {
            var __h = s.heading ? '<div style="font-weight:600;font-size:13px;margin:12px 0 6px;">' + __esc(s.heading) + '</div>' : '';
            if (s.type === "cta") {
              return __h + (s.subtext ? '<p style="margin:0 0 8px;color:' + __muted + ';font-size:12px;">' + __esc(s.subtext) + '</p>' : '') + '<span style="display:inline-block;padding:6px 14px;border-radius:999px;background:' + __ac + ';color:#fff;font-size:12px;font-weight:600;">' + __esc(s.buttonLabel || "Get Started") + '</span>';
            }
            if (s.type === "stats" && Array.isArray(s.items)) {
              return __h + '<div style="display:grid;grid-template-columns:repeat(auto-fit,minmax(100px,1fr));gap:8px;">' + s.items.map(function(it) {
                return '<div style="border:1px solid ' + __bd + ';border-radius:8px;padding:8px 10px;"><div style="font-weight:700;font-size:16px;color:' + __ac + ';">' + __esc(it.value) + '</div><div style="font-size:11px;color:' + __muted + ';">' + __esc(it.label) + '</div></div>';
              }).join("") + '</div>';
            }
            if (s.type === "cards" && Array.isArray(s.items)) {
              return __h + '<div style="display:grid;gap:8px;">' + s.items.map(function(it) {
                return '<div style="border:1px solid ' + __bd + ';border-radius:8px;padding:9px 11px;"><div style="display:flex;justify-content:space-between;gap:8px;font-size:13px;"><strong>' + __esc(it.title) + '</strong>' + (it.tag ? '<span style="font-size:11px;font-weight:600;color:' + __ac + ';">' + __esc(it.tag) + '</span>' : '') + '</div>' + (it.description ? '<p style="margin:4px 0 0;font-size:12px;color:' + __muted + ';">' + __esc(it.description) + '</p>' : '') + '</div>';
              }).join("") + '</div>';
            }
            if (s.type === "faq" && Array.isArray(s.items)) {
              return __h + '<div style="display:flex;flex-direction:column;gap:6px;">' + s.items.map(function(it) {
                return '<details style="border:1px solid ' + __bd + ';border-radius:8px;padding:7px 10px;font-size:12px;"><summary style="cursor:pointer;font-weight:600;">' + __esc(it.question) + '</summary><p style="margin:6px 0 0;color:' + __muted + ';">' + __esc(it.answer) + '</p></details>';
              }).join("") + '</div>';
            }
            return __h;
          }).join("");
          var __spanStyle = (__layout === "showcase" && idx === 0 && __publicPages.length > 1) ? "grid-column:1/-1;" : "";
          return '<article id="page-' + __esc(p.slug) + '" style="' + __spanStyle + 'padding:' + __pad + ';border:1px solid ' + __bd + ';background:' + __card + ';border-radius:' + __rad + ';"><span style="font-size:10px;font-weight:700;text-transform:uppercase;color:' + __ac + ';">' + __esc(p.badge) + '</span><h2 style="margin:4px 0;font-size:18px;">' + __esc(p.title) + '</h2><p style="margin:0 0 8px;color:' + __ac + ';font-size:13px;font-weight:500;">' + __esc(p.summary) + '</p>' + __body + __secs + '</article>';
        }).join("");
        var __cols = __layout === "editorial" ? "1fr" : "repeat(auto-fit,minmax(250px,1fr))";
        var __mainBody = __layout === "docs"
          ? '<div style="display:grid;grid-template-columns:180px minmax(0,1fr);gap:14px;align-items:start;"><aside style="padding:12px;border:1px solid ' + __bd + ';background:' + __card + ';border-radius:' + __rad + ';font-size:12px;"><div style="font-weight:700;font-size:10px;text-transform:uppercase;color:' + __muted + ';margin-bottom:6px;">Pages</div><div style="display:flex;flex-direction:column;gap:4px;">' + __publicPages.map(function(p) { return '<a href="#page-' + __esc(p.slug) + '" style="color:' + __fg + ';text-decoration:none;">' + __esc(p.title) + '</a>'; }).join("") + '</div></aside><div style="display:grid;grid-template-columns:1fr;gap:14px;">' + __cardsHtml + '</div></div>'
          : '<div style="display:grid;grid-template-columns:' + __cols + ';gap:14px;">' + __cardsHtml + '</div>';
        document.body.style.cssText = "margin:0;padding:24px;background:" + __bg + ";color:" + __fg + ";font-family:" + __font + ";";
        document.body.innerHTML = '<div style="max-width:' + __maxW + ';margin:0 auto;"><header style="padding:' + __pad + ';border:1px solid ' + __bd + ';background:' + __card + ';border-radius:' + __rad + ';margin-bottom:16px;"><div style="display:flex;flex-wrap:wrap;justify-content:space-between;align-items:center;gap:8px;margin-bottom:8px;"><span style="font-size:11px;font-weight:600;color:' + __ac + ';text-transform:uppercase;">' + __esc(__layout) + ' · HEAV3NS-PRESS</span><nav aria-label="Site navigation" style="display:flex;flex-wrap:wrap;align-items:center;gap:4px;">' + __nav + '</nav></div><h1 style="margin:0 0 6px;font-size:26px;">' + __esc(__t.siteTitle) + '</h1><p style="margin:0;color:' + __muted + ';font-size:14px;">' + __esc(__t.subtitle) + '</p></header>' + __mainBody + '<footer style="margin-top:24px;padding:' + __pad + ';border-top:1px solid ' + __bd + ';display:grid;grid-template-columns:repeat(auto-fit,minmax(140px,1fr));gap:16px;"><div><div style="font-weight:600;font-size:13px;">' + __esc(__t.siteTitle) + '</div><p style="margin:4px 0 0;font-size:11px;color:' + __muted + ';">Core: HEAV3NS-PRESS · HEAV3NS-MICRO</p></div>' + __footerCols + '<div><div style="font-size:10px;font-weight:700;text-transform:uppercase;letter-spacing:0.06em;margin-bottom:6px;color:' + __fg + ';">Syndication</div><div style="display:flex;flex-direction:column;gap:4px;font-size:11px;color:' + __muted + ';font-family:monospace;"><span>/atom.xml</span><span>/rss.xml</span><span>/sitemap.xml</span></div></div></footer></div>';
      }
    } catch (err) {
      try {
        window.parent.postMessage({ source: "galxai-preview", previewId: ${safeId}, level: "error", message: err && err.message ? err.message : String(err) }, "*");
      } catch (_) {}
      var __errDiv = document.createElement('div'); __errDiv.style.cssText = 'padding:24px;font-family:monospace;color:#b91c1c;'; __errDiv.textContent = 'Preview Error: ' + (err && err.message ? err.message : String(err)); document.body.replaceChildren(__errDiv);
    }
    ${visualEditBridge}
  </script>
</body>
</html>`;
}
