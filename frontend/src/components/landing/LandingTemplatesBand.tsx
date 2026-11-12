// [LAYER: UI]
import { ArrowRight, Sparkles, Wand2 } from "lucide-react";
import { Badge } from "@/components/ui/Badge";
import { RevealOnScroll } from "@/components/landing/RevealOnScroll";
import type { Capability } from "@/types/galxai";
import { cn } from "@/lib/utils";

export interface TemplateCardItem {
  id: string;
  category: string;
  label: string;
  summary: string;
  prompt: string;
  model: string;
  poolId?: string | null;
  capabilities: Capability[];
}

interface LandingTemplatesBandProps<TCategory extends string = string> {
  scrollRoot: HTMLElement | null;
  categories: readonly TCategory[];
  activeCategory: TCategory;
  onSelectCategory: (category: TCategory) => void;
  templates: readonly TemplateCardItem[];
  onLaunchTemplate: (template: TemplateCardItem) => void;
  onCustomizeTemplate: (prompt: string) => void;
}

const CATEGORY_GLOW: Record<string, string> = {
  Productivity: "from-violet-500/20 via-primary/10 to-transparent",
  Analytics: "from-cyan-500/20 via-primary/10 to-transparent",
  Commerce: "from-emerald-500/20 via-primary/10 to-transparent",
  Developer: "from-amber-500/20 via-primary/10 to-transparent",
};

export function LandingTemplatesBand<TCategory extends string = string>({
  scrollRoot,
  categories,
  activeCategory,
  onSelectCategory,
  templates,
  onLaunchTemplate,
  onCustomizeTemplate,
}: LandingTemplatesBandProps<TCategory>) {
  return (
    <section
      id="templates"
      className="border-t border-border/60 bg-muted/25 py-14"
    >
      <div className="mx-auto max-w-6xl px-4 sm:px-6">
        <div className="mb-6 flex flex-wrap items-end justify-between gap-4">
          <div>
            <div className="inline-flex items-center gap-1.5 text-xs font-medium text-primary">
              <Sparkles className="h-3.5 w-3.5" aria-hidden="true" />
              <span>Instant Starting Points</span>
            </div>
            <h2 className="mt-1 text-xl sm:text-2xl font-semibold tracking-tight">
              Start from a curated template
            </h2>
            <p className="mt-1.5 text-sm text-muted-foreground">
              Launch directly into the workbench or customize the prompt first.
            </p>
          </div>
          <div
            role="group"
            aria-label="Filter templates by category"
            className="flex flex-wrap items-center gap-1 rounded-xl border border-border bg-card p-1"
          >
            {categories.map((cat) => (
              <button
                key={cat}
                type="button"
                onClick={() => onSelectCategory(cat)}
                aria-pressed={activeCategory === cat}
                className={cn(
                  "rounded-lg px-2.5 py-1 text-xs font-medium transition-colors cursor-pointer",
                  activeCategory === cat
                    ? "bg-primary text-primary-foreground"
                    : "text-muted-foreground hover:text-foreground",
                )}
              >
                {cat}
              </button>
            ))}
          </div>
        </div>

        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {templates.map((tpl, idx) => {
            const glow =
              CATEGORY_GLOW[tpl.category] ??
              "from-primary/15 via-violet-500/10 to-transparent";
            return (
              <RevealOnScroll
                key={tpl.id}
                root={scrollRoot}
                delayMs={idx * 75}
                className="h-full"
              >
                <div className="group relative flex h-full flex-col justify-between overflow-hidden rounded-xl border border-border bg-card p-5 transition-all duration-300 hover:-translate-y-0.5 hover:border-primary/45 hover:shadow-md">
                  <div
                    aria-hidden="true"
                    className={cn(
                      "pointer-events-none absolute inset-x-0 top-0 h-16 bg-gradient-to-b opacity-60 transition-opacity duration-300 group-hover:opacity-100",
                      glow,
                    )}
                  />
                  <div className="relative space-y-2.5">
                    <div className="flex items-center justify-between gap-2">
                      <Badge variant="default">{tpl.category}</Badge>
                      <Wand2
                        className="h-3.5 w-3.5 text-muted-foreground/60 transition-colors group-hover:text-primary"
                        aria-hidden="true"
                      />
                    </div>
                    <h3 className="text-sm font-semibold text-foreground">
                      {tpl.label}
                    </h3>
                    <p className="text-xs text-muted-foreground line-clamp-3 leading-relaxed">
                      {tpl.summary}
                    </p>
                  </div>
                  <div className="relative mt-4 flex items-center justify-between gap-2 border-t border-border/60 pt-3">
                    <button
                      type="button"
                      onClick={() => onLaunchTemplate(tpl)}
                      className="inline-flex items-center gap-1.5 text-xs font-medium text-primary hover:underline cursor-pointer"
                    >
                      <span>Launch template</span>
                      <ArrowRight
                        className="h-3.5 w-3.5 transition-transform duration-200 group-hover:translate-x-0.5"
                        aria-hidden="true"
                      />
                    </button>
                    <button
                      type="button"
                      onClick={() => onCustomizeTemplate(tpl.prompt)}
                      className="text-[11px] font-medium text-muted-foreground hover:text-foreground transition-colors cursor-pointer"
                    >
                      Customize
                    </button>
                  </div>
                </div>
              </RevealOnScroll>
            );
          })}
        </div>
      </div>
    </section>
  );
}
