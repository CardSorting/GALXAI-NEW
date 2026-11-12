// [LAYER: UI]
import type { RefObject } from "react";
import { Link } from "react-router-dom";
import {
  ArrowUp,
  Layers,
  Moon,
  Search,
  Sun,
} from "lucide-react";
import { APP_ROUTES } from "@/lib/routes";

interface SiteFooterProps {
  connectionStatus: "live" | "simulation";
  healthyShards: number;
  totalShards: number;
  theme: "light" | "dark";
  onToggleTheme: () => void;
  onOpenCommandPalette: () => void;
  scrollContainerRef?: RefObject<HTMLDivElement | null>;
}

interface FooterLinkItem {
  label: string;
  to?: string;
  href?: string;
}

const FOOTER_COLUMNS: { title: string; links: FooterLinkItem[] }[] = [
  {
    title: "Product",
    links: [
      { label: "Landing Home", to: APP_ROUTES.landing },
      { label: "App Studio", to: APP_ROUTES.studio },
      { label: "App Builder", to: APP_ROUTES.workspace },
    ],
  },
  {
    title: "On This Page",
    links: [
      { label: "Capabilities", href: "#capabilities" },
      { label: "Starter Templates", href: "#templates" },
      { label: "Execution Architecture", href: "#architecture" },
    ],
  },
  {
    title: "Fabric & Infra",
    links: [
      { label: "Shards & Pools", to: APP_ROUTES.shards },
      { label: "Ledger & Cache", to: APP_ROUTES.ledger },
      { label: "API & Settings", to: APP_ROUTES.settings },
    ],
  },
];

const FOCUS_RING_CLASS =
  "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background";

export function SiteFooter({
  connectionStatus,
  healthyShards,
  totalShards,
  theme,
  onToggleTheme,
  onOpenCommandPalette,
  scrollContainerRef,
}: SiteFooterProps) {
  const handleBackToTop = () => {
    const prefersReducedMotion =
      typeof window !== "undefined" &&
      window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
    const behavior: ScrollBehavior = prefersReducedMotion ? "auto" : "smooth";

    if (scrollContainerRef?.current) {
      scrollContainerRef.current.scrollTo({ top: 0, behavior });
    } else {
      window.scrollTo({ top: 0, behavior });
    }
  };

  return (
    <footer
      aria-label="Site footer"
      className="border-t border-border bg-card/60 text-muted-foreground"
    >
      <div className="mx-auto max-w-6xl px-4 py-12 sm:px-6">
        <div className="grid grid-cols-1 gap-10 lg:grid-cols-12">
          {/* Brand & Live Status Column */}
          <div className="space-y-4 lg:col-span-5">
            <Link
              to={APP_ROUTES.landing}
              className={`inline-flex min-h-11 sm:min-h-9 items-center gap-2.5 rounded-lg pr-2 text-foreground transition-opacity hover:opacity-90 ${FOCUS_RING_CLASS}`}
            >
              <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-primary text-primary-foreground shadow-xs">
                <Layers className="h-4 w-4" aria-hidden="true" />
              </div>
              <div className="leading-tight">
                <div className="text-sm font-semibold tracking-tight">
                  GALXAI
                </div>
                <div className="text-xs text-foreground/75">
                  HEAV3NS Federated Inference Fabric
                </div>
              </div>
            </Link>

            <p className="max-w-sm text-xs leading-relaxed text-foreground/75">
              Prompt-to-app builder and sovereign multi-shard inference studio
              powered by JoyRide CAS caching and Axum SSE streaming.
            </p>

            {/* Live Fabric Status Pill */}
            <div className="flex flex-wrap items-center gap-2 pt-1">
              <Link
                to={APP_ROUTES.shards}
                className={`inline-flex min-h-11 sm:min-h-9 items-center gap-2 rounded-full border border-border bg-background px-3.5 py-1.5 text-xs font-medium text-foreground transition-colors hover:border-primary/40 ${FOCUS_RING_CLASS}`}
              >
                <span
                  aria-hidden="true"
                  className={
                    connectionStatus === "live"
                      ? "h-2 w-2 rounded-full bg-emerald-500 animate-pulse"
                      : "h-2 w-2 rounded-full bg-amber-500"
                  }
                />
                <span>
                  {connectionStatus === "live"
                    ? "Live Fabric Operational"
                    : "Simulation Mode Active"}
                </span>
                <span className="font-mono text-xs text-foreground/75">
                  ({healthyShards}/{totalShards} shards)
                </span>
              </Link>
            </div>

            {/* Quick Action Buttons */}
            <div className="flex flex-wrap items-center gap-2 pt-1">
              <button
                type="button"
                onClick={onOpenCommandPalette}
                className={`inline-flex min-h-11 sm:min-h-9 cursor-pointer items-center gap-1.5 rounded-lg border border-border bg-background px-3 py-1.5 text-xs font-medium text-foreground/80 transition-colors hover:border-primary/40 hover:text-foreground ${FOCUS_RING_CLASS}`}
              >
                <Search className="h-3.5 w-3.5" aria-hidden="true" />
                <span>Quick Jump</span>
                <kbd className="rounded bg-muted px-1.5 py-0.5 font-mono text-[11px] text-foreground/80">
                  ⌘K
                </kbd>
              </button>

              <button
                type="button"
                onClick={onToggleTheme}
                aria-label={`Switch to ${theme === "dark" ? "light" : "dark"} theme`}
                className={`inline-flex min-h-11 sm:min-h-9 cursor-pointer items-center gap-1.5 rounded-lg border border-border bg-background px-3 py-1.5 text-xs font-medium text-foreground/80 transition-colors hover:border-primary/40 hover:text-foreground ${FOCUS_RING_CLASS}`}
              >
                {theme === "dark" ? (
                  <>
                    <Sun className="h-3.5 w-3.5" aria-hidden="true" />
                    <span>Light</span>
                  </>
                ) : (
                  <>
                    <Moon className="h-3.5 w-3.5" aria-hidden="true" />
                    <span>Dark</span>
                  </>
                )}
              </button>
            </div>
          </div>

          {/* Structured Multi-Column Navigation */}
          <div className="grid grid-cols-2 gap-8 sm:grid-cols-3 lg:col-span-7">
            {FOOTER_COLUMNS.map((col) => (
              <nav
                key={col.title}
                aria-label={col.title}
                className="space-y-2.5"
              >
                <h3 className="text-xs font-semibold tracking-tight text-foreground">
                  {col.title}
                </h3>
                <ul className="space-y-0.5 text-xs">
                  {col.links.map((item) => (
                    <li key={item.label}>
                      {item.to ? (
                        <Link
                          to={item.to}
                          className={`inline-flex min-h-11 sm:min-h-9 items-center rounded-md px-1 -mx-1 text-foreground/75 transition-colors hover:text-foreground ${FOCUS_RING_CLASS}`}
                        >
                          {item.label}
                        </Link>
                      ) : (
                        <a
                          href={item.href}
                          className={`inline-flex min-h-11 sm:min-h-9 items-center rounded-md px-1 -mx-1 text-foreground/75 transition-colors hover:text-foreground ${FOCUS_RING_CLASS}`}
                        >
                          {item.label}
                        </a>
                      )}
                    </li>
                  ))}
                </ul>
              </nav>
            ))}
          </div>
        </div>

        {/* Bottom Legal & Utility Bar */}
        <div className="mt-10 flex flex-col items-center justify-between gap-4 border-t border-border/80 pt-6 text-xs text-foreground/75 sm:flex-row">
          <div className="flex flex-wrap items-center justify-center gap-x-3 gap-y-1 sm:justify-start">
            <span>© 2026 GALXAI App Studio</span>
            <span aria-hidden="true">·</span>
            <span>HEAV3NS Federated Inference Fabric</span>
            <span aria-hidden="true">·</span>
            <span className="font-mono text-xs">JoyRide CAS + Axum SSE</span>
          </div>

          <button
            type="button"
            onClick={handleBackToTop}
            aria-label="Back to top"
            className={`inline-flex min-h-11 sm:min-h-9 cursor-pointer items-center gap-1.5 rounded-lg border border-border bg-background px-3 py-1.5 text-xs font-medium text-foreground/80 transition-colors hover:border-primary/40 hover:text-foreground ${FOCUS_RING_CLASS}`}
          >
            <ArrowUp className="h-3.5 w-3.5" aria-hidden="true" />
            <span>Back to top</span>
          </button>
        </div>
      </div>
    </footer>
  );
}

