// [LAYER: UI]
import { useEffect, useRef, useState } from "react";
import {
  ArrowRight,
  CheckCircle2,
  Eye,
  MousePointerClick,
  Plus,
  RotateCcw,
  Sparkles,
  Wand2,
} from "lucide-react";
import { Badge } from "@/components/ui/Badge";
import { cn } from "@/lib/utils";

interface AgentFlowShowcaseProps {
  onLaunchPrompt: (prompt: string) => void;
}

type ShowcaseTab = "preview" | "visual-edit" | "memory";

interface Scenario {
  id: string;
  label: string;
  urlPath: string;
  prompt: string;
  durationLabel: string;
  moments: string[];
  memoryNotes: string[];
  previewTitle: string;
  previewBadge: string;
  previewRows: { title: string; meta: string; status: string }[];
}

const SCENARIOS: Scenario[] = [
  {
    id: "kanban",
    label: "Sprint Board",
    urlPath: "galxai.app/sprint-board",
    prompt:
      "Create a calm, fast sprint board with To Do, In Progress, and Done columns, priority pills, and a quick-add modal.",
    durationLabel: "Created in 3s",
    moments: [
      "Understood workflow & visual rhythm",
      "Crafted interactive columns, filters, and dark mode",
      "Made every card clickable for instant refinement",
    ],
    memoryNotes: [
      "Prefers clean, airy spacing with subtle borders",
      "Keep primary actions high-contrast and keyboard-friendly",
      "Automatically syncs light and dark themes",
    ],
    previewTitle: "Q4 Product Sprint",
    previewBadge: "Live & Interactive",
    previewRows: [
      { title: "Launch interactive onboarding", meta: "High priority · Design", status: "Done" },
      { title: "Refine mobile gesture flow", meta: "Medium · Experience", status: "In Progress" },
      { title: "Add team share links", meta: "High · Growth", status: "Up Next" },
    ],
  },
  {
    id: "telemetry",
    label: "Pulse Studio",
    urlPath: "galxai.app/pulse-studio",
    prompt:
      "Design an executive pulse dashboard showing live customer momentum, active regions, and conversion highlights.",
    durationLabel: "Created in 2.8s",
    moments: [
      "Structured clear hierarchy for at-a-glance reading",
      "Added live-feeling KPI cards and regional highlights",
      "Tuned typography and contrast for effortless scanning",
    ],
    memoryNotes: [
      "Use tabular numerals for clean metric alignment",
      "Highlight positive momentum in emerald",
      "Keep navigation minimal and distraction-free",
    ],
    previewTitle: "Global Product Pulse",
    previewBadge: "Real-time View",
    previewRows: [
      { title: "Active workspaces today", meta: "+18.4% vs last week", status: "4,820" },
      { title: "Median time to first publish", meta: "Across all templates", status: "42 sec" },
      { title: "Customer satisfaction", meta: "Rolling 30-day score", status: "98.6%" },
    ],
  },
  {
    id: "launch",
    label: "Launch Page",
    urlPath: "galxai.app/launch-page",
    prompt:
      "Build a crisp product launch page with interactive pricing tiers, feature highlights, and an instant waitlist.",
    durationLabel: "Created in 2.4s",
    moments: [
      "Composed hero story, pricing, and waitlist capture",
      "Balanced whitespace and responsive mobile layout",
      "Ready to share with a single click",
    ],
    memoryNotes: [
      "Lead with clear human benefits over jargon",
      "Keep pricing transparent with 3 simple tiers",
      "Subtle hover lift on interactive cards",
    ],
    previewTitle: "Aurora Cloud Launch",
    previewBadge: "Ready to Share",
    previewRows: [
      { title: "Starter", meta: "Everything to explore & prototype", status: "Free" },
      { title: "Creator", meta: "Custom domains & unlimited history", status: "$24/mo" },
      { title: "Studio Team", meta: "Shared knowledge & team workspaces", status: "Custom" },
    ],
  },
];

type PreviewDensity = "crisp" | "vibrant" | "minimal";
type PreviewAccent = "violet" | "emerald" | "amber";

const ACCENT_STYLES: Record<
  PreviewAccent,
  { ring: string; tint: string; dot: string; label: string }
> = {
  violet: {
    ring: "border-violet-500/50 bg-violet-500/8 ring-2 ring-violet-500/15",
    tint: "text-violet-600 dark:text-violet-400",
    dot: "bg-violet-500",
    label: "Violet",
  },
  emerald: {
    ring: "border-emerald-500/50 bg-emerald-500/8 ring-2 ring-emerald-500/15",
    tint: "text-emerald-600 dark:text-emerald-400",
    dot: "bg-emerald-500",
    label: "Emerald",
  },
  amber: {
    ring: "border-amber-500/50 bg-amber-500/8 ring-2 ring-amber-500/15",
    tint: "text-amber-600 dark:text-amber-400",
    dot: "bg-amber-500",
    label: "Amber",
  },
};

export function AgentFlowShowcase({ onLaunchPrompt }: AgentFlowShowcaseProps) {
  const [scenarioId, setScenarioId] = useState<string>(SCENARIOS[0].id);
  const [activeTab, setActiveTab] = useState<ShowcaseTab>("preview");
  const [selectedRowIdx, setSelectedRowIdx] = useState<number>(1);
  const [polishedRows, setPolishedRows] = useState<Record<number, boolean>>({});
  const [density, setDensity] = useState<PreviewDensity>("crisp");
  const [accent, setAccent] = useState<PreviewAccent>("violet");
  const [customRowsByScenario, setCustomRowsByScenario] = useState<
    Record<string, { title: string; meta: string; status: string }[]>
  >({});
  const [toggledStatus, setToggledStatus] = useState<Record<string, boolean>>({});
  const [isSynthesizing, setIsSynthesizing] = useState<boolean>(false);
  const [visibleMoments, setVisibleMoments] = useState<number>(3);

  const scenario =
    SCENARIOS.find((s) => s.id === scenarioId) ?? SCENARIOS[0];
  const allRows = [
    ...scenario.previewRows,
    ...(customRowsByScenario[scenario.id] ?? []),
  ];
  const selectedRow = allRows[selectedRowIdx] ?? allRows[0];
  const accentStyle = ACCENT_STYLES[accent];

  const sectionRef = useRef<HTMLElement>(null);
  const hasAutoPlayedRef = useRef(false);

  const triggerMagicReplay = () => {
    setIsSynthesizing(true);
    setVisibleMoments(0);
  };

  useEffect(() => {
    const el = sectionRef.current;
    if (!el || hasAutoPlayedRef.current) return;
    if (
      typeof window !== "undefined" &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches
    ) {
      return;
    }
    if (typeof IntersectionObserver === "undefined") return;

    const observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (entry.isIntersecting && !hasAutoPlayedRef.current) {
            hasAutoPlayedRef.current = true;
            triggerMagicReplay();
            observer.disconnect();
            break;
          }
        }
      },
      { threshold: 0.25 },
    );

    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    if (!isSynthesizing) return;
    const t1 = window.setTimeout(() => setVisibleMoments(1), 140);
    const t2 = window.setTimeout(() => setVisibleMoments(2), 340);
    const t3 = window.setTimeout(() => {
      setVisibleMoments(3);
      setIsSynthesizing(false);
    }, 580);
    return () => {
      window.clearTimeout(t1);
      window.clearTimeout(t2);
      window.clearTimeout(t3);
    };
  }, [isSynthesizing]);

  const handleAddDemoItem = () => {
    const existingCount = (customRowsByScenario[scenario.id] ?? []).length;
    if (existingCount >= 2) return;
    const nextItem =
      scenario.id === "kanban"
        ? { title: "Share live preview link", meta: "Just added · Interactive", status: "Ready" }
        : scenario.id === "telemetry"
          ? { title: "Live cohort retention", meta: "+6.2% this week", status: "94.1%" }
          : { title: "Enterprise", meta: "Dedicated workspace & custom SLA", status: "Contact" };
    setCustomRowsByScenario((prev) => ({
      ...prev,
      [scenario.id]: [...(prev[scenario.id] ?? []), nextItem],
    }));
  };

  return (
    <section
      ref={sectionRef}
      id="agent-flow"
      aria-label="Interactive Intelligence Showcase"
      className="mx-auto max-w-6xl px-4 py-12 sm:px-6"
    >
      <div className="mb-6 flex flex-wrap items-center justify-between gap-3">
        <div>
          <div className="inline-flex items-center gap-1.5 text-xs font-medium text-primary">
            <Sparkles className="h-3.5 w-3.5" aria-hidden="true" />
            <span>The Magic of Intelligence</span>
          </div>
          <h2 className="mt-1 text-xl sm:text-2xl font-semibold tracking-tight">
            Watch a single thought become a living product
          </h2>
        </div>

        {/* Scenario Switcher */}
        <div
          role="group"
          aria-label="Showcase scenarios"
          className="flex flex-wrap items-center gap-1.5 rounded-xl border border-border bg-card p-1"
        >
          {SCENARIOS.map((item) => (
            <button
              key={item.id}
              type="button"
              onClick={() => {
                setScenarioId(item.id);
                setSelectedRowIdx(1);
                setPolishedRows({});
                triggerMagicReplay();
              }}
              aria-pressed={scenario.id === item.id}
              className={cn(
                "rounded-lg px-3 py-1.5 text-xs font-medium transition-colors cursor-pointer",
                scenario.id === item.id
                  ? "bg-primary text-primary-foreground shadow-2xs"
                  : "text-muted-foreground hover:text-foreground",
              )}
            >
              {item.label}
            </button>
          ))}
        </div>
      </div>

      {/* Browser Window Frame */}
      <div className="relative">
        <div
          aria-hidden="true"
          className="animate-galxai-aurora pointer-events-none absolute -inset-3 -z-10 rounded-3xl bg-gradient-to-r from-primary/15 via-violet-500/10 to-cyan-400/15 blur-2xl opacity-70"
        />
        <div className="overflow-hidden rounded-2xl border border-border bg-card shadow-md">
        {/* Window Chrome */}
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-border bg-muted/40 px-4 py-2.5">
          <div className="flex items-center gap-2">
            <span className="h-2.5 w-2.5 rounded-full bg-rose-400/80" />
            <span className="h-2.5 w-2.5 rounded-full bg-amber-400/80" />
            <span className="h-2.5 w-2.5 rounded-full bg-emerald-400/80" />
            <span className="ml-2 inline-flex items-center gap-1.5 rounded-md border border-border bg-background px-2.5 py-0.5 font-mono text-[11px] text-muted-foreground">
              <span
                aria-hidden="true"
                className="h-1.5 w-1.5 rounded-full bg-emerald-500 animate-pulse"
              />
              {scenario.urlPath}
            </span>
          </div>

          <div
            role="tablist"
            aria-label="Showcase experience tabs"
            className="flex items-center gap-1 rounded-lg border border-border bg-background p-0.5"
          >
            {(
              [
                { id: "preview", label: "Live Creation", icon: Eye },
                { id: "visual-edit", label: "Shape by Clicking", icon: MousePointerClick },
                { id: "memory", label: "Remembers Your Style", icon: Wand2 },
              ] as const
            ).map((tab) => {
              const Icon = tab.icon;
              return (
                <button
                  key={tab.id}
                  type="button"
                  role="tab"
                  aria-selected={activeTab === tab.id}
                  onClick={() => setActiveTab(tab.id)}
                  className={cn(
                    "inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-[11px] font-medium transition-colors cursor-pointer",
                    activeTab === tab.id
                      ? "bg-primary/12 text-primary"
                      : "text-muted-foreground hover:text-foreground",
                  )}
                >
                  <Icon className="h-3 w-3" aria-hidden="true" />
                  <span>{tab.label}</span>
                </button>
              );
            })}
          </div>
        </div>

        {/* Split Pane: Left = Creative Intent, Right = Living Experience */}
        <div className="grid grid-cols-1 lg:grid-cols-12">
          {/* Left: Prompt & Creative Synthesis */}
          <div className="lg:col-span-5 border-b lg:border-b-0 lg:border-r border-border p-5 space-y-4 bg-background/40">
            <div className="flex items-center justify-between gap-2">
              <div className="flex items-center gap-2">
                <span className="text-xs font-semibold text-foreground">
                  GALXAI Intelligence
                </span>
                <button
                  type="button"
                  onClick={triggerMagicReplay}
                  className="inline-flex items-center gap-1 rounded-md border border-border bg-card px-2 py-0.5 text-[10px] font-medium text-muted-foreground hover:border-primary/40 hover:text-foreground transition-colors cursor-pointer"
                >
                  <RotateCcw
                    className={cn(
                      "h-2.5 w-2.5",
                      isSynthesizing && "animate-spin text-primary",
                    )}
                    aria-hidden="true"
                  />
                  <span>Replay magic</span>
                </button>
              </div>
              <Badge variant={isSynthesizing ? "primary" : "success"}>
                {isSynthesizing ? "Synthesizing…" : scenario.durationLabel}
              </Badge>
            </div>

            <div className="rounded-xl border border-border bg-card p-3.5 text-xs text-foreground leading-relaxed">
              <div className="mb-1 text-[10px] font-medium uppercase tracking-wider text-muted-foreground">
                Your Idea
              </div>
              {scenario.prompt}
            </div>

            <div className="space-y-2.5">
              {scenario.moments.map((moment, idx) => {
                const revealed = idx < visibleMoments;
                return (
                  <div
                    key={moment}
                    className={cn(
                      "flex items-start gap-2 text-xs transition-all duration-300",
                      revealed
                        ? "opacity-100 translate-y-0 text-muted-foreground"
                        : "opacity-30 translate-y-1 text-muted-foreground/60",
                    )}
                  >
                    <CheckCircle2
                      className={cn(
                        "mt-0.5 h-3.5 w-3.5 shrink-0 transition-colors",
                        revealed ? "text-emerald-500" : "text-muted-foreground/40",
                      )}
                      aria-hidden="true"
                    />
                    <span>{moment}</span>
                  </div>
                );
              })}
            </div>

            <div className="pt-3 border-t border-border/60 flex items-center justify-between gap-2">
              <span className="text-[11px] text-muted-foreground">
                Ready to customize live
              </span>
              <button
                type="button"
                onClick={() => onLaunchPrompt(scenario.prompt)}
                className="group inline-flex items-center gap-1.5 rounded-lg bg-primary px-3.5 py-1.5 text-xs font-medium text-primary-foreground hover:opacity-90 transition-opacity cursor-pointer"
              >
                <span>Create this now</span>
                <ArrowRight
                  className="h-3.5 w-3.5 transition-transform duration-200 group-hover:translate-x-0.5"
                  aria-hidden="true"
                />
              </button>
            </div>
          </div>

          {/* Right: Living Preview / Click-to-Shape / Memory */}
          <div
            className={cn(
              "relative lg:col-span-7 p-5 transition-colors duration-300",
              density === "vibrant"
                ? "bg-gradient-to-br from-primary/[0.06] via-background to-violet-500/[0.05]"
                : density === "minimal"
                  ? "bg-background"
                  : "bg-muted/20",
            )}
          >
            {isSynthesizing && (
              <div
                aria-hidden="true"
                className="pointer-events-none absolute inset-x-0 top-0 h-0.5 overflow-hidden bg-primary/15"
              >
                <div className="h-full w-1/2 bg-gradient-to-r from-transparent via-primary to-transparent animate-galxai-shimmer" />
              </div>
            )}
            {activeTab === "preview" && (
              <div className="space-y-4">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <h3 className="text-sm font-semibold text-foreground">
                      {scenario.previewTitle}
                    </h3>
                    <p className="text-[11px] text-muted-foreground">
                      Click any item status to interact, or add a live element
                    </p>
                  </div>
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      onClick={handleAddDemoItem}
                      disabled={(customRowsByScenario[scenario.id] ?? []).length >= 2}
                      className="inline-flex items-center gap-1 rounded-lg border border-border bg-card px-2.5 py-1 text-[11px] font-medium text-foreground hover:border-primary/40 disabled:opacity-45 transition-colors cursor-pointer"
                    >
                      <Plus className="h-3 w-3 text-primary" aria-hidden="true" />
                      <span>Add item</span>
                    </button>
                    <Badge variant="default">{scenario.previewBadge}</Badge>
                  </div>
                </div>

                <div className="space-y-2">
                  {allRows.map((row, idx) => {
                    const rowKey = `${scenario.id}-${row.title}`;
                    const flipped = Boolean(toggledStatus[rowKey]);
                    return (
                      <div
                        key={row.title}
                        style={{ transitionDelay: `${idx * 60}ms` }}
                        className={cn(
                          "flex items-center justify-between rounded-xl border px-3.5 py-2.5 transition-all duration-300",
                          isSynthesizing
                            ? "opacity-45 translate-y-1"
                            : "opacity-100 translate-y-0",
                          density === "minimal"
                            ? "border-border/60 bg-transparent"
                            : "border-border bg-card hover:border-primary/35 hover:shadow-2xs",
                        )}
                      >
                        <div className="flex items-center gap-2.5">
                          <span
                            aria-hidden="true"
                            className={cn("h-2 w-2 rounded-full shrink-0", accentStyle.dot)}
                          />
                          <div>
                            <div className="text-xs font-medium text-foreground">
                              {row.title}
                            </div>
                            <div className="text-[11px] text-muted-foreground">
                              {row.meta}
                            </div>
                          </div>
                        </div>
                        <button
                          type="button"
                          onClick={() =>
                            setToggledStatus((prev) => ({
                              ...prev,
                              [rowKey]: !prev[rowKey],
                            }))
                          }
                          title="Click to toggle live state"
                          className="cursor-pointer"
                        >
                          <Badge variant={flipped || idx === 0 ? "success" : "default"}>
                            {flipped ? "Verified ✓" : row.status}
                          </Badge>
                        </button>
                      </div>
                    );
                  })}
                </div>
              </div>
            )}

            {activeTab === "visual-edit" && (
              <div className="space-y-4">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <span className="text-xs font-medium text-foreground">
                    Click any card, then restyle it live
                  </span>
                  <div className="flex items-center gap-1.5">
                    {(["crisp", "vibrant", "minimal"] as const).map((d) => (
                      <button
                        key={d}
                        type="button"
                        onClick={() => setDensity(d)}
                        aria-pressed={density === d}
                        className={cn(
                          "rounded-md border px-2 py-0.5 text-[10px] font-medium capitalize transition-colors cursor-pointer",
                          density === d
                            ? "border-primary bg-primary/12 text-primary"
                            : "border-border bg-card text-muted-foreground hover:text-foreground",
                        )}
                      >
                        {d}
                      </button>
                    ))}
                    {(Object.keys(ACCENT_STYLES) as PreviewAccent[]).map((key) => (
                      <button
                        key={key}
                        type="button"
                        onClick={() => setAccent(key)}
                        aria-label={`Accent ${ACCENT_STYLES[key].label}`}
                        aria-pressed={accent === key}
                        className={cn(
                          "h-5 w-5 rounded-full border flex items-center justify-center cursor-pointer transition-transform",
                          accent === key
                            ? "border-foreground scale-110"
                            : "border-border opacity-75 hover:opacity-100",
                        )}
                      >
                        <span className={cn("h-3 w-3 rounded-full", ACCENT_STYLES[key].dot)} />
                      </button>
                    ))}
                  </div>
                </div>

                <div className="space-y-2">
                  {allRows.map((row, idx) => {
                    const selected = idx === selectedRowIdx;
                    const polished = Boolean(polishedRows[idx]);
                    return (
                      <button
                        key={row.title}
                        type="button"
                        onClick={() => {
                          setSelectedRowIdx(idx);
                          setPolishedRows((prev) => ({
                            ...prev,
                            [idx]: !prev[idx],
                          }));
                        }}
                        className={cn(
                          "flex w-full items-center justify-between rounded-xl border px-3.5 py-2.5 text-left transition-all cursor-pointer",
                          selected
                            ? accentStyle.ring
                            : "border-border bg-card hover:border-primary/40",
                        )}
                      >
                        <div>
                          <div className={cn("text-xs font-medium", selected ? accentStyle.tint : "text-foreground")}>
                            {row.title}
                          </div>
                          <div className="text-[11px] text-muted-foreground">
                            {polished
                              ? `Styled with ${density} surface & ${accentStyle.label.toLowerCase()} accent`
                              : row.meta}
                          </div>
                        </div>
                        <Badge variant={polished ? "primary" : "default"}>
                          {polished ? "Refined ✨" : "Click to refine"}
                        </Badge>
                      </button>
                    );
                  })}
                </div>

                <div className="rounded-xl border border-primary/30 bg-primary/5 px-3 py-2 text-xs text-foreground">
                  <span className="font-semibold">Selected:</span> &ldquo;
                  {selectedRow.title}&rdquo; — live {density} style with{" "}
                  {accentStyle.label.toLowerCase()} highlight applied.
                </div>
              </div>
            )}

            {activeTab === "memory" && (
              <div className="space-y-3">
                <div className="flex items-center justify-between">
                  <span className="text-xs font-medium text-foreground">
                    Your Creative Memory
                  </span>
                  <Badge variant="success">Always in context</Badge>
                </div>
                <p className="text-xs text-muted-foreground leading-relaxed">
                  Share your brand voice, design taste, or reference files once.
                  Every new iteration remembers what matters to you.
                </p>
                <div className="space-y-2 pt-1">
                  {scenario.memoryNotes.map((note) => (
                    <div
                      key={note}
                      className="flex items-center gap-2.5 rounded-xl border border-border bg-card px-3.5 py-2.5 text-xs text-foreground"
                    >
                      <Wand2
                        className="h-3.5 w-3.5 shrink-0 text-primary"
                        aria-hidden="true"
                      />
                      <span>{note}</span>
                    </div>
                  ))}
                </div>
              </div>
            )}
          </div>
        </div>
        </div>
      </div>
    </section>
  );
}
