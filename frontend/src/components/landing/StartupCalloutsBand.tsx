// [LAYER: UI]
import { Link } from "react-router-dom";
import { ArrowRight, Check, Minus, Sparkles } from "lucide-react";
import { RevealOnScroll } from "@/components/landing/RevealOnScroll";
import { APP_ROUTES } from "@/lib/routes";

interface StartupCalloutsBandProps {
  scrollRoot?: Element | null;
}

const OLD_WAY = [
  "Generic 'build any app' generators that sprawl into unmaintainable spaghetti",
  "Editing core CMS runtime files just to publish a page or theme tweak",
  "Fragile plugin ecosystems and SQL migrations that break over time",
  "Unpredictable client scripts without TypeScript contracts",
] as const;

const GALXAI_WAY = [
  "Single-task container focused exclusively on HEAV3NS-PRESS CMS publishing",
  "HEAV3NS-MICRO publishes page edits & customizations with core runtime locked",
  "Modern React + TypeScript client side with typed pages and state",
  "One-click publish to HEAV3NS-PRESS with instant milestone rollback",
] as const;

const BUILT_FOR_CARDS = [
  {
    eyebrow: "01 / SOLO CREATORS",
    headline: "Go from late-night spark to living product in minutes.",
    body: "Skip the blank-page friction. Describe what you want, shape every detail visually, and share a live link.",
    cta: "Start creating",
    to: APP_ROUTES.studio,
  },
  {
    eyebrow: "02 / DESIGNERS & MAKERS",
    headline: "Think in interactions, not static slides.",
    body: "Bring ideas to life as real, clickable software. Test flows with real data and refine the feel on the spot.",
    cta: "Open Studio",
    to: APP_ROUTES.workspace,
  },
  {
    eyebrow: "03 / PRODUCT TEAMS",
    headline: "Align on something real before writing a spec.",
    body: "Turn product discussions into working prototypes during the meeting, save milestones, and iterate together.",
    cta: "Explore templates",
    to: APP_ROUTES.studio,
  },
] as const;

export function StartupCalloutsBand({
  scrollRoot = null,
}: StartupCalloutsBandProps) {
  return (
    <section
      id="why-galxai"
      aria-label="Why creators choose GALXAI"
      className="border-b border-border/60 bg-background py-14"
    >
      <div className="mx-auto max-w-6xl px-4 sm:px-6 space-y-10">
        {/* Opinionated Startup Headline */}
        <RevealOnScroll root={scrollRoot}>
          <div className="flex flex-col md:flex-row md:items-end justify-between gap-4">
            <div className="max-w-2xl space-y-2">
              <div className="inline-flex items-center gap-1.5 font-mono text-[11px] font-semibold uppercase tracking-wider text-primary">
                <Sparkles className="h-3.5 w-3.5" aria-hidden="true" />
                <span>Intelligence that feels effortless</span>
              </div>
              <h2 className="text-xl sm:text-3xl font-semibold tracking-tight text-foreground">
                Software creation should feel like thinking out loud.
              </h2>
            </div>
            <p className="max-w-sm text-xs text-muted-foreground leading-relaxed">
              No setup rituals. No fighting layouts. Just describe what you
              want to see and shape it as it comes alive.
            </p>
          </div>
        </RevealOnScroll>

        {/* Old Way vs GALXAI Way Callout Split */}
        <RevealOnScroll root={scrollRoot} delayMs={70}>
          <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
            {/* Without GALXAI */}
            <div className="rounded-2xl border border-border bg-muted/30 p-6 space-y-4">
              <div className="flex items-center justify-between">
                <span className="font-mono text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
                  The old friction
                </span>
                <span className="rounded-full border border-border bg-background px-2.5 py-0.5 text-[10px] font-medium text-muted-foreground">
                  Static tools
                </span>
              </div>
              <ul className="space-y-3">
                {OLD_WAY.map((item) => (
                  <li
                    key={item}
                    className="flex items-start gap-2.5 text-xs text-muted-foreground"
                  >
                    <Minus
                      className="mt-0.5 h-3.5 w-3.5 shrink-0 text-muted-foreground/70"
                      aria-hidden="true"
                    />
                    <span>{item}</span>
                  </li>
                ))}
              </ul>
            </div>

            {/* With GALXAI */}
            <div className="rounded-2xl border border-primary/35 bg-gradient-to-br from-primary/[0.08] via-card to-card p-6 space-y-4 shadow-sm transition-all duration-300 hover:-translate-y-0.5 hover:border-primary/50 hover:shadow-md hover:shadow-primary/10">
              <div className="flex items-center justify-between">
                <span className="font-mono text-[11px] font-semibold uppercase tracking-wider text-primary">
                  The GALXAI experience
                </span>
                <span className="rounded-full bg-primary/12 px-2.5 py-0.5 text-[10px] font-semibold text-primary">
                  Living Studio
                </span>
              </div>
              <ul className="space-y-3">
                {GALXAI_WAY.map((item) => (
                  <li
                    key={item}
                    className="flex items-start gap-2.5 text-xs font-medium text-foreground"
                  >
                    <Check
                      className="mt-0.5 h-3.5 w-3.5 shrink-0 text-emerald-500"
                      aria-hidden="true"
                    />
                    <span>{item}</span>
                  </li>
                ))}
              </ul>
            </div>
          </div>
        </RevealOnScroll>

        {/* 3 Crisp Bento Persona Callouts */}
        <div className="grid grid-cols-1 gap-4 md:grid-cols-3">
          {BUILT_FOR_CARDS.map((card, idx) => (
            <RevealOnScroll
              key={card.eyebrow}
              root={scrollRoot}
              delayMs={idx * 90}
              className="h-full"
            >
              <div className="group flex h-full flex-col justify-between rounded-2xl border border-border bg-card p-5 transition-all duration-300 hover:-translate-y-1 hover:border-primary/45 hover:shadow-md hover:shadow-primary/10">
                <div className="space-y-2.5">
                  <div className="font-mono text-[10px] font-semibold uppercase tracking-wider text-primary">
                    {card.eyebrow}
                  </div>
                  <h3 className="text-sm font-semibold tracking-tight text-foreground">
                    {card.headline}
                  </h3>
                  <p className="text-xs text-muted-foreground leading-relaxed">
                    {card.body}
                  </p>
                </div>
                <div className="mt-5 pt-3 border-t border-border/60">
                  <Link
                    to={card.to}
                    className="inline-flex items-center gap-1.5 text-xs font-semibold text-foreground group-hover:text-primary transition-colors"
                  >
                    <span>{card.cta}</span>
                    <ArrowRight
                      className="h-3.5 w-3.5 transition-transform duration-200 group-hover:translate-x-0.5"
                      aria-hidden="true"
                    />
                  </Link>
                </div>
              </div>
            </RevealOnScroll>
          ))}
        </div>
      </div>
    </section>
  );
}
