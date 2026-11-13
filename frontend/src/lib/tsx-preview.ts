// [LAYER: UI]
import type { AppFile } from "@/types/galxai";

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
    // Strip generic type arguments on useState<...> / useMemo<...>
    .replace(/\b(useState|useMemo|useRef)<[^>]+>\(/g, "$1(")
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

    const flushText = () => {
      const normalized = textBuf.replace(/\s*\n\s*/g, " ");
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

export function buildPreviewHtml(
  files: AppFile[],
  previewId?: string,
  visualEditMode = false,
): string {
  const htmlFile = files.find((f) => f.path === "index.html");
  const cssFile = files.find((f) => f.path === "src/styles.css");
  const pagesFile = files.find((f) => f.path === "src/micro/pages.ts");
  const appFile = files.find((f) => f.path === "src/App.tsx");

  const rawBody = htmlFile?.content ?? '<div id="root"></div>';
  const css = cssFile?.content ?? "";
  const pagesJs = pagesFile ? transpileTsxToJs(pagesFile.content) : "";
  const appJs = appFile ? transpileTsxToJs(appFile.content) : "";
  const combinedScript = [pagesJs, appJs]
    .filter(Boolean)
    .join("\n")
    .replace(/<\/script/gi, "<\\/script");
  const safeId = JSON.stringify(previewId ?? "");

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

  return `<!doctype html>
<html lang="en">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <script src="https://cdn.tailwindcss.com"></script>
  <style>
    body { font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif; }
    ${css}
  </style>
</head>
<body class="min-h-screen bg-slate-50 text-slate-900 antialiased">
  ${rawBody}
  <script>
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

    function useMemo(factory) {
      return factory();
    }

    var React = { useState: useState, useMemo: useMemo, Fragment: __Fragment, createElement: __h };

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
      var el = document.createElement(vnode.tag);
      var props = vnode.props || {};
      Object.keys(props).forEach(function(k) {
        var v = props[k];
        if (k === "key" || k === "children" || v === undefined || v === null) return;
        if (k === "className") {
          el.className = String(v);
        } else if (k === "htmlFor") {
          el.setAttribute("for", String(v));
        } else if (k.slice(0, 2) === "on" && typeof v === "function") {
          el.addEventListener(k.slice(2).toLowerCase(), v);
        } else if (k === "value" && ("value" in el)) {
          el.value = String(v);
        } else if (typeof v === "boolean") {
          if (v) el.setAttribute(k, "");
        } else if (k === "style" && typeof v === "object") {
          Object.assign(el.style, v);
        } else {
          el.setAttribute(k, String(v));
        }
      });
      (vnode.children || []).forEach(function(c) {
        el.appendChild(__mountNode(c));
      });
      return el;
    }

    try {
      ${combinedScript}
      if (typeof App === "function") {
        var __mountTarget = document.getElementById("root") || document.getElementById("app") || document.body;
        __rootRender = function() {
          __hookIdx = 0;
          var tree = App();
          __mountTarget.innerHTML = "";
          __mountTarget.appendChild(__mountNode(tree));
        };
        __rootRender();
      }
    } catch (err) {
      try {
        window.parent.postMessage({ source: "galxai-preview", previewId: ${safeId}, level: "error", message: err && err.message ? err.message : String(err) }, "*");
      } catch (_) {}
      document.body.innerHTML = '<div style="padding:24px;font-family:monospace;color:#b91c1c;">Preview Error: ' + (err && err.message ? err.message : String(err)) + '</div>';
    }
    ${visualEditBridge}
  </script>
</body>
</html>`;
}
