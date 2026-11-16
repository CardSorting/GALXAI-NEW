// [LAYER: UI]
import { useEffect, useRef, useState } from "react";
import {
  BarChart3,
  BookOpen,
  Copy,
  Download,
  Globe,
  History,
  Home,
  MessageCircle,
  MoreHorizontal,
  PanelRightClose,
  PanelRightOpen,
  Pencil,
  ShieldCheck,
  Trash2,
} from "lucide-react";
import { Link } from "react-router-dom";
import { useToast } from "@/components/ui/Toast";
import { APP_ROUTES } from "@/lib/routes";
import { cn } from "@/lib/utils";
import type { BuilderApp } from "@/types/galxai";

interface WorkspaceHeaderProps {
  app: BuilderApp;
  isWorkbenchOpen: boolean;
  onToggleWorkbench: () => void;
  onGoHome: () => void;
  onOpenHistory: () => void;
  onOpenKnowledge: () => void;
  onOpenPublish: () => void;
  onExportHtml: () => void;
  onRenameApp: (appId: string, name: string) => void;
  onDuplicateApp: (appId: string) => void;
  onDeleteApp: (appId: string) => void;
}

export function WorkspaceHeader({
  app,
  isWorkbenchOpen,
  onToggleWorkbench,
  onGoHome,
  onOpenHistory,
  onOpenKnowledge,
  onOpenPublish,
  onExportHtml,
  onRenameApp,
  onDuplicateApp,
  onDeleteApp,
}: WorkspaceHeaderProps) {
  const { toast } = useToast();
  const [isEditingName, setIsEditingName] = useState(false);
  const [draftName, setDraftName] = useState("");
  const [moreMenuOpen, setMoreMenuOpen] = useState(false);
  const moreMenuRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!moreMenuOpen) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setMoreMenuOpen(false);
    };
    const onDown = (e: MouseEvent) => {
      if (
        moreMenuRef.current &&
        !moreMenuRef.current.contains(e.target as Node)
      ) {
        setMoreMenuOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("mousedown", onDown);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("mousedown", onDown);
    };
  }, [moreMenuOpen]);

  const commitRename = () => {
    const trimmed = draftName.trim();
    if (trimmed && trimmed !== app.name) {
      onRenameApp(app.id, trimmed);
      toast({ title: "App renamed", description: trimmed, tone: "success" });
    }
    setIsEditingName(false);
  };

  return (
    <header className="flex h-12 shrink-0 items-center justify-between gap-2 border-b border-border bg-background-lighter/60 px-3 sm:px-4">
      <div className="flex items-center gap-1.5 min-w-0">
        <button
          type="button"
          onClick={onGoHome}
          title="Back to Home"
          aria-label="Back to Home"
          className="flex h-7 w-7 shrink-0 items-center justify-center rounded-md text-muted-foreground hover:bg-muted hover:text-foreground transition-colors cursor-pointer"
        >
          <Home className="h-3.5 w-3.5" />
        </button>
        <span className="text-muted-foreground/40 text-xs">/</span>
        <span
          className={cn(
            "h-2 w-2 rounded-full shrink-0",
            app.status === "Succeeded" && "bg-emerald-500",
            (app.status === "Streaming" || app.status === "Queued") &&
              "bg-primary animate-pulse",
            app.status === "Failed" && "bg-destructive",
          )}
        />
        {isEditingName ? (
          <input
            autoFocus
            value={draftName}
            onChange={(e) => setDraftName(e.target.value)}
            onBlur={commitRename}
            onKeyDown={(e) => {
              if (e.key === "Enter") commitRename();
              if (e.key === "Escape") setIsEditingName(false);
            }}
            aria-label="Rename app"
            className="rounded-md border border-ring bg-background px-2 py-0.5 text-sm font-medium text-foreground focus:outline-none"
          />
        ) : (
          <button
            type="button"
            onClick={() => {
              setDraftName(app.name);
              setIsEditingName(true);
            }}
            title="Click to rename app"
            className="group flex items-center gap-1.5 min-w-0 rounded-md px-1 py-0.5 hover:bg-muted/60 transition-colors cursor-pointer"
          >
            <span className="truncate text-sm font-medium text-foreground">
              {app.name}
            </span>
            <Pencil className="h-3 w-3 text-muted-foreground opacity-0 group-hover:opacity-100 transition-opacity shrink-0" />
          </button>
        )}
        <span className="rounded-md bg-muted px-1.5 py-0.5 font-mono text-[11px] text-muted-foreground shrink-0">
          v{app.activeVersion}
        </span>
        {app.published?.isPublished && (
          <span className="hidden sm:inline-flex items-center gap-1 rounded-full bg-emerald-500/12 px-2 py-0.5 text-[10px] font-semibold text-emerald-700 dark:text-emerald-300 shrink-0">
            Live
          </span>
        )}
      </div>

      <div className="flex items-center gap-1.5 shrink-0">
        <button
          type="button"
          onClick={onOpenHistory}
          title="Version History"
          aria-label="Version History"
          className="hidden sm:flex items-center gap-1.5 rounded-lg border border-border bg-background px-2.5 py-1 text-xs font-medium text-muted-foreground hover:text-foreground transition-colors cursor-pointer"
        >
          <History className="h-3.5 w-3.5" />
          <span className="hidden lg:inline">History</span>
        </button>
        <button
          type="button"
          onClick={onOpenKnowledge}
          title="Project Knowledge & Instructions"
          aria-label="Project Knowledge"
          className={cn(
            "hidden sm:flex items-center gap-1.5 rounded-lg border px-2.5 py-1 text-xs font-medium transition-colors cursor-pointer",
            app.knowledge
              ? "border-primary/35 bg-primary/10 text-primary"
              : "border-border bg-background text-muted-foreground hover:text-foreground",
          )}
        >
          <BookOpen className="h-3.5 w-3.5" />
          <span className="hidden lg:inline">Knowledge</span>
        </button>
        <Link
          to={`${APP_ROUTES.admin}/${encodeURIComponent(app.id)}`}
          title="Enterprise Admin, Catalog & RBAC"
          aria-label="Admin & Catalog"
          className="hidden sm:flex items-center gap-1.5 rounded-lg border border-border bg-background px-2.5 py-1 text-xs font-medium text-muted-foreground hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring transition-colors"
        >
          <ShieldCheck className="h-3.5 w-3.5 text-primary" />
          <span className="hidden lg:inline">Admin &amp; Catalog</span>
        </Link>
        <Link
          to={`${APP_ROUTES.analytics}/${encodeURIComponent(app.id)}`}
          title="Visitor Analytics"
          aria-label="Visitor Analytics"
          className="hidden sm:flex items-center gap-1.5 rounded-lg border border-border bg-background px-2.5 py-1 text-xs font-medium text-muted-foreground hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring transition-colors"
        >
          <BarChart3 className="h-3.5 w-3.5 text-muted-foreground" />
          <span className="hidden lg:inline">Analytics</span>
        </Link>
        <Link
          to={`${APP_ROUTES.inbox}/${encodeURIComponent(app.id)}`}
          title="Live Messenger Inbox"
          aria-label="Live Messenger Inbox"
          className="hidden sm:flex items-center gap-1.5 rounded-lg border border-border bg-background px-2.5 py-1 text-xs font-medium text-muted-foreground hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring transition-colors"
        >
          <MessageCircle className="h-3.5 w-3.5 text-[#0084ff]" />
          <span className="hidden lg:inline">Inbox</span>
        </Link>

        <button
          type="button"
          onClick={onOpenPublish}
          className="flex items-center gap-1.5 rounded-lg bg-primary px-2.5 py-1 text-xs font-medium text-primary-foreground hover:opacity-90 transition-opacity cursor-pointer"
        >
          {app.published?.isPublished ? (
            <span className="h-1.5 w-1.5 rounded-full bg-emerald-300" />
          ) : (
            <Globe className="h-3.5 w-3.5" />
          )}
          <span>{app.published?.isPublished ? "Published" : "Publish"}</span>
        </button>

        {/* Overflow Menu for all actions (accessible on mobile + desktop) */}
        <div ref={moreMenuRef} className="relative">
          <button
            type="button"
            onClick={() => setMoreMenuOpen((v) => !v)}
            aria-haspopup="menu"
            aria-expanded={moreMenuOpen}
            aria-label="More app actions"
            title="More actions"
            className="flex items-center justify-center rounded-lg border border-border bg-background p-1.5 text-muted-foreground hover:text-foreground transition-colors cursor-pointer"
          >
            <MoreHorizontal className="h-3.5 w-3.5" />
          </button>
          {moreMenuOpen && (
            <div
              role="menu"
              className="absolute right-0 top-9 z-30 w-48 rounded-xl border border-border bg-card p-1 shadow-xl text-xs"
            >
              <button
                type="button"
                role="menuitem"
                onClick={() => {
                  setMoreMenuOpen(false);
                  onOpenHistory();
                }}
                className="flex sm:hidden w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-foreground hover:bg-muted cursor-pointer"
              >
                <History className="h-3.5 w-3.5 text-muted-foreground" />
                <span>Version History</span>
              </button>
              <button
                type="button"
                role="menuitem"
                onClick={() => {
                  setMoreMenuOpen(false);
                  onOpenKnowledge();
                }}
                className="flex sm:hidden w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-foreground hover:bg-muted cursor-pointer"
              >
                <BookOpen className="h-3.5 w-3.5 text-muted-foreground" />
                <span>Project Knowledge</span>
              </button>
              <Link
                to={`${APP_ROUTES.admin}/${encodeURIComponent(app.id)}`}
                onClick={() => setMoreMenuOpen(false)}
                role="menuitem"
                className="flex sm:hidden w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-foreground hover:bg-muted"
              >
                <ShieldCheck className="h-3.5 w-3.5 text-primary" />
                <span>Admin &amp; RBAC</span>
              </Link>
              <Link
                to={`${APP_ROUTES.analytics}/${encodeURIComponent(app.id)}`}
                onClick={() => setMoreMenuOpen(false)}
                role="menuitem"
                className="flex sm:hidden w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-foreground hover:bg-muted"
              >
                <BarChart3 className="h-3.5 w-3.5 text-muted-foreground" />
                <span>Visitor Analytics</span>
              </Link>
              <Link
                to={`${APP_ROUTES.inbox}/${encodeURIComponent(app.id)}`}
                onClick={() => setMoreMenuOpen(false)}
                role="menuitem"
                className="flex sm:hidden w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-foreground hover:bg-muted"
              >
                <MessageCircle className="h-3.5 w-3.5 text-[#0084ff]" />
                <span>Live Inbox</span>
              </Link>
              {app.files.length > 0 && (
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    setMoreMenuOpen(false);
                    onExportHtml();
                  }}
                  className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-foreground hover:bg-muted cursor-pointer"
                >
                  <Download className="h-3.5 w-3.5 text-muted-foreground" />
                  <span>Export HTML Bundle</span>
                </button>
              )}
              <button
                type="button"
                role="menuitem"
                onClick={() => {
                  setMoreMenuOpen(false);
                  onDuplicateApp(app.id);
                }}
                className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-foreground hover:bg-muted cursor-pointer"
              >
                <Copy className="h-3.5 w-3.5 text-muted-foreground" />
                <span>Duplicate App</span>
              </button>
              <div className="my-1 border-t border-border" />
              <button
                type="button"
                role="menuitem"
                onClick={() => {
                  setMoreMenuOpen(false);
                  onDeleteApp(app.id);
                }}
                className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-destructive hover:bg-destructive/10 cursor-pointer"
              >
                <Trash2 className="h-3.5 w-3.5" />
                <span>Delete App</span>
              </button>
            </div>
          )}
        </div>

        <button
          type="button"
          onClick={onToggleWorkbench}
          className="hidden md:flex items-center gap-1.5 rounded-lg border border-border bg-background px-2.5 py-1 text-xs font-medium text-muted-foreground hover:text-foreground transition-colors cursor-pointer"
        >
          {isWorkbenchOpen ? (
            <>
              <PanelRightClose className="h-3.5 w-3.5" />
              <span className="hidden xl:inline">Hide Preview</span>
            </>
          ) : (
            <>
              <PanelRightOpen className="h-3.5 w-3.5" />
              <span className="hidden xl:inline">Show Preview</span>
            </>
          )}
        </button>
      </div>
    </header>
  );
}

