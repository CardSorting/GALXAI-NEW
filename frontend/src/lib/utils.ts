// [LAYER: UI]
import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}

export function formatRelativeTime(isoDate: string): string {
  const diffMs = Date.now() - new Date(isoDate).getTime();
  const sec = Math.floor(diffMs / 1000);
  if (sec < 10) return "just now";
  if (sec < 60) return `${sec}s ago`;
  const min = Math.floor(sec / 60);
  if (min < 60) return `${min}m ago`;
  const hr = Math.floor(min / 60);
  if (hr < 24) return `${hr}h ago`;
  return `${Math.floor(hr / 24)}d ago`;
}

export async function sha256Hex(input: string): Promise<string> {
  const encoder = new TextEncoder();
  const data = encoder.encode(input);
  const hashBuffer = await crypto.subtle.digest("SHA-256", data);
  const hashArray = Array.from(new Uint8Array(hashBuffer));
  return hashArray.map((b) => b.toString(16).padStart(2, "0")).join("");
}

const TEXT_FILE_EXT = /\.(txt|md|json|csv|ts|tsx|js|jsx|html|css|yml|yaml|xml|svg)$/i;

function arrayBufferToBase64(buffer: ArrayBuffer): string {
  const bytes = new Uint8Array(buffer);
  let binary = "";
  const chunkSize = 0x8000;
  for (let i = 0; i < bytes.length; i += chunkSize) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunkSize));
  }
  return btoa(binary);
}

export async function readPromptAttachments(
  files: File[],
): Promise<
  Array<{
    id: string;
    name: string;
    kind: "image" | "file";
    sizeLabel: string;
    textPreview?: string;
    dataUrl?: string;
    mimeType?: string;
  }>
> {
  return Promise.all(
    files.map(async (f) => {
      const isImage = f.type.startsWith("image/");
      let textPreview: string | undefined;
      let dataUrl: string | undefined;
      const mimeType = f.type || undefined;

      if (isImage && f.size <= 512 * 1024) {
        try {
          const buf = await f.arrayBuffer();
          dataUrl = `data:${f.type || "image/png"};base64,${arrayBufferToBase64(buf)}`;
        } catch {
          // ignore unreadable image
        }
      } else if (
        !isImage &&
        (f.type.startsWith("text/") || TEXT_FILE_EXT.test(f.name)) &&
        f.size <= 256 * 1024
      ) {
        try {
          const raw = await f.text();
          textPreview = raw.slice(0, 4000);
        } catch {
          // ignore unreadable files
        }
      }
      return {
        id: `att_${Date.now()}_${Math.random().toString(36).slice(2, 6)}`,
        name: f.name,
        kind: isImage ? ("image" as const) : ("file" as const),
        sizeLabel: `${Math.max(1, Math.round(f.size / 1024))} KB`,
        textPreview,
        dataUrl,
        mimeType,
      };
    }),
  );
}

