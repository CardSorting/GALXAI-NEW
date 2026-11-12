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
    title: "Share a thought or reference",
    desc: "Start with a single sentence, drop in notes or an image, and tell GALXAI the feel you want.",
    tag: "Spark",
  },
  {
    step: "02",
    title: "Watch it materialize live",
    desc: "Layout, interactions, and styling appear in real time inside an interactive preview you can use right away.",
    tag: "Create",
  },
  {
    step: "03",
    title: "Shape every detail & publish",
    desc: "Click any element on screen to refine it, save milestone snapshots, and share a live link in one click.",
    tag: "Share",
  },
] as const;

const CAPABILITIES = [
  {
    icon: Sparkles,
    title: "Instant Live Creation",
    desc: "Go from a rough idea to a responsive, interactive web app in seconds without setup friction.",
  },
  {
    icon: MousePointerClick,
    title: "Click-to-Shape Visual Edit",
    desc: "Point at any button, card, or section in the live preview and describe how you want it to change.",
  },
  {
    icon: BookOpen,
    title: "Remembers Your Vision",
    desc: "Keep your brand voice, design taste, and reference files in context across every iteration.",
  },
  {
    icon: Layers,
    title: "Milestone History",
    desc: "Explore boldly—every step is saved so you can bookmark favorites and restore any version safely.",
  },
  {
    icon: Code2,
    title: "Clean, Editable Code",
    desc: "Pop open the full source code anytime to inspect, tweak, or export what intelligence built for you.",
  },
  {
    icon: Globe,
    title: "One-Click Live Sharing",
    desc: "Publish your creation to a shareable link with custom visibility whenever you are ready.",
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

