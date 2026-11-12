// [LAYER: UI]
import { Menu, Search } from "lucide-react";
import { AppSidebar } from "@/components/AppSidebar";
import { HomeView } from "@/components/HomeView";
import { LedgerCacheView } from "@/components/LedgerCacheView";
import { SettingsView } from "@/components/SettingsView";
import { ShardsPoolsView } from "@/components/ShardsPoolsView";
import { Button } from "@/components/ui/Button";
import { CommandPalette } from "@/components/ui/CommandPalette";
import { Dialog } from "@/components/ui/Dialog";
import { ToastProvider, useToast } from "@/components/ui/Toast";
import { WorkspaceView } from "@/components/WorkspaceView";
import {
  DEFAULT_SETTINGS,
  useGalxaiWorkspace,
} from "@/hooks/useGalxaiWorkspace";
import type {
  PoolRegistrationRequest,
  ShardRegistrationRequest,
} from "@/types/galxai";

function AppShell() {
  const { toast } = useToast();
  const ws = useGalxaiWorkspace();

  const activeApp = ws.apps.find((a) => a.id === ws.activeAppId) ?? null;
  const pendingDeleteApp =
    ws.apps.find((a) => a.id === ws.pendingDeleteAppId) ?? null;

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-background text-foreground">
      <AppSidebar
        activeSection={ws.activeSection}
        onNavigate={ws.setActiveSection}
        apps={ws.apps}
        activeAppId={ws.activeAppId}
        onSelectApp={(id) => {
          ws.setActiveAppId(id);
          ws.setActiveSection("workspace");
        }}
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
          <span className="text-xs font-semibold tracking-tight">
            GALXAI App Studio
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

        <main className="flex-1 min-h-0 overflow-hidden">
          {ws.activeSection === "home" && (
            <HomeView
              apps={ws.apps}
              shards={ws.shards}
              pools={ws.pools}
              cacheStats={ws.cacheStats}
              onCreateApp={ws.handleCreateApp}
              onOpenApp={(id) => {
                ws.setActiveAppId(id);
                ws.setActiveSection("workspace");
              }}
              onDuplicateApp={ws.handleDuplicateApp}
              onDeleteApp={(id) => ws.setPendingDeleteAppId(id)}
              onNavigate={ws.setActiveSection}
            />
          )}

          {ws.activeSection === "workspace" && (
            <WorkspaceView
              app={activeApp}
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
              onSelectApp={(id) => {
                ws.setActiveAppId(id);
                ws.setActiveSection("workspace");
              }}
              onGoHome={() => ws.setActiveSection("home")}
            />
          )}

          {ws.activeSection === "shards" && (
            <ShardsPoolsView
              shards={ws.shards}
              pools={ws.pools}
              onRegisterShard={async (req: ShardRegistrationRequest) => {
                await ws.client.registerShard(req);
                await ws.refreshAll();
              }}
              onRegisterPool={async (req: PoolRegistrationRequest) => {
                await ws.client.registerPool(req);
                await ws.refreshAll();
              }}
            />
          )}

          {ws.activeSection === "ledger" && (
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
          )}

          {ws.activeSection === "settings" && (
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
          )}
        </main>
      </div>

      <CommandPalette
        open={ws.commandOpen}
        onClose={() => ws.setCommandOpen(false)}
        apps={ws.apps}
        theme={ws.resolvedTheme}
        onNavigate={ws.setActiveSection}
        onSelectApp={(id) => {
          ws.setActiveAppId(id);
          ws.setActiveSection("workspace");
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
      <AppShell />
    </ToastProvider>
  );
}

export default App;
