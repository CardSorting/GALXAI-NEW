// [LAYER: UI]
import {
  BookOpen,
  Code2,
  Globe,
  Layers,
  MousePointerClick,
  Sparkles,
} from "lucide-react";
import { RevealOnScroll } from "@/components/landing/RevealOnScroll";

const WORKFLOW_STEPS = [
  {
    step: "01",
    title: "Scaffold on HEAV3NS-PRESS",
    desc: "Start from a prompt or CMS template. GALXAI locks press.runtime.json so the HEAV3NS-PRESS core stays immutable.",
    tag: "Core",
  },
  {
    step: "02",
    title: "Customize with HEAV3NS-MICRO",
    desc: "Publish page edits, new routes, and visual theme tokens into src/micro/pages.ts without touching the core runtime.",
    tag: "Micro",
  },
  {
    step: "03",
    title: "Ship React + TypeScript",
    desc: "Preview your typed React client live, save milestone snapshots, and publish directly to HEAV3NS-PRESS.",
    tag: "Publish",
  },
] as const;

const CAPABILITIES = [
  {
    icon: Sparkles,
    title: "Single-Task CMS Container",
    desc: "Focused exclusively on maintainable CMS publishing with HEAV3NS-PRESS as the sole publishable target.",
  },
  {
    icon: MousePointerClick,
    title: "HEAV3NS-MICRO Live Edits",
    desc: "Click any element or describe a page update—HEAV3NS-MICRO applies changes without mutating core runtime files.",
  },
  {
    icon: Code2,
    title: "Modern React + TypeScript",
    desc: "Client-side CMS pages are clean, typed React 19 + TypeScript components you can inspect and customize anytime.",
  },
  {
    icon: Layers,
    title: "Immutable Core Protection",
    desc: "press.runtime.json is locked read-only in the editor so updates never destabilize CAS, WAL, or syndication.",
  },
  {
    icon: BookOpen,
    title: "Remembers Your Brand",
    desc: "Keep your editorial voice, design tokens, and reference files in Project Knowledge across every HEAV3NS-MICRO update.",
  },
  {
    icon: Globe,
    title: "One-Click HEAV3NS-PRESS Publish",
    desc: "Deploy your React + TypeScript CMS snapshot to HEAV3NS-PRESS with visibility controls and revision tracking.",
  },
] as const;

interface LandingCapabilitiesBandProps {
  scrollRoot: HTMLElement | null;
}

export function LandingCapabilitiesBand({
  scrollRoot,
}: LandingCapabilitiesBandProps) {
  return (
    <>
      {/* 3-Step Execution Pipeline */}
      <section
        id="architecture"
        className="mx-auto max-w-6xl px-4 py-14 sm:px-6"
      >
        <div className="mb-8 max-w-2xl">
          <h2 className="text-xl sm:text-2xl font-semibold tracking-tight">
            From a spark of intent to a living product in three beats
          </h2>
          <p className="mt-1.5 text-sm text-muted-foreground">
            Describe what you envision, watch every interaction materialize, and
            refine it effortlessly in real time.
          </p>
        </div>

        <div className="grid grid-cols-1 gap-4 md:grid-cols-3">
          {WORKFLOW_STEPS.map((item, idx) => (
            <RevealOnScroll
              key={item.step}
              root={scrollRoot}
              delayMs={idx * 100}
              className="h-full"
            >
              <div className="h-full space-y-3 rounded-xl border border-border bg-card p-5 transition-all duration-300 hover:-translate-y-0.5 hover:border-primary/40 hover:shadow-sm">
                <div className="flex items-center justify-between">
                  <span className="font-mono text-xs font-semibold text-primary">
                    STEP {item.step}
                  </span>
                  <span className="inline-flex items-center gap-1 rounded bg-muted px-2 py-0.5 font-mono text-[10px] text-muted-foreground">
                    <Sparkles className="h-3 w-3" aria-hidden="true" />
                    {item.tag}
                  </span>
                </div>
                <h3 className="text-sm font-semibold text-foreground">
                  {item.title}
                </h3>
                <p className="text-xs leading-relaxed text-muted-foreground">
                  {item.desc}
                </p>
              </div>
            </RevealOnScroll>
          ))}
        </div>
      </section>

      {/* Platform Capabilities Grid */}
      <section
        id="capabilities"
        className="border-t border-border/60 bg-muted/25 py-14"
      >
        <div className="mx-auto max-w-6xl px-4 sm:px-6">
          <div className="mb-8 max-w-2xl">
            <h2 className="text-xl sm:text-2xl font-semibold tracking-tight">
              Everything you need to bring ideas to life
            </h2>
            <p className="mt-2 text-sm text-muted-foreground">
              Prompt-to-production intelligence designed to feel effortless from
              first spark to live launch.
            </p>
          </div>

          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
            {CAPABILITIES.map((cap) => {
              const Icon = cap.icon;
              return (
                <div
                  key={cap.title}
                  className="space-y-2.5 rounded-xl border border-border bg-card p-5"
                >
                  <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-primary/10 text-primary">
                    <Icon className="h-4 w-4" aria-hidden="true" />
                  </div>
                  <h3 className="text-sm font-semibold text-foreground">
                    {cap.title}
                  </h3>
                  <p className="text-xs leading-relaxed text-muted-foreground">
                    {cap.desc}
                  </p>
                </div>
              );
            })}
          </div>
        </div>
      </section>
    </>
  );
}

