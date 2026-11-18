// [LAYER: UI]
import { useEffect, useState } from "react";
import { useLocation } from "react-router-dom";
import type { CmsThemeManifest } from "@/lib/cms-theme-catalog";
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
  activeAppId,
  onSelectApp,
  onApplyThemeToApp,
  onCreateAppFromTheme,
  onRefreshWorkspace,
}: {
  client: GalxaiClient;
  settings: AppSettings;
  connectionStatus: "live" | "simulation";
  apps: BuilderApp[];
  activeAppId: string | null;
  onSelectApp: (appId: string) => void;
  onApplyThemeToApp: (
    appId: string,
    theme: CmsThemeManifest,
    seedMissing?: boolean,
  ) => Promise<boolean>;
  onCreateAppFromTheme: (theme: CmsThemeManifest) => Promise<BuilderApp>;
  onRefreshWorkspace: () => Promise<void>;
}) {
  const location = useLocation();
  const match = parseThemeRoute(location.pathname, location.search);
  const [targetAppId, setTargetAppId] = useState<string>(activeAppId ?? apps[0]?.id ?? "");

  useEffect(() => {
    if (activeAppId && apps.some((a) => a.id === activeAppId)) {
      setTargetAppId(activeAppId);
    } else if (!apps.some((a) => a.id === targetAppId)) {
      setTargetAppId(apps[0]?.id ?? "");
    }
  }, [activeAppId, apps, targetAppId]);

  if (!match || match.kind === "directory") {
    return (
      <div className="h-full min-h-0 overflow-y-auto">
        <ThemesMarketplacePage
          client={client}
          apps={apps}
          selectedAppId={targetAppId}
          onSelectTargetAppId={setTargetAppId}
          onOpenInStudio={onSelectApp}
          onApplyThemeToApp={onApplyThemeToApp}
          onCreateAppFromTheme={onCreateAppFromTheme}
        />
      </div>
    );
  }
  if (match.kind === "collections") {
    return (
      <div className="h-full min-h-0 overflow-y-auto">
        <ThemeCollectionsPage
          collectionId={match.collectionId}
          client={client}
          apps={apps}
          selectedAppId={targetAppId}
          onSelectTargetAppId={setTargetAppId}
          onOpenInStudio={onSelectApp}
          onApplyThemeToApp={onApplyThemeToApp}
          onCreateAppFromTheme={onCreateAppFromTheme}
        />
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
        appId={match.appId || targetAppId}
        lang={match.lang}
        client={client}
        apps={apps}
        connectionStatus={connectionStatus}
        baseUrl={settings.apiBaseUrl}
        onOpenInStudio={onSelectApp}
        onApplyThemeToApp={onApplyThemeToApp}
        onCreateAppFromTheme={onCreateAppFromTheme}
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
        selectedAppId={targetAppId}
        onSelectTargetAppId={setTargetAppId}
        onSelectApp={onSelectApp}
        onApplyThemeToApp={onApplyThemeToApp}
        onCreateAppFromTheme={onCreateAppFromTheme}
        onRefreshWorkspace={onRefreshWorkspace}
      />
    </div>
  );
}
