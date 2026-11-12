// [LAYER: UI]
import { useState } from "react";
import { Link } from "react-router-dom";
import {
  ArrowRight,
  CheckCircle2,
  ChevronDown,
  FileCheck2,
  LifeBuoy,
  Lock,
  ShieldCheck,
} from "lucide-react";
import { RevealOnScroll } from "@/components/landing/RevealOnScroll";
import { Badge } from "@/components/ui/Badge";
import { APP_ROUTES } from "@/lib/routes";
import { cn } from "@/lib/utils";

interface TrustSupportBandProps {
  scrollRoot?: Element | null;
  connectionStatus: "live" | "simulation";
}

const TRUST_GUARANTEES = [
  {
    icon: Lock,
    label: "Private by Default",
    detail: "Your prompts, keys, and creations stay isolated",
  },
  {
    icon: FileCheck2,
    label: "Verifiable Outputs",
    detail: "Every creation has a reproducible checkpoint",
  },
  {
    icon: ShieldCheck,
    label: "Safe Sandbox",
    detail: "Explore and test ideas in an isolated live preview",
  },
  {
    icon: LifeBuoy,
    label: "Always Responsive",
    detail: "Seamless fallback keeps your creative flow moving",
  },
] as const;

const TRUST_CARDS = [
  {
    id: "security",
    badge: "Peace of Mind",
    title: "Private workspace & encrypted credentials",
    desc: "Your API keys and workspace data remain protected and isolated, with reproducible checkpoints on every iteration.",
    image: "/images/trust-security.jpg",
    imageAlt:
      "3D crystalline shield and interlocking cryptographic vault rings illustration",
    ctaLabel: "Review Privacy & Settings",
    to: APP_ROUTES.settings,
  },
  {
    id: "support",
    badge: "Always-On Clarity",
    title: "Instant diagnostics when you need answers",
    desc: "Clear progress feedback, live console insights, and built-in connection checks keep you creating without guesswork.",
    image: "/images/trust-support.jpg",
    imageAlt:
      "3D developer observability telemetry waves and live status layers illustration",
    ctaLabel: "Open Support & Diagnostics",
    to: APP_ROUTES.settings,
  },
  {
    id: "knowledge",
    badge: "Persistent Memory",
    title: "Remembers your taste across every turn",
    desc: "Share your brand voice, reference docs, or visual inspiration once—GALXAI carries it forward automatically.",
    image: "/images/offer-knowledge.jpg",
    imageAlt:
      "3D stacked translucent knowledge planes and neural anchor nodes illustration",
    ctaLabel: "Create with Memory",
    to: APP_ROUTES.studio,
  },
] as const;

const SUPPORT_FAQS = [
  {
    q: "What happens if I want to try GALXAI without configuring an API key?",
    a: "You can start creating right away. GALXAI runs seamlessly out of the box so you can prototype, click-to-edit, and preview ideas immediately, or connect your own live endpoint anytime in Settings.",
  },
  {
    q: "Can I refine one part of my app without breaking the rest?",
    a: "Yes. Toggle Visual Edit in the preview, click any element on screen, and describe the change you want—only that targeted piece is updated.",
  },
  {
    q: "Can I restore earlier versions or edit the generated files?",
    a: "Every iteration is saved in History 2.0. You can bookmark milestones, jump back to any version in one click, or open the Code tab to inspect and download your files.",
  },
  {
    q: "Where can engineers inspect the underlying fabric and diagnostics?",
    a: "All infrastructure controls—including live endpoint testing, shard pools, cache metrics, and run traces—are tucked cleanly into the Studio sidebar and Settings.",
  },
] as const;

export function TrustSupportBand({
  scrollRoot = null,
  connectionStatus,
}: TrustSupportBandProps) {
  const [openFaqIdx, setOpenFaqIdx] = useState<number | null>(0);

  return (
    <section
      id="trust-support"
      aria-label="Security, trust, and developer support"
      className="border-t border-border/60 bg-background py-14"
    >
      <div className="mx-auto max-w-6xl px-4 sm:px-6 space-y-12">
        {/* Header + Live SLA Pill */}
        <RevealOnScroll root={scrollRoot}>
          <div className="flex flex-wrap items-end justify-between gap-4">
            <div className="max-w-2xl">
              <div className="inline-flex items-center gap-1.5 text-xs font-medium text-primary">
                <ShieldCheck className="h-3.5 w-3.5" aria-hidden="true" />
                <span>Trust, Verification &amp; Support</span>
              </div>
              <h2 className="mt-1 text-xl sm:text-2xl font-semibold tracking-tight">
                Engineered for verifiable execution and zero-friction support
              </h2>
              <p className="mt-1.5 text-sm text-muted-foreground">
                Built-in cryptographic receipts, sandboxed previews, and live
                diagnostics keep teams unblocked from prototype to production.
              </p>
            </div>
            <div className="inline-flex items-center gap-2 rounded-full border border-border bg-card px-3.5 py-1.5 text-xs font-medium">
              <CheckCircle2
                className="h-3.5 w-3.5 text-emerald-500"
                aria-hidden="true"
              />
              <span>
                {connectionStatus === "live"
                  ? "Live Fabric Verified"
                  : "Simulation & Live Ready"}
              </span>
            </div>
          </div>
        </RevealOnScroll>

        {/* 4-Pillar Trust Signal Strip */}
        <RevealOnScroll root={scrollRoot} delayMs={60}>
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
            {TRUST_GUARANTEES.map((item) => {
              const Icon = item.icon;
              return (
                <div
                  key={item.label}
                  className="flex items-start gap-3 rounded-xl border border-border bg-card/70 p-4"
                >
                  <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-primary/10 text-primary">
                    <Icon className="h-4 w-4" aria-hidden="true" />
                  </div>
                  <div className="min-w-0">
                    <div className="text-xs font-semibold text-foreground">
                      {item.label}
                    </div>
                    <div className="mt-0.5 text-[11px] text-muted-foreground leading-snug">
                      {item.detail}
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
        </RevealOnScroll>

        {/* 3 Visual Trust & Support Cards */}
        <div className="grid grid-cols-1 gap-5 md:grid-cols-3">
          {TRUST_CARDS.map((card, idx) => (
            <RevealOnScroll
              key={card.id}
              root={scrollRoot}
              delayMs={idx * 110}
              className="h-full"
            >
              <article className="group flex h-full flex-col overflow-hidden rounded-2xl border border-border bg-card shadow-2xs transition-all duration-300 hover:-translate-y-1 hover:border-primary/40 hover:shadow-md">
                <div className="relative aspect-[16/10] w-full overflow-hidden bg-slate-950">
                  <img
                    src={card.image}
                    alt={card.imageAlt}
                    loading="lazy"
                    className="h-full w-full object-cover transition-transform duration-500 group-hover:scale-[1.04]"
                  />
                  <div className="pointer-events-none absolute inset-0 bg-gradient-to-t from-slate-950/65 via-transparent to-transparent" />
                  <div className="absolute bottom-3 left-3">
                    <Badge variant="default" className="shadow-xs backdrop-blur-xs">
                      {card.badge}
                    </Badge>
                  </div>
                </div>

                <div className="flex flex-1 flex-col justify-between p-5 space-y-4">
                  <div className="space-y-2">
                    <h3 className="text-base font-semibold tracking-tight text-foreground group-hover:text-primary transition-colors">
                      {card.title}
                    </h3>
                    <p className="text-xs text-muted-foreground leading-relaxed">
                      {card.desc}
                    </p>
                  </div>

                  <div className="pt-3 border-t border-border/60">
                    <Link
                      to={card.to}
                      className="inline-flex items-center gap-1.5 text-xs font-semibold text-primary hover:underline"
                    >
                      <span>{card.ctaLabel}</span>
                      <ArrowRight
                        className="h-3.5 w-3.5 transition-transform duration-200 group-hover:translate-x-1"
                        aria-hidden="true"
                      />
                    </Link>
                  </div>
                </div>
              </article>
            </RevealOnScroll>
          ))}
        </div>

        {/* Support & Diagnostics FAQ */}
        <RevealOnScroll root={scrollRoot} delayMs={80}>
          <div className="rounded-2xl border border-border bg-card p-6 sm:p-8">
            <div className="grid grid-cols-1 gap-8 lg:grid-cols-12">
              <div className="lg:col-span-4 space-y-3">
                <div className="inline-flex items-center gap-1.5 text-xs font-medium text-primary">
                  <LifeBuoy className="h-3.5 w-3.5" aria-hidden="true" />
                  <span>Developer Support</span>
                </div>
                <h3 className="text-lg font-semibold tracking-tight text-foreground">
                  Common architecture &amp; reliability questions
                </h3>
                <p className="text-xs text-muted-foreground leading-relaxed">
                  Need to verify an endpoint, reset local state, or inspect
                  keyboard shortcuts? Everything is built right into Settings.
                </p>
                <div className="pt-1">
                  <Link
                    to={APP_ROUTES.settings}
                    className="group inline-flex h-9 items-center gap-1.5 rounded-lg border border-border bg-background px-3.5 text-xs font-medium text-foreground hover:border-primary/40 hover:text-primary transition-colors"
                  >
                    <span>Open Support &amp; Diagnostics</span>
                    <ArrowRight
                      className="h-3.5 w-3.5 transition-transform duration-200 group-hover:translate-x-0.5"
                      aria-hidden="true"
                    />
                  </Link>
                </div>
              </div>

              <div className="lg:col-span-8 divide-y divide-border/70">
                {SUPPORT_FAQS.map((item, idx) => {
                  const isOpen = openFaqIdx === idx;
                  return (
                    <div key={item.q} className="py-3 first:pt-0 last:pb-0">
                      <button
                        type="button"
                        onClick={() => setOpenFaqIdx(isOpen ? null : idx)}
                        aria-expanded={isOpen}
                        className="flex w-full items-center justify-between gap-4 py-1 text-left text-xs sm:text-sm font-medium text-foreground hover:text-primary transition-colors cursor-pointer"
                      >
                        <span>{item.q}</span>
                        <ChevronDown
                          className={cn(
                            "h-4 w-4 shrink-0 text-muted-foreground transition-transform duration-200",
                            isOpen && "rotate-180 text-primary",
                          )}
                          aria-hidden="true"
                        />
                      </button>
                      {isOpen && (
                        <p className="mt-2 pr-6 text-xs text-muted-foreground leading-relaxed">
                          {item.a}
                        </p>
                      )}
                    </div>
                  );
                })}
              </div>
            </div>
          </div>
        </RevealOnScroll>
      </div>
    </section>
  );
}

