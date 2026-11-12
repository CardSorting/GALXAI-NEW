// [LAYER: UI]
import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import { Link } from "react-router-dom";
import {
  Activity,
  ArrowRight,
  Cpu,
  Globe,
  Hammer,
  History,
  Layers,
  Map as MapIcon,
  Menu,
  MessageCircle,
  Moon,
  MousePointerClick,
  Search,
  ShieldCheck,
  Sparkles,
  Sun,
  Trash2,
  X,
  Zap,
} from "lucide-react";
import { AgentFlowShowcase } from "@/components/landing/AgentFlowShowcase";
import { PlatformOffersBand } from "@/components/landing/PlatformOffersBand";
import { RevealOnScroll } from "@/components/landing/RevealOnScroll";
import { StartupCalloutsBand } from "@/components/landing/StartupCalloutsBand";
import { TrustSupportBand } from "@/components/landing/TrustSupportBand";
import { LandingTemplatesBand } from "@/components/landing/LandingTemplatesBand";
import { LandingCapabilitiesBand } from "@/components/landing/LandingCapabilitiesBand";

const SURPRISE_PROMPTS = [
  "Design a calm, keyboard-first habit tracker with weekly streaks, gentle reflections, and a dark glass theme.",
  "Build an interactive product launch page with live pricing toggles, customer momentum cards, and a waitlist form.",
  "Create a founder operating cockpit with quarterly goals, hiring pipeline, and weekly investor update drafts.",
  "Craft a personal reading & highlights library with instant search, mood tags, and shareable quote cards.",
];
import { SiteFooter } from "@/components/SiteFooter";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import {
  INSPIRATION_PROMPTS,
  type InspirationCategory,
} from "@/data/inspiration-prompts";
import { MODELS } from "@/data/models";
import { APP_ROUTES } from "@/lib/routes";
import { cn, formatRelativeTime } from "@/lib/utils";
import type {
  BuilderApp,
  CacheStatsResponse,
  Capability,
  ChatMode,
  ShardRecord,
  WorkloadPool,
} from "@/types/galxai";

export interface LandingViewProps {
  apps: BuilderApp[];
  shards: ShardRecord[];
  pools: WorkloadPool[];
  cacheStats: CacheStatsResponse | null;
  connectionStatus: "live" | "simulation";
  theme: "light" | "dark";
  onToggleTheme: () => void;
  onOpenCommandPalette: () => void;
  onOpenApp: (appId: string) => void;
  onDeleteApp?: (appId: string) => void;
  onCreateApp: (params: {
    prompt: string;
    model: string;
    poolId: string | null;
    capabilities: Capability[];
    mode: ChatMode;
  }) => Promise<void>;
}

const COMPOSER_MODES: {
  id: ChatMode;
  label: string;
  placeholder: string;
  cta: string;
  icon: typeof Hammer;
}[] = [
  {
    id: "build",
    label: "Build",
    placeholder:
      "What do you want to build? (e.g. Sprint Kanban board with dark mode and priority filters)…",
    cta: "Start building",
    icon: Hammer,
  },
  {
    id: "plan",
    label: "Plan",
    placeholder:
      "Describe the experience to map — GALXAI will sketch the structure and flow…",
    cta: "Create plan",
    icon: MapIcon,
  },
  {
    id: "ask",
    label: "Ask",
    placeholder:
      "Ask for ideas, UX improvements, or how to bring your concept to life…",
    cta: "Explore ideas",
    icon: MessageCircle,
  },
];

const QUICK_IDEAS = [
  "Sprint Kanban board with priority filters",
  "Executive customer pulse & momentum studio",
  "Developer SaaS launch page with pricing",
  "Real-time incident status & uptime tracker",
] as const;

const TEMPLATE_CATEGORIES: ("All" | InspirationCategory)[] = [
  "All",
  "Productivity",
  "Analytics",
  "Marketing",
];

export function LandingView({
  apps,
  shards,
  pools: _pools,
  cacheStats,
  connectionStatus,
  theme,
  onToggleTheme,
  onOpenCommandPalette,
  onOpenApp,
  onDeleteApp,
  onCreateApp,
}: LandingViewProps) {
  const [heroPrompt, setHeroPrompt] = useState("");
  const [composerMode, setComposerMode] = useState<ChatMode>("build");
  const [selectedModel, setSelectedModel] = useState<string>(MODELS[0].id);
  const [templateCategory, setTemplateCategory] = useState<
    "All" | InspirationCategory
  >("All");
  const [mobileNavOpen, setMobileNavOpen] = useState(false);
  const [dismissedAppIds, setDismissedAppIds] = useState<string[]>([]);
  const [launching, setLaunching] = useState(false);
  const [scrollProgress, setScrollProgress] = useState(0);
  const [scrollRoot, setScrollRoot] = useState<HTMLDivElement | null>(null);
  const [typedPlaceholder, setTypedPlaceholder] = useState("");

  useEffect(() => {
    if (heroPrompt.length > 0 || composerMode !== "build") return;
    if (
      typeof window !== "undefined" &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches
    ) {
      setTypedPlaceholder("");
      return;
    }

    let promptIdx = 0;
    let charIdx = 0;
    let deleting = false;
    let pauseTicks = 0;

    const timer = window.setInterval(() => {
      const target = SURPRISE_PROMPTS[promptIdx];
      if (pauseTicks > 0) {
        pauseTicks -= 1;
        return;
      }
      if (!deleting) {
        charIdx = Math.min(target.length, charIdx + 2);
        setTypedPlaceholder(target.slice(0, charIdx));
        if (charIdx >= target.length) {
          deleting = true;
          pauseTicks = 28;
        }
      } else {
        charIdx = Math.max(0, charIdx - 3);
        setTypedPlaceholder(target.slice(0, charIdx));
        if (charIdx === 0) {
          deleting = false;
          promptIdx = (promptIdx + 1) % SURPRISE_PROMPTS.length;
          pauseTicks = 6;
        }
      }
    }, 45);

    return () => window.clearInterval(timer);
  }, [heroPrompt, composerMode]);

  const scrollContainerRef = useRef<HTMLDivElement>(null);
  const promptInputRef = useRef<HTMLTextAreaElement>(null);

  const setContainerRef = (node: HTMLDivElement | null) => {
    scrollContainerRef.current = node;
    if (node && node !== scrollRoot) {
      setScrollRoot(node);
    }
  };

  const handleScroll = () => {
    const el = scrollContainerRef.current;
    if (!el) return;
    const maxScroll = el.scrollHeight - el.clientHeight;
    setScrollProgress(maxScroll > 0 ? Math.min(1, el.scrollTop / maxScroll) : 0);
  };

  const activeMode =
    COMPOSER_MODES.find((m) => m.id === composerMode) ?? COMPOSER_MODES[0];
  const healthyShards = shards.filter((s) => s.healthy).length;
  void cacheStats;

  const visibleRecentApps = useMemo(
    () => apps.filter((a) => !dismissedAppIds.includes(a.id)).slice(0, 3),
    [apps, dismissedAppIds],
  );

  const filteredTemplates = useMemo(() => {
    const list =
      templateCategory === "All"
        ? INSPIRATION_PROMPTS
        : INSPIRATION_PROMPTS.filter((t) => t.category === templateCategory);
    return list.slice(0, 6);
  }, [templateCategory]);

  const launchPrompt = async (promptText: string, mode: ChatMode = composerMode) => {
    const trimmed = promptText.trim();
    if (!trimmed || launching) return;
    setLaunching(true);
    try {
      await onCreateApp({
        prompt: trimmed,
        model: selectedModel,
        poolId: null,
        capabilities: ["Streaming", "ToolsAndCode"],
        mode,
      });
    } finally {
      setLaunching(false);
    }
  };

  const handleHeroKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if ((e.metaKey || e.ctrlKey) && e.key === "Enter") {
      e.preventDefault();
      void launchPrompt(heroPrompt);
    }
  };

  const populateHeroPrompt = (text: string) => {
    setHeroPrompt(text);
    scrollContainerRef.current?.scrollTo({ top: 0, behavior: "smooth" });
    window.setTimeout(() => promptInputRef.current?.focus(), 120);
  };

  return (
    <div
      ref={setContainerRef}
      onScroll={handleScroll}
      className="h-screen w-screen overflow-y-auto bg-background text-foreground scroll-smooth"
    >
      {/* Top Sticky Bar */}
      <header className="sticky top-0 z-30 border-b border-border/80 bg-background/85 backdrop-blur-md">
        <div
          aria-hidden="true"
          style={{ transform: `scaleX(${scrollProgress})` }}
          className="h-0.5 w-full origin-left bg-gradient-to-r from-primary via-violet-500 to-cyan-400 transition-transform duration-75"
        />
        <div className="mx-auto flex h-14 max-w-6xl items-center justify-between gap-4 px-4 sm:px-6">
          <div className="flex items-center gap-6">
            <Link
              to={APP_ROUTES.landing}
              className="flex items-center gap-2.5 text-foreground hover:opacity-90 transition-opacity focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring rounded-md"
            >
              <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-primary text-primary-foreground shadow-xs">
                <Layers className="h-4 w-4" aria-hidden="true" />
              </div>
              <div className="leading-none">
                <span className="text-sm font-semibold tracking-tight">
                  GALXAI
                </span>
                <span className="hidden sm:inline ml-2 text-[11px] font-medium text-muted-foreground">
                  Agent Studio
                </span>
              </div>
            </Link>

            <nav
              aria-label="Landing navigation"
              className="hidden md:flex items-center gap-5 text-xs font-medium text-muted-foreground"
            >
              <a
                href="#agent-flow"
                className="hover:text-foreground transition-colors"
              >
                How it works
              </a>
              <a
                href="#offers"
                className="hover:text-foreground transition-colors"
              >
                Offers
              </a>
              <a
                href="#templates"
                className="hover:text-foreground transition-colors"
              >
                Templates
              </a>
              <a
                href="#trust"
                className="hover:text-foreground transition-colors"
              >
                Trust
              </a>
            </nav>
          </div>

          <div className="flex items-center gap-2">
            <Badge
              variant={connectionStatus === "live" ? "success" : "default"}
              className="hidden lg:inline-flex items-center gap-1.5"
            >
              <Activity className="h-3 w-3" aria-hidden="true" />
              <span>
                {connectionStatus === "live" ? "Live Fabric" : "Simulation"}
              </span>
            </Badge>

            <button
              type="button"
              onClick={onOpenCommandPalette}
              aria-label="Open command palette"
              title="Command Palette (⌘K)"
              className="hidden sm:flex items-center gap-1.5 rounded-lg border border-border bg-card px-2.5 py-1.5 text-xs text-muted-foreground hover:text-foreground transition-colors cursor-pointer"
            >
              <Search className="h-3.5 w-3.5" aria-hidden="true" />
              <kbd className="font-mono text-[10px]">⌘K</kbd>
            </button>

            <button
              type="button"
              onClick={onToggleTheme}
              aria-label="Toggle theme"
              className="flex h-8 w-8 items-center justify-center rounded-lg border border-border bg-card text-muted-foreground hover:text-foreground transition-colors cursor-pointer"
            >
              {theme === "dark" ? (
                <Sun className="h-4 w-4" aria-hidden="true" />
              ) : (
                <Moon className="h-4 w-4" aria-hidden="true" />
              )}
            </button>

            <Link
              to={APP_ROUTES.studio}
              className="inline-flex h-8 items-center gap-1.5 rounded-lg bg-primary px-3 text-xs font-medium text-primary-foreground shadow-xs hover:opacity-90 transition-opacity"
            >
              <span>Open Studio</span>
              <ArrowRight className="h-3.5 w-3.5" aria-hidden="true" />
            </Link>

            <button
              type="button"
              onClick={() => setMobileNavOpen((v) => !v)}
              aria-expanded={mobileNavOpen}
              aria-controls="landing-mobile-nav"
              aria-label={mobileNavOpen ? "Close menu" : "Open menu"}
              className="flex md:hidden h-8 w-8 items-center justify-center rounded-lg border border-border bg-card text-foreground cursor-pointer"
            >
              {mobileNavOpen ? (
                <X className="h-4 w-4" aria-hidden="true" />
              ) : (
                <Menu className="h-4 w-4" aria-hidden="true" />
              )}
            </button>
          </div>
        </div>

        {/* Mobile Drawer (< md) */}
        {mobileNavOpen && (
          <nav
            id="landing-mobile-nav"
            aria-label="Mobile landing navigation"
            className="md:hidden border-t border-border bg-background px-4 py-3 space-y-1.5 text-xs font-medium"
          >
            {[
              { label: "How it works", href: "#agent-flow" },
              { label: "Offers", href: "#offers" },
              { label: "Templates", href: "#templates" },
              { label: "Trust", href: "#trust" },
            ].map((item) => (
              <a
                key={item.label}
                href={item.href}
                onClick={() => setMobileNavOpen(false)}
                className="block rounded-lg px-2.5 py-2 text-muted-foreground hover:bg-muted/60 hover:text-foreground"
              >
                {item.label}
              </a>
            ))}
            <div className="pt-1.5 border-t border-border/60 grid grid-cols-2 gap-1.5">
              <Link
                to={APP_ROUTES.studio}
                onClick={() => setMobileNavOpen(false)}
                className="rounded-lg bg-primary px-2.5 py-2 text-center text-primary-foreground"
              >
                Open Studio
              </Link>
              <Link
                to={APP_ROUTES.settings}
                onClick={() => setMobileNavOpen(false)}
                className="rounded-lg border border-border px-2.5 py-2 text-center text-foreground"
              >
                Settings
              </Link>
            </div>
          </nav>
        )}
      </header>

      <main>
        {/* Replit-style Prompt-First Hero */}
        <section className="relative overflow-hidden border-b border-border/60 bg-gradient-to-b from-primary/[0.06] via-background to-background">
          <div
            aria-hidden="true"
            className="pointer-events-none absolute inset-x-0 top-0 h-80 opacity-20 dark:opacity-30"
          >
            <img
              src="/images/hero-fabric.jpg"
              alt=""
              className="h-full w-full object-cover [mask-image:linear-gradient(to_bottom,black_20%,transparent_100%)]"
            />
          </div>
          <div
            aria-hidden="true"
            className="animate-galxai-aurora pointer-events-none absolute -top-24 left-1/4 h-72 w-72 rounded-full bg-primary/15 blur-3xl"
          />
          <div
            aria-hidden="true"
            className="animate-galxai-float pointer-events-none absolute top-12 right-1/4 h-56 w-56 rounded-full bg-cyan-400/10 blur-3xl"
          />
          <div className="relative mx-auto max-w-5xl px-4 py-14 sm:px-6 sm:py-20">
            <div className="mx-auto max-w-3xl text-center space-y-5">
              <a
                href="#agent-flow"
                className="group animate-galxai-float inline-flex items-center gap-2 rounded-full border border-border bg-card/95 px-2.5 py-1 text-xs font-medium text-muted-foreground shadow-2xs hover:border-primary/40 hover:text-foreground transition-colors"
              >
                <span className="inline-flex items-center gap-1 rounded-full bg-primary/12 px-2 py-0.5 text-[10px] font-semibold text-primary">
                  <span className="h-1.5 w-1.5 rounded-full bg-primary animate-pulse" />
                  Live
                </span>
                <span>Think it, describe it, see it come alive</span>
                <ArrowRight
                  className="h-3 w-3 transition-transform duration-200 group-hover:translate-x-0.5"
                  aria-hidden="true"
                />
              </a>

              <h1 className="text-3xl sm:text-5xl font-semibold tracking-tight text-foreground leading-[1.12]">
                Describe what you imagine. Watch software come alive.
              </h1>

              <p className="mx-auto max-w-2xl text-sm sm:text-base text-muted-foreground leading-relaxed">
                From a single sentence to a living, interactive product. GALXAI
                understands your intent, crafts the experience in real time, and
                lets you shape every detail with a click.
              </p>

              {/* Replit-style Multi-Line Prompt Composer */}
              <div className="relative mx-auto max-w-2xl">
                <div
                  aria-hidden="true"
                  className="animate-galxai-aurora pointer-events-none absolute -inset-4 -z-10 rounded-3xl bg-gradient-to-r from-primary/25 via-violet-500/20 to-cyan-400/25 blur-2xl opacity-80 dark:opacity-60"
                />
                <div
                  aria-hidden="true"
                  className="pointer-events-none absolute -inset-px -z-10 rounded-2xl bg-gradient-to-r from-primary/30 via-violet-500/25 to-cyan-400/30 opacity-60"
                />
                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    void launchPrompt(heroPrompt);
                  }}
                  className="rounded-2xl border border-border bg-card/95 p-3 text-left shadow-md backdrop-blur-xs focus-within:border-ring focus-within:ring-2 focus-within:ring-ring/15"
                >
                  <div className="mb-2 flex items-center justify-between gap-2">
                    <div
                      role="group"
                      aria-label="Agent mode"
                      className="inline-flex items-center rounded-lg border border-border bg-background p-0.5"
                    >
                      {COMPOSER_MODES.map((m) => {
                        const Icon = m.icon;
                        const active = composerMode === m.id;
                        return (
                          <button
                            key={m.id}
                            type="button"
                            onClick={() => setComposerMode(m.id)}
                            aria-pressed={active}
                            className={cn(
                              "inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition-colors cursor-pointer",
                              active
                                ? "bg-primary/12 text-primary"
                                : "text-muted-foreground hover:text-foreground",
                            )}
                          >
                            <Icon className="h-3.5 w-3.5" aria-hidden="true" />
                            <span>{m.label}</span>
                          </button>
                        );
                      })}
                    </div>
                    <div className="flex items-center gap-2">
                      <button
                        type="button"
                        onClick={() => {
                          const currentIdx = SURPRISE_PROMPTS.indexOf(heroPrompt);
                          const next =
                            SURPRISE_PROMPTS[
                              (currentIdx + 1) % SURPRISE_PROMPTS.length
                            ];
                          populateHeroPrompt(next);
                        }}
                        className="inline-flex items-center gap-1 rounded-md border border-border bg-background px-2 py-1 text-[11px] font-medium text-muted-foreground hover:border-primary/40 hover:text-foreground transition-colors cursor-pointer"
                      >
                        <Sparkles className="h-3 w-3 text-primary" aria-hidden="true" />
                        <span>Surprise me</span>
                      </button>
                      <span className="hidden sm:inline text-[11px] text-muted-foreground">
                        ⌘↵ to launch
                      </span>
                    </div>
                  </div>

                  <textarea
                    ref={promptInputRef}
                    rows={3}
                    value={heroPrompt}
                    onChange={(e) => setHeroPrompt(e.target.value)}
                    onKeyDown={handleHeroKeyDown}
                    placeholder={
                      composerMode === "build" && typedPlaceholder
                        ? `${typedPlaceholder}|`
                        : activeMode.placeholder
                    }
                    aria-label="Quick launch app prompt"
                    className="w-full resize-none bg-transparent px-1 py-1.5 text-sm text-foreground placeholder:text-muted-foreground/70 focus:outline-none"
                  />

                  <div className="mt-2 flex flex-wrap items-center justify-between gap-2 border-t border-border/60 pt-2.5">
                    <div className="flex flex-wrap items-center gap-2">
                      <div className="flex items-center gap-1 rounded-lg border border-border bg-background px-2 py-1 text-xs">
                        <Cpu
                          className="h-3.5 w-3.5 text-muted-foreground"
                          aria-hidden="true"
                        />
                        <select
                          aria-label="Hero model selector"
                          value={selectedModel}
                          onChange={(e) => setSelectedModel(e.target.value)}
                          className="bg-transparent text-foreground focus:outline-none cursor-pointer"
                        >
                          {MODELS.map((m) => (
                            <option key={m.id} value={m.id}>
                              {m.label}
                            </option>
                          ))}
                        </select>
                      </div>
                    </div>

                    <Button
                      type="submit"
                      size="md"
                      disabled={!heroPrompt.trim() || launching}
                      className="group shadow-sm hover:shadow-md transition-all"
                    >
                      <Zap className="h-3.5 w-3.5" aria-hidden="true" />
                      <span>{launching ? "Synthesizing…" : activeMode.cta}</span>
                      <ArrowRight
                        className="h-3.5 w-3.5 transition-transform duration-200 group-hover:translate-x-0.5"
                        aria-hidden="true"
                      />
                    </Button>
                  </div>
                </form>
              </div>

              {/* Hero Primary & Secondary CTAs */}
              <div className="flex flex-wrap items-center justify-center gap-3 pt-1">
                <Link
                  to={APP_ROUTES.studio}
                  className="group inline-flex h-9 items-center gap-2 rounded-lg bg-primary px-4 text-xs font-semibold text-primary-foreground shadow-sm hover:opacity-95 transition-all"
                >
                  <Sparkles className="h-3.5 w-3.5" aria-hidden="true" />
                  <span>Start building free</span>
                  <ArrowRight
                    className="h-3.5 w-3.5 transition-transform duration-200 group-hover:translate-x-0.5"
                    aria-hidden="true"
                  />
                </Link>
                <a
                  href="#offers"
                  className="inline-flex h-9 items-center gap-2 rounded-lg border border-border bg-card/90 px-4 text-xs font-medium text-foreground hover:border-primary/40 hover:bg-muted/60 transition-colors"
                >
                  <span>Explore platform offers</span>
                </a>
              </div>

              {/* Hero Trust Signals */}
              <div className="flex flex-wrap items-center justify-center gap-x-5 gap-y-1.5 pt-1 text-[11px] text-muted-foreground">
                <span className="inline-flex items-center gap-1.5">
                  <Sparkles className="h-3.5 w-3.5 text-primary" aria-hidden="true" />
                  Instant live preview
                </span>
                <span className="inline-flex items-center gap-1.5">
                  <MousePointerClick className="h-3.5 w-3.5 text-primary" aria-hidden="true" />
                  Click-to-edit any detail
                </span>
                <span className="inline-flex items-center gap-1.5">
                  <ShieldCheck className="h-3.5 w-3.5 text-emerald-500" aria-hidden="true" />
                  Private by default
                </span>
                <span className="inline-flex items-center gap-1.5">
                  <Globe className="h-3.5 w-3.5 text-emerald-500" aria-hidden="true" />
                  Publish in one click
                </span>
              </div>

              {/* Quick-fill Idea Chips */}
              <div className="flex flex-wrap items-center justify-center gap-2 pt-1">
                {QUICK_IDEAS.map((idea) => (
                  <button
                    key={idea}
                    type="button"
                    onClick={() => populateHeroPrompt(idea)}
                    className="rounded-full border border-border bg-card px-3 py-1 text-[11px] font-medium text-muted-foreground hover:border-primary/40 hover:text-foreground transition-colors cursor-pointer"
                  >
                    {idea}
                  </button>
                ))}
              </div>
            </div>

            {/* Creative Momentum Strip */}
            <div className="mx-auto mt-12 grid max-w-4xl grid-cols-2 gap-3 sm:grid-cols-4">
              {[
                { label: "Idea to live app", value: "Seconds" },
                { label: "Visual refinement", value: "1 click" },
                { label: "Creative memory", value: "Always on" },
                { label: "Studio apps", value: String(apps.length) },
              ].map((stat) => (
                <div
                  key={stat.label}
                  className="rounded-xl border border-border bg-card p-4"
                >
                  <div className="text-[11px] font-medium text-muted-foreground">
                    {stat.label}
                  </div>
                  <div className="mt-1 text-xl font-semibold tracking-tight tabular-nums">
                    {stat.value}
                  </div>
                </div>
              ))}
            </div>
          </div>
        </section>

        {/* Startup Callouts: Old Way vs GALXAI Way + Built-For Bento */}
        <StartupCalloutsBand scrollRoot={scrollRoot} />

        {/* Scroll-Populated Platform Offers with Custom Artwork */}
        <PlatformOffersBand scrollRoot={scrollRoot} />

        {/* Interactive Agent -> Live App Showcase */}
        <RevealOnScroll root={scrollRoot}>
          <AgentFlowShowcase onLaunchPrompt={(p) => void launchPrompt(p, "build")} />
        </RevealOnScroll>

        {/* Recent Workspace Apps */}
        {visibleRecentApps.length > 0 && (
          <section className="mx-auto max-w-6xl px-4 py-10 sm:px-6 border-t border-border/60">
            <div className="flex items-center justify-between gap-2 mb-4">
              <div className="flex items-center gap-2">
                <History className="h-4 w-4 text-primary" aria-hidden="true" />
                <h2 className="text-base font-semibold tracking-tight">
                  Jump Back Into Recent Apps
                </h2>
              </div>
              <Link
                to={APP_ROUTES.studio}
                className="text-xs font-medium text-primary hover:underline"
              >
                View all in Studio →
              </Link>
            </div>
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
              {visibleRecentApps.map((app) => (
                <div
                  key={app.id}
                  className="group flex flex-col justify-between rounded-xl border border-border bg-card p-4 hover:border-primary/40 hover:shadow-xs transition-all"
                >
                  <button
                    type="button"
                    onClick={() => onOpenApp(app.id)}
                    className="text-left cursor-pointer"
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="text-sm font-semibold text-foreground truncate group-hover:text-primary transition-colors">
                        {app.name}
                      </span>
                      <Badge variant="default">v{app.activeVersion}</Badge>
                    </div>
                    <p className="mt-1.5 text-xs text-muted-foreground line-clamp-2">
                      {app.description}
                    </p>
                  </button>
                  <div className="mt-3 pt-2.5 border-t border-border/60 flex items-center justify-between text-[11px] text-muted-foreground">
                    <span className="font-mono">{app.model}</span>
                    <div className="flex items-center gap-2">
                      <span>{formatRelativeTime(app.updated_at)}</span>
                      <button
                        type="button"
                        onClick={() => {
                          if (onDeleteApp) {
                            onDeleteApp(app.id);
                          } else {
                            setDismissedAppIds((prev) => [...prev, app.id]);
                          }
                        }}
                        aria-label={`Delete ${app.name}`}
                        className="rounded p-1 text-muted-foreground hover:text-destructive hover:bg-muted/60 transition-colors cursor-pointer"
                      >
                        <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />
                      </button>
                    </div>
                  </div>
                </div>
              ))}
            </div>
          </section>
        )}

        {/* Starter Templates */}
        <LandingTemplatesBand
          scrollRoot={scrollRoot}
          categories={TEMPLATE_CATEGORIES}
          activeCategory={templateCategory}
          onSelectCategory={setTemplateCategory}
          templates={filteredTemplates}
          onLaunchTemplate={(tpl) =>
            void onCreateApp({
              prompt: tpl.prompt,
              model: tpl.model,
              poolId: tpl.poolId ?? null,
              capabilities: tpl.capabilities,
              mode: "build",
            })
          }
          onCustomizeTemplate={populateHeroPrompt}
        />

        {/* 3-Step Execution Pipeline */}
        {/* 3-Step Execution Pipeline & Capabilities */}
        <LandingCapabilitiesBand scrollRoot={scrollRoot} />

        {/* Trust, Security & Support */}
        <TrustSupportBand
          scrollRoot={scrollRoot}
          connectionStatus={connectionStatus}
        />

        {/* Closing CTA Band */}
        <section className="border-t border-border/60 py-14">
          <div className="mx-auto max-w-5xl px-4 sm:px-6">
            <RevealOnScroll root={scrollRoot} variant="scale">
              <div className="group relative overflow-hidden rounded-2xl border border-border bg-slate-950 px-6 py-12 text-center text-white shadow-md">
                <img
                  src="/images/hero-fabric.jpg"
                  alt=""
                  aria-hidden="true"
                  className="pointer-events-none absolute inset-0 h-full w-full object-cover opacity-35 transition-transform duration-700 group-hover:scale-105"
                />
                <div
                  aria-hidden="true"
                  className="pointer-events-none absolute inset-0 -translate-x-full bg-gradient-to-r from-transparent via-white/10 to-transparent transition-transform duration-1000 group-hover:translate-x-full"
                />
                <div className="pointer-events-none absolute inset-0 bg-gradient-to-t from-slate-950/90 via-slate-950/60 to-slate-950/75" />
                <div className="relative mx-auto max-w-2xl space-y-4">
                  <Badge variant="primary">Sovereign Inference Fabric</Badge>
                  <h2 className="text-2xl sm:text-3xl font-semibold tracking-tight">
                    Ready to build your next app?
                  </h2>
                  <p className="mx-auto max-w-xl text-sm text-slate-300">
                    Launch the App Studio to build from a blank prompt, or
                    connect your live GALXAI Axum endpoint in Settings.
                  </p>
                  <div className="flex flex-wrap items-center justify-center gap-3 pt-2">
                    <Link
                      to={APP_ROUTES.studio}
                      className="group inline-flex h-10 items-center gap-2 rounded-lg bg-primary px-5 text-xs font-semibold text-primary-foreground shadow-sm hover:opacity-95 transition-all"
                    >
                      <Sparkles className="h-3.5 w-3.5" aria-hidden="true" />
                      <span>Launch App Studio</span>
                      <ArrowRight
                        className="h-3.5 w-3.5 transition-transform duration-200 group-hover:translate-x-0.5"
                        aria-hidden="true"
                      />
                    </Link>
                    <Link
                      to={APP_ROUTES.settings}
                      className="inline-flex h-10 items-center gap-2 rounded-lg border border-white/20 bg-white/10 px-5 text-xs font-medium text-white backdrop-blur-xs hover:bg-white/15 transition-colors"
                    >
                      <ShieldCheck className="h-3.5 w-3.5" aria-hidden="true" />
                      <span>Configure Live API</span>
                    </Link>
                  </div>
                </div>
              </div>
            </RevealOnScroll>
          </div>
        </section>
      </main>

      <SiteFooter
        connectionStatus={connectionStatus}
        healthyShards={healthyShards}
        totalShards={shards.length}
        theme={theme}
        onToggleTheme={onToggleTheme}
        onOpenCommandPalette={onOpenCommandPalette}
        scrollContainerRef={scrollContainerRef}
      />
    </div>
  );
}
