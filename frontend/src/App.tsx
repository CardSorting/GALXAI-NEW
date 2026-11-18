// [LAYER: UI]
import { useEffect } from "react";
import { Menu, Search } from "lucide-react";
import {
  BrowserRouter,
  Link,
  Navigate,
  Route,
  Routes,
  useLocation,
  useNavigate,
  useParams,
} from "react-router-dom";
import { AppSidebar } from "@/components/AppSidebar";
import { HomeView } from "@/components/HomeView";
import { LandingView } from "@/components/LandingView";
import { LedgerCacheView } from "@/components/LedgerCacheView";
import { SettingsView } from "@/components/SettingsView";
import { ShardsPoolsView } from "@/components/ShardsPoolsView";
import { Button } from "@/components/ui/Button";
import { CommandPalette } from "@/components/ui/CommandPalette";
import { Dialog } from "@/components/ui/Dialog";
import { ToastProvider, useToast } from "@/components/ui/Toast";
import { CmsAdminPanel } from "@/components/workspace/CmsAdminPanel";
import { CmsAnalyticsPage } from "@/components/workspace/CmsAnalyticsPage";
import { CmsChatInbox } from "@/components/workspace/CmsChatInbox";
import { ThemeMarketplaceRoutes } from "@/components/marketplace/ThemeMarketplaceRoutes";
import { WorkspaceView } from "@/components/WorkspaceView";
import {
  DEFAULT_SETTINGS,
  useGalxaiWorkspace,
} from "@/hooks/useGalxaiWorkspace";
import { APP_ROUTES, sectionToPath } from "@/lib/routes";
import type {
  PoolRegistrationRequest,
  ShardRegistrationRequest,
} from "@/types/galxai";

function WorkspaceRoute({
  ws,
  onSelectApp,
}: {
  ws: ReturnType<typeof useGalxaiWorkspace>;
  onSelectApp: (id: string) => void;
}) {
  const { appId } = useParams<{ appId?: string }>();

  useEffect(() => {
    if (appId && appId !== ws.activeAppId) {
      ws.setActiveAppId(appId);
    }
  }, [appId, ws]);

  if (!appId && ws.activeAppId) {
    return (
      <Navigate
        to={sectionToPath("workspace", ws.activeAppId)}
        replace
      />
    );
  }

  const resolvedApp =
    ws.apps.find((a) => a.id === (appId ?? ws.activeAppId)) ?? null;

  return (
    <WorkspaceView
      app={resolvedApp}
      apps={ws.apps}
      pools={ws.pools}
      onIterate={ws.handleIterateApp}
      onUpdateRouting={ws.handleUpdateRouting}
      onSelectVersion={ws.handleSelectVersion}
      onToggleBookmarkVersion={ws.handleToggleBookmarkVersion}
      onUpdateFile={ws.handleUpdateFile}
      onUpdateKnowledge={ws.handleUpdateKnowledge}
      onPublishApp={ws.handlePublishApp}
      onUnpublishApp={ws.handleUnpublishApp}
      onRenameApp={ws.handleRenameApp}
      onDuplicateApp={ws.handleDuplicateApp}
      onDeleteApp={(id) => ws.setPendingDeleteAppId(id)}
      onSelectApp={onSelectApp}
      onGoHome={() => ws.setActiveSection("home")}
      microSyncStatus={ws.microSyncStatus}
    />
  );
}

function NotFoundRoute() {
  return (
    <div className="flex h-full items-center justify-center p-6">
      <div className="max-w-md rounded-2xl border border-border bg-card p-6 text-center space-y-4">
        <div className="font-mono text-xs font-semibold text-primary">404</div>
        <h1 className="text-lg font-semibold tracking-tight">Page not found</h1>
        <p className="text-xs text-muted-foreground">
          The requested GALXAI route does not exist. Return to the landing page
          or launch the App Studio.
        </p>
        <div className="flex items-center justify-center gap-2 pt-1">
          <Link
            to={APP_ROUTES.landing}
            className="inline-flex h-8 items-center rounded-lg border border-border bg-background px-3 text-xs font-medium text-foreground hover:bg-muted/60 transition-colors"
          >
            Back to Home
          </Link>
          <Link
            to={APP_ROUTES.studio}
            className="inline-flex h-8 items-center rounded-lg bg-primary px-3 text-xs font-medium text-primary-foreground hover:opacity-90 transition-opacity"
          >
            Open App Studio
          </Link>
        </div>
      </div>
    </div>
  );
}

function AppShell() {
  const { toast } = useToast();
  const location = useLocation();
  const navigate = useNavigate();
  const ws = useGalxaiWorkspace();

  const pendingDeleteApp =
    ws.apps.find((a) => a.id === ws.pendingDeleteAppId) ?? null;

  const openAppInWorkspace = (id: string) => {
    ws.setActiveAppId(id);
    navigate(sectionToPath("workspace", id));
  };

  const isLanding = location.pathname === APP_ROUTES.landing;
  const mobileTitle = location.pathname.startsWith(APP_ROUTES.admin)
    ? "Admin & Catalog"
    : location.pathname.startsWith(APP_ROUTES.analytics)
      ? "Visitor Analytics"
      : location.pathname.startsWith(APP_ROUTES.inbox)
        ? "Live Messenger Inbox"
        : location.pathname.startsWith(APP_ROUTES.shards)
          ? "Shards & Pools"
          : location.pathname.startsWith(APP_ROUTES.ledger)
            ? "Ledger & Cache"
            : location.pathname.startsWith(APP_ROUTES.settings)
              ? "Settings"
              : location.pathname.startsWith(APP_ROUTES.themes)
                ? "Theme Marketplace"
                : location.pathname.startsWith(APP_ROUTES.studio)
                  ? "Apps & Studio"
                  : "CMS Editor";

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-background text-foreground">
      <a href="#main-content" className="skip-to-main">
        Skip to main content
      </a>
      {isLanding ? (
        <LandingView
          apps={ws.apps}
          shards={ws.shards}
          pools={ws.pools}
          cacheStats={ws.cacheStats}
          connectionStatus={ws.connectionStatus}
          theme={ws.resolvedTheme}
          onToggleTheme={ws.toggleResolvedTheme}
          onOpenCommandPalette={() => ws.setCommandOpen(true)}
          onOpenApp={openAppInWorkspace}
          onDeleteApp={(id) => ws.setPendingDeleteAppId(id)}
          onCreateApp={ws.handleCreateApp}
        />
      ) : (
        <>
          <AppSidebar
            activeSection={ws.activeSection}
            onNavigate={ws.setActiveSection}
            apps={ws.apps}
            activeAppId={ws.activeAppId}
            onSelectApp={openAppInWorkspace}
            onDeleteApp={(id) => ws.setPendingDeleteAppId(id)}
            collapsed={ws.sidebarCollapsed}
            onToggleCollapse={() => ws.setSidebarCollapsed((c) => !c)}
            mobileOpen={ws.mobileMenuOpen}
            onCloseMobile={() => ws.setMobileMenuOpen(false)}
            onOpenCommandPalette={() => ws.setCommandOpen(true)}
            connectionStatus={ws.connectionStatus}
            theme={ws.resolvedTheme}
            onToggleTheme={ws.toggleResolvedTheme}
          />

          <div className="flex flex-1 flex-col min-w-0 h-full overflow-hidden">
            {/* Mobile Top Navigation Bar (< md) */}
            <div className="flex md:hidden h-11 shrink-0 items-center justify-between border-b border-border bg-sidebar px-3">
              <button
                type="button"
                onClick={() => ws.setMobileMenuOpen(true)}
                aria-label="Open navigation menu"
                className="flex h-8 w-8 items-center justify-center rounded-lg text-foreground hover:bg-sidebar-accent cursor-pointer"
              >
                <Menu className="h-4 w-4" />
              </button>
              <span className="truncate text-xs font-semibold tracking-tight">
                {mobileTitle}
              </span>
              <button
                type="button"
                onClick={() => ws.setCommandOpen(true)}
                aria-label="Open command palette"
                className="flex h-8 w-8 items-center justify-center rounded-lg text-muted-foreground hover:bg-sidebar-accent hover:text-foreground cursor-pointer"
              >
                <Search className="h-4 w-4" />
              </button>
            </div>

            <main id="main-content" tabIndex={-1} className="flex-1 min-h-0 overflow-hidden focus:outline-none">
              <Routes>
                <Route
                  path={APP_ROUTES.studio}
                  element={
                    <HomeView
                      apps={ws.apps}
                      shards={ws.shards}
                      pools={ws.pools}
                      cacheStats={ws.cacheStats}
                      onCreateApp={ws.handleCreateApp}
                      onOpenApp={openAppInWorkspace}
                      onDuplicateApp={ws.handleDuplicateApp}
                      onDeleteApp={(id) => ws.setPendingDeleteAppId(id)}
                      onNavigate={ws.setActiveSection}
                    />
                  }
                />
                <Route
                  path={APP_ROUTES.themes}
                  element={
                    <ThemeMarketplaceRoutes
                      client={ws.client}
                      settings={ws.settings}
                      connectionStatus={ws.connectionStatus}
                      apps={ws.apps}
                      activeAppId={ws.activeAppId}
                      onSelectApp={openAppInWorkspace}
                      onApplyThemeToApp={ws.handleApplyThemeToApp}
                      onCreateAppFromTheme={ws.handleCreateAppFromTheme}
                      onRefreshWorkspace={ws.refreshAll}
                    />
                  }
                />
                <Route
                  path={`${APP_ROUTES.themes}/*`}
                  element={
                    <ThemeMarketplaceRoutes
                      client={ws.client}
                      settings={ws.settings}
                      connectionStatus={ws.connectionStatus}
                      apps={ws.apps}
                      activeAppId={ws.activeAppId}
                      onSelectApp={openAppInWorkspace}
                      onApplyThemeToApp={ws.handleApplyThemeToApp}
                      onCreateAppFromTheme={ws.handleCreateAppFromTheme}
                      onRefreshWorkspace={ws.refreshAll}
                    />
                  }
                />
                <Route
                  path={APP_ROUTES.workspace}
                  element={
                    <WorkspaceRoute ws={ws} onSelectApp={openAppInWorkspace} />
                  }
                />
                <Route
                  path={`${APP_ROUTES.workspace}/:appId`}
                  element={
                    <WorkspaceRoute ws={ws} onSelectApp={openAppInWorkspace} />
                  }
                />
                <Route
                  path={APP_ROUTES.shards}
                  element={
                    <ShardsPoolsView
                      shards={ws.shards}
                      pools={ws.pools}
                      connectionMode={ws.settings.connectionMode}
                      onRegisterShard={async (req: ShardRegistrationRequest) => {
                        await ws.client.registerShard(req);
                        await ws.refreshAll();
                      }}
                      onRegisterPool={async (req: PoolRegistrationRequest) => {
                        await ws.client.registerPool(req);
                        await ws.refreshAll();
                      }}
                    />
                  }
                />
                <Route
                  path={APP_ROUTES.ledger}
                  element={
                    <LedgerCacheView
                      cacheStats={ws.cacheStats}
                      usages={ws.usages}
                      casBlobs={ws.casBlobs}
                      onInvalidateCache={async () => {
                        await ws.client.invalidateCache();
                        await ws.refreshAll();
                      }}
                      onCompress={(text) => ws.client.compressPayload(text)}
                      onStoreCas={async (content) => {
                        const blob = await ws.client.storeCasBlob(content);
                        await ws.refreshAll();
                        return blob;
                      }}
                      onRefresh={ws.refreshAll}
                    />
                  }
                />
                <Route
                  path={`${APP_ROUTES.analytics}/:appId`}
                  element={<CmsAnalyticsPage apps={ws.apps} settings={ws.settings} />}
                />
                <Route
                  path={`${APP_ROUTES.admin}/:appId`}
                  element={<CmsAdminPanel apps={ws.apps} settings={ws.settings} />}
                />
                <Route
                  path={`${APP_ROUTES.inbox}/:appId`}
                  element={<CmsChatInbox apps={ws.apps} settings={ws.settings} />}
                />
                <Route
                  path={APP_ROUTES.settings}
                  element={
                    <SettingsView
                      settings={ws.settings}
                      onUpdateSettings={ws.updateSettings}
                      onResetSettings={() => ws.updateSettings(DEFAULT_SETTINGS)}
                      onTestConnection={async () => {
                        const res = await ws.client.checkConnection();
                        ws.setConnectionStatus(res.mode);
                        return res;
                      }}
                    />
                  }
                />
                <Route path="*" element={<NotFoundRoute />} />
              </Routes>
            </main>
          </div>
        </>
      )}

      <CommandPalette
        open={ws.commandOpen}
        onClose={() => ws.setCommandOpen(false)}
        apps={ws.apps}
        activeAppId={ws.activeAppId ?? ws.apps[0]?.id ?? null}
        theme={ws.resolvedTheme}
        onNavigate={ws.setActiveSection}
        onSelectApp={openAppInWorkspace}
        onNavigateRoute={(path) => navigate(path)}
        onOpenWorkspaceAction={(action) => {
          const targetId = ws.activeAppId ?? ws.apps[0]?.id;
          if (!targetId) return;
          openAppInWorkspace(targetId);
          window.setTimeout(() => {
            window.dispatchEvent(
              new CustomEvent("galxai:workspace-action", {
                detail: { action },
              }),
            );
          }, 40);
        }}
        onToggleTheme={ws.toggleResolvedTheme}
        onRefreshFabric={() => {
          void ws.refreshAll();
          toast({ title: "Fabric telemetry refreshed", tone: "info" });
        }}
      />

      <Dialog
        open={Boolean(pendingDeleteApp)}
        onClose={() => ws.setPendingDeleteAppId(null)}
        title="Delete App?"
        description="This permanently removes the app, its generated files, and all version checkpoints from local storage."
        maxWidthClass="max-w-md"
      >
        <div className="space-y-4">
          <p className="text-xs text-foreground">
            Are you sure you want to delete{" "}
            <strong className="font-semibold">{pendingDeleteApp?.name}</strong>?
            This action cannot be undone.
          </p>
          <div className="flex justify-end gap-2">
            <Button
              variant="outline"
              onClick={() => ws.setPendingDeleteAppId(null)}
            >
              Cancel
            </Button>
            <Button
              variant="destructive"
              onClick={() => {
                if (pendingDeleteApp) {
                  ws.handleDeleteApp(pendingDeleteApp.id);
                }
                ws.setPendingDeleteAppId(null);
              }}
            >
              Delete App
            </Button>
          </div>
        </div>
      </Dialog>
    </div>
  );
}

export function App() {
  return (
    <ToastProvider>
      <BrowserRouter>
        <AppShell />
      </BrowserRouter>
    </ToastProvider>
  );
}

export default App;
