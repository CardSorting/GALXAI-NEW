// [LAYER: UI]
//! Security helpers for the sandboxed live preview iframe and postMessage bridge.

import type { SelectedElementTarget } from "@/types/galxai";

export const PREVIEW_IFRAME_SANDBOX = "allow-scripts allow-forms" as const;

export function escapeInlineScriptTag(js: string): string {
  return js.replace(/<\/(script)/gi, "<\\/$1").replace(/<!--/g, "<\\!--");
}

export function sanitizeExternalHttpUrl(raw: unknown): string {
  if (typeof raw !== "string") return "#";
  const trimmed = raw.trim();
  if (!trimmed) return "#";
  try {
    const parsed = new URL(trimmed);
    if (parsed.protocol === "http:" || parsed.protocol === "https:") {
      return parsed.toString();
    }
  } catch {
    // Reject relative/malformed or dangerous protocols
  }
  return "#";
}

export type ValidatedPreviewBridgeMessage =
  | { kind: "element"; target: SelectedElementTarget }
  | { kind: "console"; level: "log" | "warn" | "error"; message: string };

export function validatePreviewBridgeMessage(
  ev: { source: unknown; data: unknown },
  expectedWindow: unknown,
  expectedAppId: string,
): ValidatedPreviewBridgeMessage | null {
  if (!expectedWindow || ev.source !== expectedWindow || !expectedAppId) {
    return null;
  }
  const data = ev.data as Record<string, unknown> | null;
  if (
    !data ||
    typeof data !== "object" ||
    data.source !== "galxai-preview" ||
    typeof data.previewId !== "string" ||
    data.previewId !== expectedAppId
  ) {
    return null;
  }
  if (data.type === "element-selected") {
    const rawTarget = data.target as Record<string, unknown> | null;
    if (!rawTarget || typeof rawTarget !== "object") return null;
    return {
      kind: "element",
      target: {
        tag: String(rawTarget.tag ?? "div").slice(0, 48),
        text: String(rawTarget.text ?? "").slice(0, 240),
        classes: String(rawTarget.classes ?? "").slice(0, 240),
        selector: String(rawTarget.selector ?? "div").slice(0, 240),
      },
    };
  }
  const level =
    data.level === "error" || data.level === "warn" ? data.level : "log";
  return {
    kind: "console",
    level,
    message: String(data.message ?? "").slice(0, 2000),
  };
}
