// [LAYER: UI]
import { Sparkles } from "lucide-react";
import { EmptyState } from "@/components/ui/EmptyState";
import type { BuilderApp } from "@/types/galxai";

interface WorkspaceEmptyViewProps {
  apps: BuilderApp[];
  onGoHome: () => void;
  onSelectApp: (appId: string) => void;
}

export function WorkspaceEmptyView({
  apps,
  onGoHome,
  onSelectApp,
}: WorkspaceEmptyViewProps) {
  return (
    <div className="flex h-full items-center justify-center p-6">
      <div className="w-full max-w-md space-y-4">
        <EmptyState
          icon={Sparkles}
          title="No app open in builder"
          description="Create a new app from a plain-language prompt or pick one of your recent apps below."
          action={
            <button
              type="button"
              onClick={onGoHome}
              className="rounded-lg bg-primary px-4 py-2 text-xs font-medium text-primary-foreground hover:opacity-90 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring transition-opacity cursor-pointer"
            >
              New App
            </button>
          }
        />
        {apps.length > 0 && (
          <div className="space-y-1.5">
            <div className="px-1 text-xs font-medium text-muted-foreground">
              Recent Apps
            </div>
            <div className="space-y-1">
              {apps.slice(0, 4).map((recent) => (
                <button
                  key={recent.id}
                  type="button"
                  onClick={() => onSelectApp(recent.id)}
                  className="flex w-full items-center justify-between rounded-xl border border-border bg-card px-3.5 py-2.5 text-left text-xs hover:border-primary/40 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring transition-colors cursor-pointer"
                >
                  <span className="font-medium text-foreground truncate">
                    {recent.name}
                  </span>
                  <span className="font-mono text-[11px] text-muted-foreground">
                    v{recent.versions.length || 1}
                  </span>
                </button>
              ))}
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
