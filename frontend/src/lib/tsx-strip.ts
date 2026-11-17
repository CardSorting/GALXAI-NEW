// [LAYER: UI]
//! Balanced TypeScript stripping and literal/comment masking helpers for `tsx-preview.ts`.

function skipBalancedParensOrBrackets(
  src: string,
  pos: number,
  openCh: string,
  closeCh: string,
): number {
  let depth = 1;
  let i = pos + 1;
  while (i < src.length && depth > 0) {
    if (src[i] === openCh) depth++;
    else if (src[i] === closeCh) depth--;
    i++;
  }
  return i;
}

function skipBalancedAngles(src: string, pos: number): number {
  let depth = 1;
  let i = pos + 1;
  while (i < src.length && depth > 0) {
    if (src[i] === "<") depth++;
    else if (src[i] === ">" && src[i - 1] !== "=") depth--;
    i++;
  }
  return depth === 0 ? i : -1;
}

function maskLiteralsAndComments(source: string): {
  masked: string;
  restore: (text: string) => string;
} {
  const masks: string[] = [];
  let tokenPrefix = "__GALX_M_";
  while (source.includes(tokenPrefix)) tokenPrefix += "X";
  const addMask = (raw: string) => {
    const id = masks.length;
    masks.push(raw);
    return `${tokenPrefix}${id}__`;
  };
  let i = 0;
  const n = source.length;
  const isRegexAllowed = (acc: string) => {
    const t = acc.replace(/[ \t\r\n]+$/, "");
    if (!t) return true;
    const ch = t[t.length - 1];
    if (ch === "<") return false;
    if ("(=,[!&|?:;{}+-*~^/%".includes(ch)) return true;
    return /\b(?:return|throw|case|else|do|yield|await|typeof|void|delete|in|instanceof|new)$/.test(t);
  };
  const scanSection = (inTemplateExpr: boolean): string => {
    let out = "";
    let tplBraceDepth = inTemplateExpr ? 1 : 0;
    while (i < n) {
      const ch = source[i];
      const next = source[i + 1];
      if (inTemplateExpr) {
        if (ch === "{") tplBraceDepth++;
        else if (ch === "}") {
          tplBraceDepth--;
          if (tplBraceDepth === 0) {
            i++;
            return out;
          }
        }
      }
      if (ch === "/" && next === "/") {
        i += 2;
        while (i < n && source[i] !== "\n") i++;
        continue;
      }
      if (ch === "/" && next === "*") {
        i += 2;
        while (i < n && !(source[i] === "*" && source[i + 1] === "/")) i++;
        i += 2;
        continue;
      }
      if (ch === "'" || ch === '"') {
        i++;
        let body = "";
        while (i < n && source[i] !== ch && source[i] !== "\n") {
          if (source[i] === "\\" && i + 1 < n) {
            body += source[i] + source[i + 1];
            i += 2;
            continue;
          }
          body += source[i++];
        }
        if (source[i] === ch) i++;
        out += `${ch}${addMask(body)}${ch}`;
        continue;
      }
      if (ch === "`") {
        i++;
        out += "`";
        let staticChunk = "";
        while (i < n && source[i] !== "`") {
          if (source[i] === "\\" && i + 1 < n) {
            staticChunk += source[i] + source[i + 1];
            i += 2;
            continue;
          }
          if (source[i] === "$" && source[i + 1] === "{") {
            out += `${addMask(staticChunk)}\${`;
            staticChunk = "";
            i += 2;
            out += `${scanSection(true)}}`;
            continue;
          }
          staticChunk += source[i++];
        }
        if (source[i] === "`") i++;
        out += `${addMask(staticChunk)}\``;
        continue;
      }
      if (ch === "/" && next !== ">" && isRegexAllowed(out)) {
        let j = i + 1;
        let inClass = false;
        let closed = false;
        while (j < n && source[j] !== "\n") {
          if (source[j] === "\\" && j + 1 < n) {
            j += 2;
            continue;
          }
          if (source[j] === "[") inClass = true;
          else if (source[j] === "]") inClass = false;
          else if (source[j] === "/" && !inClass) {
            closed = true;
            break;
          }
          j++;
        }
        if (closed) {
          let flagsEnd = j + 1;
          while (flagsEnd < n && /[dgimsuvy]/.test(source[flagsEnd])) flagsEnd++;
          const tail = source[flagsEnd] ?? "\n";
          if (/[\s;,)\]}\.?:]/.test(tail)) {
            const inner = source.slice(i + 1, j);
            const flags = source.slice(j + 1, flagsEnd);
            i = flagsEnd;
            out += `/${addMask(inner)}/${flags}`;
            continue;
          }
        }
      }
      out += ch;
      i++;
    }
    return out;
  };
  const masked = scanSection(false);
  const restoreRe = new RegExp(`${tokenPrefix}(\\d+)__`, "g");
  return {
    masked,
    restore: (text: string) => text.replace(restoreRe, (_, idx) => masks[Number(idx)] ?? ""),
  };
}

function stripTopLevelTypeDeclarations(source: string): string {
  const lines = source.split("\n");
  const out: string[] = [];
  let skipping: "interface" | "type" | null = null;
  let seenOpenBrace = false;
  let braceDepth = 0;

  for (const line of lines) {
    if (!skipping) {
      if (/^\s*(?:export\s+)?interface\s+\w+/.test(line)) {
        skipping = "interface";
        const opens = line.match(/\{/g)?.length ?? 0;
        const closes = line.match(/\}/g)?.length ?? 0;
        seenOpenBrace = opens > 0;
        braceDepth = opens - closes;
        if (seenOpenBrace && braceDepth <= 0) {
          skipping = null;
          seenOpenBrace = false;
        }
        continue;
      }
      if (/^\s*(?:export\s+)?type\s+\w+/.test(line)) {
        const afterName = line.replace(/^\s*(?:export\s+)?type\s+\w+\s*/, "");
        let rest = afterName;
        if (rest.startsWith("<")) {
          const endAngle = skipBalancedAngles(rest, 0);
          if (endAngle > 0) rest = rest.slice(endAngle).trimStart();
        }
        if (rest.startsWith("=")) {
          skipping = "type";
          const opens = line.match(/\{/g)?.length ?? 0;
          const closes = line.match(/\}/g)?.length ?? 0;
          braceDepth = opens - closes;
          if (braceDepth <= 0 && line.trimEnd().endsWith(";")) skipping = null;
          continue;
        }
      }
      out.push(line);
      continue;
    }

    const opens = line.match(/\{/g)?.length ?? 0;
    const closes = line.match(/\}/g)?.length ?? 0;
    if (opens > 0) seenOpenBrace = true;
    braceDepth += opens - closes;
    if (skipping === "interface" && seenOpenBrace && braceDepth <= 0) {
      skipping = null;
      seenOpenBrace = false;
    } else if (skipping === "type" && braceDepth <= 0 && line.trimEnd().endsWith(";")) {
      skipping = null;
    }
  }
  return out.join("\n");
}

function stripGenericHookCalls(source: string): string {
  const hooks = /\b(useState|useEffect|useMemo|useCallback|useRef|useReducer|createContext)\s*</g;
  let out = "";
  let pos = 0;
  for (const m of source.matchAll(hooks)) {
    const start = m.index ?? 0;
    if (start < pos) continue;
    const ltPos = start + m[0].length - 1;
    const afterAngle = skipBalancedAngles(source, ltPos);
    if (afterAngle > 0 && /^\s*\(/.test(source.slice(afterAngle))) {
      out += source.slice(pos, start) + m[1];
      pos = afterAngle;
    }
  }
  return out + source.slice(pos);
}

function scanTypeAnnotationEnd(source: string, start: number, stopAt: "assign" | "body"): number {
  let paren = 0;
  let bracket = 0;
  let brace = 0;
  let angle = 0;
  let i = start;
  while (i < source.length) {
    const ch = source[i];
    if (ch === "(") paren++;
    else if (ch === ")" && paren > 0) paren--;
    else if (ch === "[") bracket++;
    else if (ch === "]" && bracket > 0) bracket--;
    else if (ch === "<") angle++;
    else if (ch === ">" && source[i - 1] !== "=" && angle > 0) angle--;
    else if (ch === "{" && paren === 0 && bracket === 0 && brace === 0 && angle === 0 && stopAt === "body") {
      const endBrace = skipBalancedParensOrBrackets(source, i, "{", "}");
      if (!/^\s*(?:=>|\{)/.test(source.slice(endBrace))) return i;
      brace++;
    } else if (ch === "{") brace++;
    else if (ch === "}" && brace > 0) brace--;
    else if (paren === 0 && bracket === 0 && brace === 0 && angle === 0) {
      if (stopAt === "assign" && ch === "=" && source[i + 1] !== ">") return i;
      if (stopAt === "assign" && (ch === ";" || ch === "\n")) return -1;
      if (stopAt === "body" && ch === "=" && source[i + 1] === ">") return i;
      if (stopAt === "body" && (ch === ";" || ch === "\n")) return -1;
    }
    i++;
  }
  return -1;
}

function stripTypedVarDeclarations(source: string): string {
  const declRe = /\b(const|let|var)\s+(\w+)\s*:/g;
  let out = "";
  let pos = 0;
  for (const m of source.matchAll(declRe)) {
    const start = m.index ?? 0;
    if (start < pos) continue;
    const colonPos = start + m[0].length - 1;
    const assignPos = scanTypeAnnotationEnd(source, colonPos + 1, "assign");
    if (assignPos > 0) {
      out += source.slice(pos, start) + `${m[1]} ${m[2]} `;
      pos = assignPos;
    }
  }
  return out + source.slice(pos);
}

function splitTopLevelParams(params: string): string[] {
  const parts: string[] = [];
  let paren = 0;
  let bracket = 0;
  let brace = 0;
  let angle = 0;
  let start = 0;
  for (let i = 0; i < params.length; i++) {
    const ch = params[i];
    if (ch === "(") paren++;
    else if (ch === ")" && paren > 0) paren--;
    else if (ch === "[") bracket++;
    else if (ch === "]" && bracket > 0) bracket--;
    else if (ch === "{") brace++;
    else if (ch === "}" && brace > 0) brace--;
    else if (ch === "<") angle++;
    else if (ch === ">" && params[i - 1] !== "=" && angle > 0) angle--;
    else if (ch === "," && paren === 0 && bracket === 0 && brace === 0 && angle === 0) {
      parts.push(params.slice(start, i));
      start = i + 1;
    }
  }
  parts.push(params.slice(start));
  return parts;
}

function stripParamType(param: string): string {
  const trimmed = param.trim();
  if (!trimmed) return "";
  let paren = 0;
  let bracket = 0;
  let brace = 0;
  let colonIdx = -1;
  for (let i = 0; i < trimmed.length; i++) {
    const ch = trimmed[i];
    if (ch === "(") paren++;
    else if (ch === ")" && paren > 0) paren--;
    else if (ch === "[") bracket++;
    else if (ch === "]" && bracket > 0) bracket--;
    else if (ch === "{") brace++;
    else if (ch === "}" && brace > 0) brace--;
    else if (ch === "?" && paren === 0 && bracket === 0 && brace === 0) {
      if (trimmed[i + 1] !== ":") return trimmed;
    } else if (ch === ":" && paren === 0 && bracket === 0 && brace === 0) {
      colonIdx = i;
      break;
    }
  }
  if (colonIdx < 0) return trimmed;
  const namePart = trimmed.slice(0, colonIdx).replace(/\?\s*$/, "").trim();
  if (!/^(?:\.\.\.)?(?:[A-Za-z_$]\w*|\{[\s\S]*\}|\[[\s\S]*\])$/.test(namePart)) return trimmed;
  let p = 0;
  let b = 0;
  let c = 0;
  let a = 0;
  for (let i = colonIdx + 1; i < trimmed.length; i++) {
    const ch = trimmed[i];
    if (ch === "(") p++;
    else if (ch === ")" && p > 0) p--;
    else if (ch === "[") b++;
    else if (ch === "]" && b > 0) b--;
    else if (ch === "{") c++;
    else if (ch === "}" && c > 0) c--;
    else if (ch === "<") a++;
    else if (ch === ">" && trimmed[i - 1] !== "=" && a > 0) a--;
    else if (ch === "=" && trimmed[i + 1] !== ">" && p === 0 && b === 0 && c === 0 && a === 0) {
      return `${namePart} ${trimmed.slice(i).trimStart()}`;
    }
  }
  return namePart;
}

function stripFunctionAndArrowTypes(source: string): string {
  let out = "";
  let i = 0;
  while (i < source.length) {
    if (source[i] === "(") {
      const prefix = source.slice(Math.max(0, i - 24), i);
      if (!/\b(?:if|for|while|switch|catch|with)\s*$/.test(prefix)) {
        const closeEnd = skipBalancedParensOrBrackets(source, i, "(", ")");
        const closeIdx = closeEnd - 1;
        if (source[closeIdx] === ")") {
          let after = closeEnd;
          while (after < source.length && /[ \t]/.test(source[after])) after++;
          let bodyStart = -1;
          if (source[after] === ":") {
            bodyStart = scanTypeAnnotationEnd(source, after + 1, "body");
          } else if (source[after] === "{" || source.slice(after, after + 2) === "=>") {
            bodyStart = after;
          }
          if (bodyStart > 0) {
            const inner = source.slice(i + 1, closeIdx);
            const cleanedInner = inner.includes(":")
              ? splitTopLevelParams(inner).map(stripParamType).filter(Boolean).join(", ")
              : inner;
            out += `(${stripFunctionAndArrowTypes(cleanedInner)})`;
            if (source[after] === ":") out += " ";
            i = bodyStart;
            continue;
          }
        }
      }
    }
    out += source[i++];
  }
  return out;
}

export function stripTypeScriptSyntax(source: string): string {
  const { masked, restore } = maskLiteralsAndComments(source);
  let code = stripTopLevelTypeDeclarations(masked)
    .replace(/^\s*import\s+(?:type\s+)?[\s\S]*?from\s+["'][^"']+["'];?\s*$/gm, "")
    .replace(/^\s*import\s+["'][^"']+["'];?\s*$/gm, "")
    .replace(/\bexport\s+default\s+/g, "")
    .replace(/\bexport\s+(?=(?:const|let|var|function|async\s+function)\b)/g, "")
    .replace(/\s+\bas\s+const\b/g, "");

  code = stripGenericHookCalls(code);
  code = stripTypedVarDeclarations(code);
  code = stripFunctionAndArrowTypes(code);
  return restore(code);
}
