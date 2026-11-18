// [LAYER: UI]
import { useLocation } from "react-router-dom";
import type { GalxaiClient } from "@/lib/galxai-client";
import { parseThemeRoute } from "@/lib/routes";
import type { AppSettings, BuilderApp } from "@/types/galxai";
import { ThemeCollectionsPage } from "./ThemeCollectionsPage";
import { ThemeDetailPage } from "./ThemeDetailPage";
import { ThemeFullPreviewPage } from "./ThemeFullPreviewPage";
import { ThemesMarketplacePage } from "./ThemesMarketplacePage";

export function ThemeMarketplaceRoutes({
  client,
  settings,
  connectionStatus,
  apps,
  onSelectApp,
  onRefreshWorkspace,
}: {
  client: GalxaiClient;
  settings: AppSettings;
  connectionStatus: "live" | "simulation";
  apps: BuilderApp[];
  onSelectApp: (appId: string) => void;
  onRefreshWorkspace: () => Promise<void>;
}) {
  const location = useLocation();
  const match = parseThemeRoute(location.pathname, location.search);

  if (!match || match.kind === "directory") {
    return (
      <div className="h-full min-h-0 overflow-y-auto">
        <ThemesMarketplacePage client={client} />
      </div>
    );
  }
  if (match.kind === "collections") {
    return (
      <div className="h-full min-h-0 overflow-y-auto">
        <ThemeCollectionsPage collectionId={match.collectionId} client={client} />
      </div>
    );
  }
  if (match.kind === "preview") {
    return (
      <ThemeFullPreviewPage
        themeId={match.themeId}
        initialPage={match.page}
        viewport={match.viewport}
        mode={match.mode}
        appId={match.appId}
        lang={match.lang}
        client={client}
        apps={apps}
        connectionStatus={connectionStatus}
        baseUrl={settings.apiBaseUrl}
      />
    );
  }
  return (
    <div className="h-full min-h-0 overflow-y-auto">
      <ThemeDetailPage
        themeId={match.themeId}
        activeTab={match.tab}
        client={client}
        tenantId={settings.tenantId}
        apps={apps}
        onSelectApp={onSelectApp}
        onRefreshWorkspace={onRefreshWorkspace}
      />
    </div>
  );
}
