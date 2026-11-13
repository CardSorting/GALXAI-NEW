// [LAYER: UI]
import type { AppSettings, BuilderApp } from "@/types/galxai";

export const SETTINGS_KEY = "galxai_frontend_settings";
export const APPS_KEY = "galxai_frontend_apps";
export const ACTIVE_APP_KEY = "galxai_frontend_active_app";
export const SIDEBAR_KEY = "galxai_frontend_sidebar_collapsed";

export const DEFAULT_SETTINGS: AppSettings = {
  apiBaseUrl: "",
  bearerToken: "tok_tenant_a_secret",
  tenantId: "tenant_A",
  connectionMode: "auto",
  theme: "light",
};

export function loadInitialSettings(): AppSettings {
  try {
    const raw = localStorage.getItem(SETTINGS_KEY);
    if (raw) return { ...DEFAULT_SETTINGS, ...JSON.parse(raw) };
  } catch {
    // ignore storage errors
  }
  return DEFAULT_SETTINGS;
}

export function loadInitialApps(): BuilderApp[] {
  try {
    const raw = localStorage.getItem(APPS_KEY);
    if (raw) {
      const parsed = JSON.parse(raw);
      if (Array.isArray(parsed)) {
        return (parsed as BuilderApp[]).map((app) => {
          if (app.status !== "Streaming" && app.status !== "Queued") return app;
          return {
            ...app,
            status: "Failed",
            messages: app.messages.map((m) =>
              m.status === "Streaming" || m.status === "Queued"
                ? {
                    ...m,
                    status: "Failed",
                    content:
                      m.content ||
                      "Run interrupted by page reload. Click Retry to run again.",
                  }
                : m,
            ),
          };
        });
      }
    }
  } catch {
    // ignore storage errors
  }
  return [];
}

export function loadInitialActiveAppId(): string | null {
  try {
    return localStorage.getItem(ACTIVE_APP_KEY);
  } catch {
    return null;
  }
}

