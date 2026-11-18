// [LAYER: UI]
import { resolveArtworkArchetype, type ThemeArtworkArchetype } from "@/lib/cms-theme-artwork";
import type { CmsThemeManifest } from "@/lib/cms-theme-catalog-types";
import { cn } from "@/lib/utils";

function MiniSvgVignette({
  archetype,
  accent,
  accent2,
  solid,
  text,
  border,
  surface,
}: {
  archetype: ThemeArtworkArchetype;
  accent: string;
  accent2: string;
  solid: string;
  text: string;
  border: string;
  surface: string;
}) {
  if (archetype === "architecture") {
    return (
      <svg viewBox="0 0 120 72" className="h-full w-full" fill="none" aria-hidden="true">
        <polygon points="18,58 54,36 54,14 18,36" fill={surface} stroke={text} strokeOpacity="0.55" strokeWidth="1.2" />
        <polygon points="54,36 96,52 96,24 54,14" fill={accent} fillOpacity="0.22" stroke={accent} strokeWidth="1.2" />
        <polygon points="18,36 54,14 96,24 60,44" fill={accent2} fillOpacity="0.24" stroke={text} strokeOpacity="0.6" strokeWidth="1" />
        <circle cx="96" cy="18" r="7" stroke={accent} strokeDasharray="2 2" strokeWidth="1" />
      </svg>
    );
  }
  if (archetype === "botanical" || archetype === "culinary") {
    return (
      <svg viewBox="0 0 120 72" className="h-full w-full" fill="none" aria-hidden="true">
        <circle cx="72" cy="36" r="24" fill={accent} fillOpacity="0.14" stroke={accent} strokeOpacity="0.4" />
        <path d="M48 60C50 42 64 26 84 14" stroke={accent} strokeWidth="1.6" strokeLinecap="round" />
        <path d="M56 44C42 40 36 30 38 20C50 24 56 32 56 44Z" fill={accent} fillOpacity="0.25" stroke={accent} strokeWidth="1.2" />
        <path d="M68 34C80 30 88 38 86 48C74 48 68 42 68 34Z" fill={accent2} fillOpacity="0.28" stroke={accent2} strokeWidth="1.2" />
      </svg>
    );
  }
  if (archetype === "hardware") {
    return (
      <svg viewBox="0 0 120 72" className="h-full w-full" fill="none" aria-hidden="true">
        <circle cx="34" cy="28" r="13" fill={surface} stroke={border} strokeWidth="1.2" />
        <circle cx="34" cy="28" r="8" stroke={accent} strokeWidth="1.6" strokeDasharray="34 16" />
        <line x1="34" y1="28" x2="41" y2="21" stroke={solid} strokeWidth="1.8" strokeLinecap="round" />
        <path d="M12 56Q30 38 48 56T84 50T110 42" stroke={accent} strokeWidth="1.8" strokeLinecap="round" />
        <rect x="64" y="16" width="42" height="22" rx="4" fill={accent} fillOpacity="0.14" stroke={accent} strokeOpacity="0.5" />
      </svg>
    );
  }
  if (archetype === "lookbook") {
    return (
      <svg viewBox="0 0 120 72" className="h-full w-full" fill="none" aria-hidden="true">
        <rect x="14" y="10" width="42" height="52" rx="5" fill={surface} stroke={border} />
        <rect x="20" y="16" width="30" height="26" rx="3" fill={accent} fillOpacity="0.22" />
        <circle cx="35" cy="29" r="7" fill={solid} fillOpacity="0.85" />
        <rect x="64" y="16" width="44" height="40" rx="5" fill={surface} stroke={accent} strokeOpacity="0.5" />
        <circle cx="76" cy="30" r="5" fill={solid} />
        <circle cx="89" cy="30" r="5" fill={accent2} />
      </svg>
    );
  }
  if (archetype === "editorial" || archetype === "civic") {
    return (
      <svg viewBox="0 0 120 72" className="h-full w-full" fill="none" aria-hidden="true">
        <line x1="12" y1="14" x2="108" y2="14" stroke={text} strokeOpacity="0.65" strokeWidth="1.5" />
        <circle cx="84" cy="40" r="16" stroke={accent} strokeWidth="1.3" />
        <ellipse cx="84" cy="40" rx="7" ry="16" stroke={accent2} strokeWidth="1" />
        <path d="M14 26H56M14 35H52M14 44H48M14 53H56" stroke={text} strokeOpacity="0.5" strokeWidth="1.4" strokeLinecap="round" />
      </svg>
    );
  }
  return (
    <svg viewBox="0 0 120 72" className="h-full w-full" fill="none" aria-hidden="true">
      <path d="M12 56L34 42L52 46L74 26L94 31L110 14V62H12Z" fill={accent} fillOpacity="0.16" />
      <path d="M12 56L34 42L52 46L74 26L94 31L110 14" stroke={accent} strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round" />
      <circle cx="74" cy="26" r="3" fill={solid} />
      <circle cx="110" cy="14" r="3" fill={accent2} />
    </svg>
  );
}

/**
 * Bespoke miniature site specimen rendered in marketplace cards, collections, and theme comparison panels.
 */
export function ThemeMiniSpecimen({
  theme,
  tall = false,
}: {
  theme: CmsThemeManifest;
  tall?: boolean;
}) {
  const { palette, visual, typography } = theme;
  const layout = visual.layout_mode;
  const archetype = resolveArtworkArchetype(theme);
  const heroHeadline = theme.templates[0]?.title ?? theme.name;
  const primaryCta = theme.marketplace.use_cases[0] ?? "Explore";
  const btnRadius = Math.min(999, visual.radius_button_px);
  const cardRadius = Math.min(10, Math.max(3, Math.round(visual.radius_card_px * 0.6)));
  const borderCol = palette.border.startsWith("rgba") ? "rgba(148,163,184,0.28)" : palette.border;

  const vignette = (
    <MiniSvgVignette
      archetype={archetype}
      accent={palette.accent}
      accent2={palette.accent_secondary}
      solid={palette.accent_solid}
      text={palette.text}
      border={borderCol}
      surface={palette.surface}
    />
  );

  const renderSpecimenBody = () => {
    if (layout === "editorial" || layout === "magazine") {
      return (
        <div className="mt-1.5 flex flex-1 flex-col justify-between min-h-0">
          <div
            className="grid grid-cols-12 gap-2 pt-1.5"
            style={{ borderTop: `2px solid ${palette.text}` }}
          >
            <div className="col-span-7 flex flex-col justify-between">
              <div
                className="text-[11px] font-bold leading-tight line-clamp-2"
                style={{ fontFamily: typography.heading_font, color: palette.hero_title_start }}
              >
                {heroHeadline}
              </div>
              <div className="mt-1 flex items-center gap-1 text-[8px]" style={{ color: palette.muted }}>
                <span
                  className="inline-flex h-4 w-4 items-center justify-center rounded-sm font-serif text-[10px] font-bold"
                  style={{ backgroundColor: palette.surface, color: palette.accent }}
                >
                  {heroHeadline.slice(0, 1)}
                </span>
                <span className="truncate">{theme.tagline}</span>
              </div>
            </div>
            <div
              className="col-span-5 overflow-hidden border"
              style={{ borderColor: borderCol, backgroundColor: palette.surface, borderRadius: cardRadius }}
            >
              {vignette}
            </div>
          </div>
          <div className="mt-1.5 flex items-center justify-between text-[8px]" style={{ color: palette.muted }}>
            <span>Edition v{theme.version}</span>
            <span className="font-semibold" style={{ color: palette.accent }}>
              {primaryCta} →
            </span>
          </div>
        </div>
      );
    }

    if (layout === "storefront_grid") {
      return (
        <div className="mt-1.5 flex flex-1 flex-col gap-1.5 min-h-0">
          <div
            className="flex items-center justify-between rounded-sm px-2 py-0.5 text-[7.5px] font-semibold text-white"
            style={{ backgroundColor: palette.accent_solid }}
          >
            <span className="truncate">{heroHeadline}</span>
            <span>NEW</span>
          </div>
          <div className="grid grid-cols-12 gap-1.5 flex-1 min-h-0">
            <div
              className="col-span-7 overflow-hidden border p-1"
              style={{ borderColor: borderCol, backgroundColor: palette.surface, borderRadius: cardRadius }}
            >
              {vignette}
            </div>
            <div className="col-span-5 flex flex-col justify-between gap-1">
              {theme.templates.slice(0, 2).map((tpl, idx) => (
                <div
                  key={tpl.template_id}
                  className="rounded border px-1.5 py-1 text-[8px]"
                  style={{
                    borderColor: idx === 0 ? palette.accent : borderCol,
                    backgroundColor: palette.surface,
                    borderRadius: cardRadius,
                  }}
                >
                  <div className="font-semibold truncate">{tpl.badge || tpl.title}</div>
                  <div className="truncate opacity-70" style={{ color: palette.muted }}>
                    /{tpl.slug}
                  </div>
                </div>
              ))}
            </div>
          </div>
        </div>
      );
    }

    if (layout === "docs") {
      return (
        <div className="mt-1.5 grid grid-cols-12 gap-2 flex-1 min-h-0">
          <div
            className="col-span-4 rounded border p-1.5 flex flex-col gap-1"
            style={{ borderColor: borderCol, backgroundColor: palette.surface, borderRadius: cardRadius }}
          >
            <div className="text-[7px] font-bold uppercase tracking-wider" style={{ color: palette.accent }}>
              Docs
            </div>
            {theme.templates.slice(0, 3).map((tpl, i) => (
              <div
                key={tpl.template_id}
                className="truncate rounded px-1 py-0.5 text-[7.5px]"
                style={
                  i === 0
                    ? { backgroundColor: palette.bg, color: palette.accent, fontWeight: 600 }
                    : { color: palette.muted }
                }
              >
                {tpl.title}
              </div>
            ))}
          </div>
          <div
            className="col-span-8 flex flex-col justify-between rounded border p-2"
            style={{ borderColor: borderCol, backgroundColor: palette.surface, borderRadius: cardRadius }}
          >
            <div
              className="text-[10.5px] font-bold leading-tight line-clamp-1"
              style={{ fontFamily: typography.heading_font, color: palette.hero_title_start }}
            >
              {heroHeadline}
            </div>
            <div className="h-11 overflow-hidden rounded" style={{ backgroundColor: palette.bg }}>
              {vignette}
            </div>
          </div>
        </div>
      );
    }

    if (layout === "showcase" || layout === "garden") {
      return (
        <div className="mt-1.5 flex flex-1 flex-col gap-1.5 min-h-0">
          <div
            className="flex flex-1 items-center gap-2 rounded border p-2 overflow-hidden"
            style={{
              borderColor: borderCol,
              background: `radial-gradient(circle at 80% 20%, ${palette.accent}22, ${palette.surface})`,
              borderRadius: cardRadius,
            }}
          >
            <div className="min-w-0 flex-1 space-y-1">
              <div
                className="text-[11px] font-bold leading-tight line-clamp-2"
                style={{ fontFamily: typography.heading_font, color: palette.hero_title_start }}
              >
                {heroHeadline}
              </div>
              <span
                className="inline-block px-2 py-0.5 text-[7.5px] font-semibold text-white truncate max-w-full"
                style={{ backgroundColor: palette.accent_solid, borderRadius: btnRadius }}
              >
                {primaryCta}
              </span>
            </div>
            <div className="h-full w-24 shrink-0 overflow-hidden rounded" style={{ backgroundColor: palette.bg }}>
              {vignette}
            </div>
          </div>
        </div>
      );
    }

    return (
      <div className="mt-1.5 grid grid-cols-12 gap-2 flex-1 min-h-0">
        <div className="col-span-7 flex flex-col justify-between py-0.5 min-w-0">
          <div>
            <div
              className="text-[11px] font-bold leading-tight line-clamp-2"
              style={{ fontFamily: typography.heading_font, color: palette.hero_title_start }}
            >
              {heroHeadline}
            </div>
            <div className="mt-1 text-[8px] line-clamp-1" style={{ color: palette.muted }}>
              {theme.tagline}
            </div>
          </div>
          <div className="flex items-center gap-1.5 pt-1">
            <span
              className="px-2 py-0.5 text-[7.5px] font-semibold text-white truncate max-w-[110px]"
              style={{ backgroundColor: palette.accent_solid, borderRadius: btnRadius }}
            >
              {primaryCta}
            </span>
          </div>
        </div>
        <div
          className="col-span-5 overflow-hidden border"
          style={{ borderColor: borderCol, backgroundColor: palette.surface, borderRadius: cardRadius }}
        >
          {vignette}
        </div>
      </div>
    );
  };

  return (
    <div
      className={cn(
        "relative flex flex-col w-full overflow-hidden rounded-lg border p-2.5 transition-transform duration-200",
        tall ? "h-56" : "h-36",
      )}
      style={{
        backgroundColor: palette.bg,
        borderColor: borderCol,
        color: palette.text,
      }}
    >
      <div
        className="flex items-center justify-between gap-2 pb-1.5 shrink-0"
        style={{ borderBottom: `1px solid ${borderCol}` }}
      >
        <div className="flex items-center gap-1.5 min-w-0">
          <span className="h-2 w-2 shrink-0 rounded-full" style={{ backgroundColor: palette.accent }} />
          <span className="text-[10px] font-semibold tracking-tight opacity-95 truncate max-w-[140px]">
            {theme.name}
          </span>
        </div>
        <span
          className="rounded px-1.5 py-0.5 font-mono text-[8px] uppercase shrink-0"
          style={{ backgroundColor: palette.surface, color: palette.accent }}
        >
          {theme.marketplace.genre.replaceAll("_", " ")}
        </span>
      </div>

      {renderSpecimenBody()}

      {tall && (
        <div
          className="mt-2 pt-1.5 flex items-center justify-between text-[9px] shrink-0"
          style={{ borderTop: `1px solid ${borderCol}`, color: palette.muted }}
        >
          <span>{theme.templates.length} starter pages</span>
          <span>Layout: {layout.replaceAll("_", " ")}</span>
        </div>
      )}
    </div>
  );
}
