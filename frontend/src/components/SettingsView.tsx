// [LAYER: UI]
import { useEffect, useState } from "react";
import { useLocation } from "react-router-dom";
import {
  AlertCircle,
  CheckCircle2,
  Keyboard,
  Monitor,
  Moon,
  RotateCcw,
  Sun,
} from "lucide-react";
import { PlatformAuthCard } from "@/components/PlatformAuthCard";
import { Button } from "@/components/ui/Button";
import { useToast } from "@/components/ui/Toast";
import { cn } from "@/lib/utils";
import type { AppSettings, ConnectionMode } from "@/types/galxai";

interface SettingsViewProps {
  settings: AppSettings;
  onUpdateSettings: (next: AppSettings) => void;
  onResetSettings: () => void;
  onTestConnection: () => Promise<{
    mode: "live" | "simulation";
    message: string;
  }>;
}

const SHORTCUTS = [
  { keys: "⌘ K / Ctrl K", desc: "Open Command Palette (jump to apps, views, actions)" },
  { keys: "⌘ B / Ctrl B", desc: "Toggle sidebar collapse" },
  { keys: "⌘ Enter / Ctrl Enter", desc: "Submit prompt in Home or Workspace chat" },
  { keys: "Esc", desc: "Exit Visual Edit mode, or close dialogs & command palette" },
];

export function SettingsView({
  settings,
  onUpdateSettings,
  onResetSettings,
  onTestConnection,
}: SettingsViewProps) {
  const { toast } = useToast();
  const location = useLocation();
  const [testResult, setTestResult] = useState<{
    mode: "live" | "simulation";
    message: string;
  } | null>(null);
  const [testing, setTesting] = useState(false);

  useEffect(() => {
    if (location.hash === "#account") {
      document.getElementById("account")?.scrollIntoView({ behavior: "smooth" });
    }
  }, [location.hash]);

  const handleTest = async () => {
    setTesting(true);
    try {
      const res = await onTestConnection();
      setTestResult(res);
      toast({
        title:
          res.mode === "live"
            ? "Connected to Live GALXAI API"
            : "Using Local Fabric Simulation",
        description: res.message,
        tone: res.mode === "live" ? "success" : "info",
      });
    } finally {
      setTesting(false);
    }
  };

  return (
    <div className="h-full overflow-y-auto px-4 sm:px-6 py-7">
      <div className="mx-auto max-w-2xl space-y-6">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h1 className="text-xl font-semibold tracking-tight text-foreground">
              Settings
            </h1>
            <p className="text-sm text-muted-foreground">
              Configure your GALXAI fabric connection, tenant credentials, and
              appearance.
            </p>
          </div>
          <Button
            variant="outline"
            size="sm"
            onClick={() => {
              onResetSettings();
              setTestResult(null);
              toast({ title: "Settings reset to defaults", tone: "info" });
            }}
          >
            <RotateCcw className="h-3.5 w-3.5" />
            <span>Reset Defaults</span>
          </Button>
        </div>

        {/* Appearance */}
        <section className="rounded-xl border border-border bg-card p-5 space-y-3">
          <h2 className="text-sm font-medium text-foreground">Appearance</h2>
          <div className="grid grid-cols-3 gap-2">
            {(
              [
                { id: "light", label: "Light", icon: Sun },
                { id: "dark", label: "Dark", icon: Moon },
                { id: "system", label: "System", icon: Monitor },
              ] as const
            ).map((opt) => {
              const Icon = opt.icon;
              const active = settings.theme === opt.id;
              return (
                <button
                  key={opt.id}
                  type="button"
                  onClick={() =>
                    onUpdateSettings({ ...settings, theme: opt.id })
                  }
                  aria-pressed={active}
                  className={cn(
                    "flex items-center justify-center gap-2 rounded-lg border py-2 text-xs font-medium transition-colors cursor-pointer",
                    active
                      ? "border-primary bg-primary/10 text-primary"
                      : "border-border bg-background text-muted-foreground hover:text-foreground",
                  )}
                >
                  <Icon className="h-3.5 w-3.5" />
                  <span>{opt.label}</span>
                </button>
              );
            })}
          </div>
        </section>

        {/* Connection */}
        <section className="rounded-xl border border-border bg-card p-5 space-y-4">
          <div>
            <h2 className="text-sm font-medium text-foreground">
              GALXAI Fabric Connection
            </h2>
            <p className="text-xs text-muted-foreground mt-0.5">
              Connect to a running GALXAI Axum server or use the built-in Local
              Fabric Simulation.
            </p>
          </div>

          <div className="space-y-3">
            <label className="block space-y-1 text-xs">
              <span className="text-muted-foreground">Connection Mode</span>
              <select
                value={settings.connectionMode}
                onChange={(e) =>
                  onUpdateSettings({
                    ...settings,
                    connectionMode: e.target.value as ConnectionMode,
                  })
                }
                className="w-full rounded-lg border border-border bg-background px-3 py-2 text-xs text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              >
                <option value="auto">
                  Auto (Live API with Local Fallback)
                </option>
                <option value="live">Live GALXAI API Only</option>
                <option value="simulation">
                  Local Fabric Simulation Only
                </option>
              </select>
            </label>

            <label className="block space-y-1 text-xs">
              <span className="text-muted-foreground">
                API Base URL (leave empty to use Vite /v1 proxy)
              </span>
              <input
                value={settings.apiBaseUrl}
                onChange={(e) =>
                  onUpdateSettings({ ...settings, apiBaseUrl: e.target.value })
                }
                placeholder="http://127.0.0.1:8080"
                className="w-full rounded-lg border border-border bg-background px-3 py-2 font-mono text-xs text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              />
            </label>

            <div className="flex flex-wrap items-center gap-1.5">
              <span className="text-[11px] text-muted-foreground mr-1">
                Presets:
              </span>
              {[
                { label: "Vite Proxy (/v1)", url: "" },
                { label: "Local Rust (:8080)", url: "http://127.0.0.1:8080" },
                { label: "Local Worker (:8787)", url: "http://127.0.0.1:8787" },
              ].map((preset) => (
                <button
                  key={preset.label}
                  type="button"
                  onClick={() =>
                    onUpdateSettings({
                      ...settings,
                      apiBaseUrl: preset.url,
                      connectionMode:
                        preset.url && settings.connectionMode === "simulation"
                          ? "auto"
                          : settings.connectionMode,
                    })
                  }
                  className={cn(
                    "rounded-md border px-2 py-1 text-[11px] font-medium focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring transition-colors cursor-pointer",
                    settings.apiBaseUrl === preset.url
                      ? "border-primary bg-primary/10 text-primary"
                      : "border-border bg-background text-muted-foreground hover:text-foreground",
                  )}
                >
                  {preset.label}
                </button>
              ))}
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <label className="block space-y-1 text-xs">
                <span className="text-muted-foreground">Tenant ID</span>
                <input
                  value={settings.tenantId}
                  onChange={(e) =>
                    onUpdateSettings({ ...settings, tenantId: e.target.value })
                  }
                  className="w-full rounded-lg border border-border bg-background px-3 py-2 font-mono text-xs text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                />
              </label>

              <label className="block space-y-1 text-xs">
                <span className="text-muted-foreground">Bearer Token</span>
                <input
                  type="password"
                  value={settings.bearerToken}
                  onChange={(e) =>
                    onUpdateSettings({
                      ...settings,
                      bearerToken: e.target.value,
                    })
                  }
                  className="w-full rounded-lg border border-border bg-background px-3 py-2 font-mono text-xs text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                />
              </label>
            </div>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
            {testResult ? (
              <span role="status" className="flex items-center gap-1.5 text-xs text-muted-foreground">
                {testResult.mode === "live" ? (
                  <CheckCircle2 className="h-3.5 w-3.5 text-emerald-500 shrink-0" />
                ) : (
                  <AlertCircle className="h-3.5 w-3.5 text-primary shrink-0" />
                )}
                <span>{testResult.message}</span>
              </span>
            ) : (
              <span className="text-xs text-muted-foreground">
                Default demo token:{" "}
                <code className="font-mono">tok_tenant_a_secret</code>
              </span>
            )}
            <Button variant="primary" loading={testing} onClick={handleTest}>
              Test Connection
            </Button>
          </div>
        </section>

        {/* Workspace Account & Sign-Up */}
        <PlatformAuthCard settings={settings} onUpdateSettings={onUpdateSettings} />

        {/* Keyboard Shortcuts */}
        <section className="rounded-xl border border-border bg-card p-5 space-y-3">
          <div className="flex items-center gap-2 text-sm font-medium text-foreground">
            <Keyboard className="h-4 w-4 text-primary" />
            <span>Keyboard Shortcuts</span>
          </div>
          <div className="divide-y divide-border/60">
            {SHORTCUTS.map((sc) => (
              <div
                key={sc.keys}
                className="flex items-center justify-between gap-4 py-2 text-xs"
              >
                <span className="text-muted-foreground">{sc.desc}</span>
                <kbd className="shrink-0 rounded-md border border-border bg-muted px-2 py-0.5 font-mono text-[11px] text-foreground">
                  {sc.keys}
                </kbd>
              </div>
            ))}
          </div>
        </section>
      </div>
    </div>
  );
}
