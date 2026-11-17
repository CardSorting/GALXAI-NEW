// [LAYER: UI]
import { loadInitialSettings } from "./workspace-storage.ts";

/**
 * Resolves a backend API/SSR route (such as `/v1/cms/sites/:slug/preview`) against the active
 * `apiBaseUrl` so built frontends and cross-origin local servers never hit React Router 404s.
 */
export function resolveBackendPath(path: string, apiBaseUrl?: string): string {
  const normalizedPath = path.startsWith("/") ? path : `/${path}`;
  const rawBase =
    apiBaseUrl !== undefined ? apiBaseUrl : loadInitialSettings().apiBaseUrl;
  const base = rawBase.trim().replace(/\/$/, "");
  return base ? `${base}${normalizedPath}` : normalizedPath;
}

/**
 * Resolves a fully-qualified origin URL for QR/NFC sharing payloads.
 */
export function resolveBackendOrigin(apiBaseUrl?: string): string {
  const rawBase =
    apiBaseUrl !== undefined ? apiBaseUrl : loadInitialSettings().apiBaseUrl;
  const base = rawBase.trim().replace(/\/$/, "");
  if (base) return base;
  if (typeof window !== "undefined" && window.location?.origin) {
    return window.location.origin;
  }
  return "https://heav3ns.dev";
}
