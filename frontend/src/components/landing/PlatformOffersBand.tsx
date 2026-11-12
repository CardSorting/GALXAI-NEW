// [LAYER: UI]
import { Link } from "react-router-dom";
import { ArrowRight, Sparkles } from "lucide-react";
import { RevealOnScroll } from "@/components/landing/RevealOnScroll";
import { Badge } from "@/components/ui/Badge";
import { APP_ROUTES } from "@/lib/routes";

interface PlatformOffersBandProps {
  scrollRoot?: Element | null;
}

const OFFERS = [
  {
    id: "studio",
    badge: "Instant Creation",
    title: "Speak it into existence, refine with a click",
    desc: "Turn a plain sentence, doc, or visual reference into a living app—then click any element on screen to reshape it effortlessly.",
    image: "/images/offer-builder.jpg",
    imageAlt: "Illustration of GALXAI split-screen AI prompt-to-app builder",
    ctaLabel: "Launch App Studio",
    to: APP_ROUTES.studio,
  },
  {
    id: "fabric",
    badge: "Effortless Intelligence",
    title: "Fast, adaptive responses that stay in flow",
    desc: "GALXAI chooses the best path behind the scenes and remembers recurring patterns so every iteration feels instantaneous.",
    image: "/images/offer-routing.jpg",
    imageAlt: "Illustration of intelligent orchestration and memory nodes",
    ctaLabel: "Try in Studio",
    to: APP_ROUTES.studio,
  },
  {
    id: "publish",
    badge: "Share & Evolve",
    title: "Milestone snapshots & one-click publishing",
    desc: "Bookmark your favorite moments, roll back fearlessly as you explore, and share a live link with your team or the world.",
    image: "/images/offer-publish.jpg",
    imageAlt: "Illustration of instant app publishing and versioned snapshots",
    ctaLabel: "Open Workbench",
    to: APP_ROUTES.workspace,
  },
] as const;

export function PlatformOffersBand({ scrollRoot = null }: PlatformOffersBandProps) {
  return (
    <section
      id="offers"
      aria-label="Core platform offers"
      className="border-b border-border/60 bg-muted/15 py-14"
    >
      <div className="mx-auto max-w-6xl px-4 sm:px-6">
        <RevealOnScroll root={scrollRoot}>
          <div className="mb-8 flex flex-wrap items-end justify-between gap-4">
            <div className="max-w-2xl">
              <div className="inline-flex items-center gap-1.5 text-xs font-medium text-primary">
                <Sparkles className="h-3.5 w-3.5" aria-hidden="true" />
                <span>What GALXAI Offers</span>
              </div>
              <h2 className="mt-1 text-xl sm:text-2xl font-semibold tracking-tight">
                One sovereign platform from first prompt to production URL
              </h2>
            </div>
            <Link
              to={APP_ROUTES.studio}
              className="group inline-flex items-center gap-1.5 rounded-lg border border-border bg-card px-3 py-1.5 text-xs font-medium text-foreground hover:border-primary/40 hover:text-primary transition-colors"
            >
              <span>Start free in Studio</span>
              <ArrowRight
                className="h-3.5 w-3.5 transition-transform duration-200 group-hover:translate-x-0.5"
                aria-hidden="true"
              />
            </Link>
          </div>
        </RevealOnScroll>

        <div className="grid grid-cols-1 gap-5 md:grid-cols-3">
          {OFFERS.map((offer, idx) => (
            <RevealOnScroll
              key={offer.id}
              root={scrollRoot}
              delayMs={idx * 110}
              className="h-full"
            >
              <article className="group flex h-full flex-col overflow-hidden rounded-2xl border border-border bg-card shadow-2xs transition-all duration-300 hover:-translate-y-1.5 hover:border-primary/45 hover:shadow-lg hover:shadow-primary/10">
                <div className="relative aspect-[16/10] w-full overflow-hidden bg-slate-950">
                  <img
                    src={offer.image}
                    alt={offer.imageAlt}
                    loading="lazy"
                    className="h-full w-full object-cover transition-transform duration-700 [transition-timing-function:cubic-bezier(0.22,1,0.36,1)] group-hover:scale-[1.06]"
                  />
                  <div
                    aria-hidden="true"
                    className="pointer-events-none absolute inset-0 -translate-x-full bg-gradient-to-r from-transparent via-white/15 to-transparent transition-transform duration-700 group-hover:translate-x-full"
                  />
                  <div className="pointer-events-none absolute inset-0 bg-gradient-to-t from-slate-950/65 via-transparent to-transparent" />
                  <div className="absolute bottom-3 left-3">
                    <Badge variant="primary" className="shadow-xs backdrop-blur-xs">
                      {offer.badge}
                    </Badge>
                  </div>
                </div>

                <div className="flex flex-1 flex-col justify-between p-5 space-y-4">
                  <div className="space-y-2">
                    <h3 className="text-base font-semibold tracking-tight text-foreground group-hover:text-primary transition-colors">
                      {offer.title}
                    </h3>
                    <p className="text-xs text-muted-foreground leading-relaxed">
                      {offer.desc}
                    </p>
                  </div>

                  <div className="pt-3 border-t border-border/60">
                    <Link
                      to={offer.to}
                      className="inline-flex items-center gap-1.5 text-xs font-semibold text-primary hover:underline"
                    >
                      <span>{offer.ctaLabel}</span>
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
      </div>
    </section>
  );
}

