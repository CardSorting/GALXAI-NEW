// [LAYER: UI]
import {
  AlertCircle,
  AlertTriangle,
  ChevronDown,
  ChevronUp,
  Terminal,
  Trash2,
  Wrench,
} from "lucide-react";
import { cn } from "@/lib/utils";

export interface ConsoleEntry {
  id: string;
  level: "log" | "warn" | "error";
  message: string;
  timestamp: string;
}

interface PreviewConsoleProps {
  entries: ConsoleEntry[];
  isOpen: boolean;
  onToggle: () => void;
  onClear: () => void;
  onFixWithAi: (errorMessage: string) => void;
}

export function PreviewConsole({
  entries,
  isOpen,
  onToggle,
  onClear,
  onFixWithAi,
}: PreviewConsoleProps) {
  const errorCount = entries.filter((e) => e.level === "error").length;
  const warnCount = entries.filter((e) => e.level === "warn").length;
  const latest = entries[entries.length - 1];

  return (
    <div className="shrink-0 border-t border-border bg-card">
      <div
        role="button"
        tabIndex={0}
        onClick={onToggle}
        onKeyDown={(e) => {
          if (e.key === "Enter" || e.key === " ") {
            e.preventDefault();
            onToggle();
          }
        }}
        aria-expanded={isOpen}
        className="flex items-center justify-between gap-2 px-3 py-1.5 text-xs cursor-pointer hover:bg-muted/50 transition-colors"
      >
        <div className="flex items-center gap-2 min-w-0">
          <Terminal className="h-3.5 w-3.5 text-muted-foreground shrink-0" />
          <span className="font-medium text-foreground">Console</span>
          {errorCount > 0 && (
            <span className="inline-flex items-center gap-1 rounded bg-destructive/15 px-1.5 py-0.2 font-mono text-[10px] font-medium text-destructive">
              <AlertCircle className="h-3 w-3" />
              {errorCount}
            </span>
          )}
          {warnCount > 0 && (
            <span className="inline-flex items-center gap-1 rounded bg-amber-500/15 px-1.5 py-0.2 font-mono text-[10px] font-medium text-amber-700 dark:text-amber-400">
              <AlertTriangle className="h-3 w-3" />
              {warnCount}
            </span>
          )}
          {!isOpen && latest && (
            <span className="truncate font-mono text-[11px] text-muted-foreground">
              {latest.message}
            </span>
          )}
        </div>
        <div className="flex items-center gap-1 shrink-0">
          {isOpen && entries.length > 0 && (
            <button
              type="button"
              onClick={(e) => {
                e.stopPropagation();
                onClear();
              }}
              title="Clear console"
              aria-label="Clear console"
              className="rounded p-1 text-muted-foreground hover:bg-muted hover:text-foreground"
            >
              <Trash2 className="h-3 w-3" />
            </button>
          )}
          {isOpen ? (
            <ChevronDown className="h-3.5 w-3.5 text-muted-foreground" />
          ) : (
            <ChevronUp className="h-3.5 w-3.5 text-muted-foreground" />
          )}
        </div>
      </div>

      {isOpen && (
        <div className="max-h-40 overflow-y-auto border-t border-border/60 bg-background-darker px-3 py-2 font-mono text-[11px] space-y-1.5">
          {entries.length === 0 ? (
            <div className="py-2 text-muted-foreground">
              No console output or runtime errors captured from preview.
            </div>
          ) : (
            entries.map((entry) => (
              <div
                key={entry.id}
                className={cn(
                  "flex items-start justify-between gap-2 rounded-md px-2 py-1",
                  entry.level === "error" && "bg-destructive/10 text-destructive",
                  entry.level === "warn" &&
                    "bg-amber-500/10 text-amber-700 dark:text-amber-400",
                  entry.level === "log" && "text-foreground",
                )}
              >
                <div className="min-w-0 flex-1 break-words">
                  <span className="mr-2 text-[10px] opacity-60">
                    {entry.timestamp}
                  </span>
                  <span>{entry.message}</span>
                </div>
                {entry.level === "error" && (
                  <button
                    type="button"
                    onClick={() => onFixWithAi(entry.message)}
                    className="inline-flex shrink-0 items-center gap-1 rounded bg-primary px-2 py-0.5 font-sans text-[10px] font-medium text-primary-foreground hover:opacity-90"
                  >
                    <Wrench className="h-2.5 w-2.5" />
                    <span>Fix with AI</span>
                  </button>
                )}
              </div>
            ))
          )}
        </div>
      )}
    </div>
  );
}
