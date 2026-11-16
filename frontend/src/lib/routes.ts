// [LAYER: UI]
import type { NavSection } from "@/types/galxai";

export const APP_ROUTES = {
  landing: "/",
  studio: "/studio",
  workspace: "/workspace",
  admin: "/admin",
  analytics: "/analytics",
  inbox: "/inbox",
  shards: "/shards",
  ledger: "/ledger",
  settings: "/settings",
} as const;

export function sectionToPath(
  section: NavSection,
  appId?: string | null,
): string {
  switch (section) {
    case "landing":
      return APP_ROUTES.landing;
    case "home":
      return APP_ROUTES.studio;
    case "workspace":
      return appId ? `${APP_ROUTES.workspace}/${appId}` : APP_ROUTES.workspace;
    case "shards":
      return APP_ROUTES.shards;
    case "ledger":
      return APP_ROUTES.ledger;
    case "settings":
      return APP_ROUTES.settings;
  }
}

export function pathToSection(pathname: string): NavSection {
  if (pathname === "/" || pathname === "") return "landing";
  if (pathname.startsWith(APP_ROUTES.studio)) return "home";
  if (pathname.startsWith(APP_ROUTES.workspace)) return "workspace";
  if (pathname.startsWith(APP_ROUTES.shards)) return "shards";
  if (pathname.startsWith(APP_ROUTES.ledger)) return "ledger";
  if (pathname.startsWith(APP_ROUTES.settings)) return "settings";
  return "landing";
}

export function parseLegacyHashToPath(hash: string): string | null {
  const clean = hash.replace(/^#\/?/, "");
  if (!clean) return null;
  if (clean === "home") return APP_ROUTES.studio;
  if (clean === "shards") return APP_ROUTES.shards;
  if (clean === "ledger") return APP_ROUTES.ledger;
  if (clean === "settings") return APP_ROUTES.settings;
  if (clean.startsWith("workspace")) {
    const [, appId] = clean.split("/");
    return appId ? `${APP_ROUTES.workspace}/${appId}` : APP_ROUTES.workspace;
  }
  return null;
}

