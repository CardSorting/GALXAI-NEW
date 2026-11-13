// [LAYER: UI]
import { useRef, useState } from "react";
import { Check, Copy, Download, FileCode2, Lock, WrapText } from "lucide-react";
import { cn } from "@/lib/utils";
import type { AppFile } from "@/types/galxai";

interface CodeEditorPaneProps {
  files: AppFile[];
  selectedFilePath: string;
  onSelectFile: (path: string) => void;
  onUpdateFile: (path: string, content: string) => void;
}

export function CodeEditorPane({
  files,
  selectedFilePath,
  onSelectFile,
  onUpdateFile,
}: CodeEditorPaneProps) {
  const [fileFilter, setFileFilter] = useState("");
  const [copiedCode, setCopiedCode] = useState(false);
  const [wordWrap, setWordWrap] = useState(false);
  const gutterRef = useRef<HTMLDivElement>(null);

  const filteredFiles = files.filter((f) =>
    f.path.toLowerCase().includes(fileFilter.trim().toLowerCase()),
  );
  const activeFile =
    files.find((f) => f.path === selectedFilePath) ?? files[0];
  const lineCount = activeFile ? activeFile.content.split("\n").length : 0;

  return (
    <div className="flex flex-1 flex-col sm:flex-row min-h-0">
      {/* Mobile Compact File Tabs (< sm) */}
      <div className="flex sm:hidden items-center gap-1 overflow-x-auto border-b border-border bg-background-lighter/60 px-2 py-1.5 shrink-0">
        {files.map((f) => (
          <button
            key={f.path}
            type="button"
            onClick={() => onSelectFile(f.path)}
            className={cn(
              "flex items-center gap-1 rounded-md px-2 py-1 font-mono text-[11px] shrink-0 transition-colors cursor-pointer",
              activeFile?.path === f.path
                ? "bg-primary/12 text-primary font-medium"
                : "text-muted-foreground hover:bg-muted/60 hover:text-foreground",
            )}
          >
            <FileCode2 className="h-3 w-3 shrink-0" />
            <span>{f.path}</span>
          </button>
        ))}
      </div>

      {/* Desktop File Tree (>= sm) */}
      <div className="hidden sm:flex w-44 md:w-48 shrink-0 border-r border-border bg-background-lighter/60 p-2 flex-col gap-1.5 overflow-y-auto">
        <div className="px-1.5 text-[10px] font-medium uppercase tracking-wider text-muted-foreground">
          Files ({files.length})
        </div>
        {files.length > 3 && (
          <input
            value={fileFilter}
            onChange={(e) => setFileFilter(e.target.value)}
            placeholder="Filter files…"
            aria-label="Filter files"
            className="w-full rounded-md border border-border bg-background px-2 py-1 text-[11px] text-foreground focus:outline-none focus:border-ring"
          />
        )}
        <div className="space-y-0.5">
          {filteredFiles.map((f) => (
            <button
              key={f.path}
              type="button"
              onClick={() => onSelectFile(f.path)}
              className={cn(
                "flex w-full items-center gap-1.5 rounded-md px-2 py-1.5 font-mono text-xs text-left transition-colors cursor-pointer",
                activeFile?.path === f.path
                  ? "bg-primary/12 text-primary font-medium"
                  : "text-muted-foreground hover:bg-muted/60 hover:text-foreground",
              )}
            >
              <FileCode2 className="h-3.5 w-3.5 shrink-0" />
              <span className="truncate">{f.path}</span>
              {f.readOnly && <Lock className="h-3 w-3 shrink-0 text-amber-500" />}
            </button>
          ))}
        </div>
      </div>

      {/* Code Editor */}
      {activeFile ? (
        <div className="flex flex-1 flex-col min-w-0 bg-background">
          <div className="flex h-9 shrink-0 items-center justify-between gap-2 border-b border-border px-3 text-xs">
            <div className="flex items-center gap-2 min-w-0">
              <span className="font-mono text-muted-foreground truncate">
                {activeFile.path}
              </span>
              <span className="hidden sm:inline rounded bg-muted px-1.5 py-0.2 font-mono text-[10px] text-muted-foreground shrink-0">
                {lineCount} lines
              </span>
              {activeFile.readOnly && (
                <span className="inline-flex items-center gap-1 rounded bg-amber-500/15 px-1.5 py-0.5 font-mono text-[10px] text-amber-700 dark:text-amber-300 shrink-0">
                  <Lock className="h-2.5 w-2.5" />
                  HEAV3NS-PRESS Core (Locked)
                </span>
              )}
            </div>
            <div className="flex items-center gap-2 shrink-0">
              <button
                type="button"
                onClick={() => setWordWrap((w) => !w)}
                aria-pressed={wordWrap}
                title="Toggle word wrap"
                className={cn(
                  "flex items-center gap-1 rounded px-1.5 py-0.5 text-[11px] transition-colors cursor-pointer",
                  wordWrap
                    ? "bg-primary/12 text-primary"
                    : "text-muted-foreground hover:text-foreground",
                )}
              >
                <WrapText className="h-3.5 w-3.5" />
                <span className="hidden sm:inline">Wrap</span>
              </button>
              <button
                type="button"
                onClick={() => {
                  const blob = new Blob([activeFile.content], {
                    type: "text/plain",
                  });
                  const url = URL.createObjectURL(blob);
                  const a = document.createElement("a");
                  a.href = url;
                  a.download = activeFile.path;
                  a.click();
                  URL.revokeObjectURL(url);
                }}
                title={`Download ${activeFile.path}`}
                aria-label={`Download ${activeFile.path}`}
                className="flex items-center gap-1 text-muted-foreground hover:text-foreground cursor-pointer"
              >
                <Download className="h-3.5 w-3.5" />
              </button>
              <button
                type="button"
                onClick={async () => {
                  try {
                    await navigator.clipboard.writeText(activeFile.content);
                    setCopiedCode(true);
                    window.setTimeout(() => setCopiedCode(false), 1500);
                  } catch {
                    // ignore clipboard permission errors
                  }
                }}
                className="flex items-center gap-1 text-muted-foreground hover:text-foreground cursor-pointer"
              >
                {copiedCode ? (
                  <Check className="h-3.5 w-3.5 text-emerald-500" />
                ) : (
                  <Copy className="h-3.5 w-3.5" />
                )}
                <span>{copiedCode ? "Copied" : "Copy"}</span>
              </button>
            </div>
          </div>
          <div className="flex flex-1 min-h-0 overflow-hidden">
            {!wordWrap && (
              <div
                ref={gutterRef}
                aria-hidden="true"
                className="select-none overflow-hidden border-r border-border/60 bg-background-lighter/40 px-2.5 py-4 text-right font-mono text-xs leading-5 text-muted-foreground/60"
              >
                {Array.from({ length: lineCount }, (_, i) => (
                  <div key={i} className="h-5">
                    {i + 1}
                  </div>
                ))}
              </div>
            )}
            <textarea
              value={activeFile.content}
              readOnly={Boolean(activeFile.readOnly)}
              onChange={(e) => {
                if (!activeFile.readOnly) {
                  onUpdateFile(activeFile.path, e.target.value);
                }
              }}
              onScroll={(e) => {
                if (gutterRef.current) {
                  gutterRef.current.scrollTop = e.currentTarget.scrollTop;
                }
              }}
              aria-label={`Edit ${activeFile.path}`}
              spellCheck={false}
              wrap={wordWrap ? "soft" : "off"}
              className="flex-1 w-full resize-none overflow-auto bg-transparent p-4 font-mono text-xs leading-5 text-foreground focus:outline-none"
            />
          </div>
        </div>
      ) : (
        <div className="flex flex-1 items-center justify-center text-xs text-muted-foreground">
          No files generated yet.
        </div>
      )}
    </div>
  );
}
