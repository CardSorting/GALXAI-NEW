// [LAYER: UI]
import type { CmsThemeManifest } from "./cms-theme-catalog-types.ts";

export type ThemeArtworkArchetype =
  | "architecture"
  | "botanical"
  | "hardware"
  | "telemetry"
  | "editorial"
  | "lookbook"
  | "civic"
  | "culinary";

function escAttr(raw: unknown): string {
  return String(raw ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

/**
 * Resolves the bespoke visual archetype for any theme from its category, genre, and layout mode.
 */
export function resolveArtworkArchetype(
  manifest: Pick<CmsThemeManifest, "category" | "theme_id" | "marketplace" | "visual">,
): ThemeArtworkArchetype {
  const genre = manifest.marketplace.genre.toLowerCase();
  const id = manifest.theme_id.toLowerCase();

  if (
    genre.includes("architect") ||
    genre.includes("real_estate") ||
    genre.includes("interior") ||
    id.includes("monolith") ||
    id.includes("brutalist")
  ) {
    return "architecture";
  }
  if (
    genre.includes("culinary") ||
    genre.includes("bistro") ||
    genre.includes("roaster") ||
    genre.includes("hospitality") ||
    id.includes("bistro") ||
    id.includes("roast")
  ) {
    return "culinary";
  }
  if (
    genre.includes("botan") ||
    genre.includes("wellness") ||
    genre.includes("apothec") ||
    genre.includes("medical") ||
    genre.includes("clinic") ||
    genre.includes("organic") ||
    id.includes("botan") ||
    manifest.visual.layout_mode === "garden"
  ) {
    return "botanical";
  }
  if (
    genre.includes("audio") ||
    genre.includes("hardware") ||
    genre.includes("auto") ||
    genre.includes("photo") ||
    id.includes("synth") ||
    id.includes("studio")
  ) {
    return "hardware";
  }
  if (
    manifest.category === "editorial_publishing" ||
    manifest.visual.layout_mode === "editorial" ||
    manifest.visual.layout_mode === "magazine"
  ) {
    return "editorial";
  }
  if (
    manifest.category === "independent_storefront" ||
    manifest.visual.layout_mode === "storefront_grid"
  ) {
    return "lookbook";
  }
  if (
    genre.includes("civic") ||
    genre.includes("legal") ||
    genre.includes("nonprofit") ||
    genre.includes("municipal") ||
    genre.includes("academic")
  ) {
    return "civic";
  }
  return "telemetry";
}

/**
 * Crisp custom inline monogram SVG rendered next to the site brand in previews and thumbnails.
 */
export function renderThemeLogoMarkSvg(manifest: CmsThemeManifest): string {
  const arch = resolveArtworkArchetype(manifest);
  const accent = escAttr(manifest.palette.accent);
  const accent2 = escAttr(manifest.palette.accent_secondary);

  if (arch === "architecture") {
    return `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" aria-hidden="true"><rect x="3" y="3" width="18" height="18" stroke="${accent}" stroke-width="1.8"/><path d="M3 15L11 7L21 17" stroke="${accent2}" stroke-width="1.8"/><path d="M11 3V21" stroke="${accent}" stroke-opacity="0.45" stroke-width="1.2"/></svg>`;
  }
  if (arch === "botanical" || arch === "culinary") {
    return `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" aria-hidden="true"><path d="M12 20C12 12 6 9 5 4C11 4 15 8 15 14" stroke="${accent}" stroke-width="1.8" stroke-linecap="round"/><path d="M12 20C13 13 18 10 20 6C16 6 13 9 12 14" stroke="${accent2}" stroke-width="1.6" stroke-linecap="round"/><circle cx="12" cy="20" r="1.5" fill="${accent}"/></svg>`;
  }
  if (arch === "hardware") {
    return `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" aria-hidden="true"><circle cx="12" cy="12" r="8.5" stroke="${accent}" stroke-width="1.8"/><circle cx="12" cy="12" r="3.2" fill="${accent2}"/><path d="M12 12L17.5 6.5" stroke="${accent}" stroke-width="1.8" stroke-linecap="round"/></svg>`;
  }
  if (arch === "editorial") {
    return `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" aria-hidden="true"><path d="M4 5H20M4 10H15M4 15H18M4 19H12" stroke="${accent}" stroke-width="2" stroke-linecap="round"/><rect x="16" y="13" width="5" height="6" rx="1" fill="${accent2}" fill-opacity="0.8"/></svg>`;
  }
  if (arch === "lookbook") {
    return `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" aria-hidden="true"><rect x="4" y="4" width="7" height="10" rx="1.5" stroke="${accent}" stroke-width="1.8"/><rect x="13" y="10" width="7" height="10" rx="1.5" fill="${accent2}" fill-opacity="0.28" stroke="${accent2}" stroke-width="1.8"/></svg>`;
  }
  if (arch === "civic") {
    return `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" aria-hidden="true"><path d="M4 10H20L12 4L4 10Z" stroke="${accent}" stroke-width="1.8" stroke-linejoin="round"/><path d="M6 10V18M12 10V18M18 10V18M4 19H20" stroke="${accent2}" stroke-width="1.8" stroke-linecap="round"/></svg>`;
  }
  return `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" aria-hidden="true"><path d="M3 16L8.5 10.5L13 14L21 6" stroke="${accent}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><circle cx="21" cy="6" r="2.2" fill="${accent2}"/></svg>`;
}

/**
 * Generates bespoke high-craft inline SVG artwork for hero showcase plates and split feature frames.
 */
export function renderThemeHeroSpecimenSvg(
  manifest: CmsThemeManifest,
  seed = 0,
): string {
  const arch = resolveArtworkArchetype(manifest);
  const accent = escAttr(manifest.palette.accent);
  const accent2 = escAttr(manifest.palette.accent_secondary);
  const solid = escAttr(manifest.palette.accent_solid);
  const text = escAttr(manifest.palette.text);
  const muted = escAttr(manifest.palette.muted);
  const border = escAttr(manifest.palette.border);
  const surface = escAttr(manifest.palette.surface);
  const uid = escAttr(`${manifest.theme_id.replace(/[^a-z0-9]/gi, "")}_${seed}`);

  if (arch === "architecture") {
    return `<svg viewBox="0 0 440 250" width="100%" height="100%" fill="none" aria-hidden="true">
      <defs>
        <linearGradient id="g_${uid}" x1="0" y1="0" x2="440" y2="250" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stop-color="${accent}" stop-opacity="0.22"/>
          <stop offset="100%" stop-color="${accent2}" stop-opacity="0.06"/>
        </linearGradient>
      </defs>
      <rect width="440" height="250" fill="url(#g_${uid})"/>
      <g stroke="${border}" stroke-width="0.8" stroke-dasharray="3 4">
        <line x1="0" y1="62" x2="440" y2="62"/><line x1="0" y1="125" x2="440" y2="125"/><line x1="0" y1="188" x2="440" y2="188"/>
        <line x1="110" y1="0" x2="110" y2="250"/><line x1="220" y1="0" x2="220" y2="250"/><line x1="330" y1="0" x2="330" y2="250"/>
      </g>
      <polygon points="88,188 184,132 184,64 88,120" fill="${surface}" stroke="${text}" stroke-opacity="0.6" stroke-width="1.4"/>
      <polygon points="184,132 290,174 290,94 184,64" fill="${accent}" fill-opacity="0.18" stroke="${accent}" stroke-width="1.6"/>
      <polygon points="88,120 184,64 290,94 194,148" fill="${accent2}" fill-opacity="0.24" stroke="${text}" stroke-opacity="0.7" stroke-width="1.2"/>
      <rect x="242" y="128" width="136" height="82" rx="4" fill="${surface}" stroke="${border}" stroke-width="1.2"/>
      <path d="M258 152H346M258 168H322M258 184H360" stroke="${muted}" stroke-opacity="0.6" stroke-width="1.6"/>
      <circle cx="352" cy="70" r="24" stroke="${accent}" stroke-width="1.2" stroke-dasharray="4 3"/>
      <circle cx="352" cy="70" r="4" fill="${solid}"/>
    </svg>`;
  }

  if (arch === "botanical" || arch === "culinary") {
    const isCulinary = arch === "culinary";
    return `<svg viewBox="0 0 440 250" width="100%" height="100%" fill="none" aria-hidden="true">
      <defs>
        <radialGradient id="g_${uid}" cx="65%" cy="40%" r="65%">
          <stop offset="0%" stop-color="${accent}" stop-opacity="0.24"/>
          <stop offset="65%" stop-color="${accent2}" stop-opacity="0.1"/>
          <stop offset="100%" stop-color="transparent"/>
        </radialGradient>
      </defs>
      <rect width="440" height="250" fill="url(#g_${uid})"/>
      <circle cx="290" cy="124" r="88" stroke="${accent}" stroke-opacity="0.35" stroke-width="1.2"/>
      <circle cx="290" cy="124" r="64" stroke="${accent2}" stroke-opacity="0.45" stroke-width="1" stroke-dasharray="4 4"/>
      ${
        isCulinary
          ? `<circle cx="290" cy="124" r="46" fill="${surface}" stroke="${text}" stroke-opacity="0.4" stroke-width="1.4"/>
             <path d="M266 124C274 108 306 108 314 124C304 138 276 138 266 124Z" fill="${accent}" fill-opacity="0.28" stroke="${accent}" stroke-width="1.5"/>
             <path d="M68 62H168M68 78H142" stroke="${text}" stroke-opacity="0.7" stroke-width="1.8" stroke-linecap="round"/>
             <rect x="64" y="106" width="124" height="82" rx="8" fill="${surface}" stroke="${border}" stroke-width="1.2"/>
             <path d="M82 130H156M82 146H170M82 162H132" stroke="${muted}" stroke-opacity="0.7" stroke-width="1.4"/>`
          : `<path d="M262 214C262 152 292 108 336 52" stroke="${accent}" stroke-width="2" stroke-linecap="round"/>
             <path d="M276 168C242 154 226 128 228 96C258 104 274 126 276 168Z" fill="${accent}" fill-opacity="0.22" stroke="${accent}" stroke-width="1.5"/>
             <path d="M294 126C328 112 346 134 344 166C314 164 298 148 294 126Z" fill="${accent2}" fill-opacity="0.26" stroke="${accent2}" stroke-width="1.5"/>
             <rect x="52" y="56" width="142" height="136" rx="14" fill="${surface}" stroke="${border}" stroke-width="1.2"/>
             <circle cx="96" cy="96" r="18" fill="${accent}" fill-opacity="0.2" stroke="${accent}" stroke-width="1.4"/>
             <path d="M72 134H172M72 150H152M72 166H126" stroke="${muted}" stroke-opacity="0.65" stroke-width="1.5"/>`
      }
    </svg>`;
  }

  if (arch === "hardware") {
    return `<svg viewBox="0 0 440 250" width="100%" height="100%" fill="none" aria-hidden="true">
      <rect width="440" height="250" fill="${surface}"/>
      <path d="M28 158Q68 92 108 158T188 158T268 128T348 158T412 118" stroke="${accent}" stroke-width="2.4" stroke-linecap="round"/>
      <path d="M28 166Q68 118 108 166T188 166T268 148T348 166T412 142" stroke="${accent2}" stroke-opacity="0.55" stroke-width="1.4" stroke-dasharray="3 3"/>
      <circle cx="112" cy="76" r="32" fill="${surface}" stroke="${border}" stroke-width="1.6"/>
      <circle cx="112" cy="76" r="22" stroke="${accent}" stroke-width="2" stroke-dasharray="92 46"/>
      <line x1="112" y1="76" x2="128" y2="60" stroke="${solid}" stroke-width="2.4" stroke-linecap="round"/>
      <circle cx="204" cy="76" r="32" fill="${surface}" stroke="${border}" stroke-width="1.6"/>
      <circle cx="204" cy="76" r="22" stroke="${accent2}" stroke-width="2" stroke-dasharray="68 70"/>
      <line x1="204" y1="76" x2="218" y2="88" stroke="${text}" stroke-opacity="0.7" stroke-width="2.2" stroke-linecap="round"/>
      <rect x="272" y="44" width="136" height="62" rx="8" fill="${accent}" fill-opacity="0.1" stroke="${accent}" stroke-opacity="0.5" stroke-width="1.2"/>
      <path d="M290 66H348M290 84H388" stroke="${text}" stroke-opacity="0.6" stroke-width="2" stroke-linecap="round"/>
      <rect x="32" y="196" width="376" height="26" rx="6" fill="${accent}" fill-opacity="0.08" stroke="${border}"/>
      <rect x="40" y="202" width="184" height="14" rx="4" fill="${solid}" fill-opacity="0.85"/>
    </svg>`;
  }

  if (arch === "lookbook") {
    return `<svg viewBox="0 0 440 250" width="100%" height="100%" fill="none" aria-hidden="true">
      <defs>
        <linearGradient id="l_${uid}" x1="0" y1="0" x2="440" y2="250" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stop-color="${accent}" stop-opacity="0.16"/>
          <stop offset="100%" stop-color="${accent2}" stop-opacity="0.18"/>
        </linearGradient>
      </defs>
      <rect width="440" height="250" fill="url(#l_${uid})"/>
      <rect x="44" y="34" width="146" height="184" rx="14" fill="${surface}" stroke="${border}" stroke-width="1.4"/>
      <rect x="58" y="48" width="118" height="104" rx="10" fill="${accent}" fill-opacity="0.22"/>
      <circle cx="117" cy="100" r="28" fill="${surface}" stroke="${accent}" stroke-width="1.6"/>
      <circle cx="117" cy="100" r="11" fill="${solid}"/>
      <path d="M62 172H144M62 190H110" stroke="${text}" stroke-opacity="0.7" stroke-width="2.2" stroke-linecap="round"/>
      <rect x="214" y="54" width="182" height="144" rx="14" fill="${surface}" stroke="${accent}" stroke-opacity="0.45" stroke-width="1.4"/>
      <circle cx="256" cy="96" r="14" fill="${solid}"/><circle cx="292" cy="96" r="14" fill="${accent2}"/><circle cx="328" cy="96" r="14" fill="${muted}" fill-opacity="0.45"/>
      <rect x="236" y="132" width="138" height="16" rx="8" fill="${accent}" fill-opacity="0.16"/>
      <rect x="236" y="160" width="96" height="20" rx="10" fill="${solid}"/>
    </svg>`;
  }

  if (arch === "editorial" || arch === "civic") {
    return `<svg viewBox="0 0 440 250" width="100%" height="100%" fill="none" aria-hidden="true">
      <rect width="440" height="250" fill="${surface}"/>
      <line x1="28" y1="36" x2="412" y2="36" stroke="${text}" stroke-opacity="0.75" stroke-width="2"/>
      <line x1="28" y1="42" x2="412" y2="42" stroke="${border}" stroke-width="1"/>
      <rect x="28" y="60" width="212" height="152" rx="4" fill="${accent}" fill-opacity="0.08" stroke="${border}"/>
      <path d="M46 88H218M46 106H194M46 128H222M46 146H204M46 164H180M46 182H214" stroke="${text}" stroke-opacity="0.62" stroke-width="2" stroke-linecap="round"/>
      <rect x="258" y="60" width="154" height="152" rx="6" fill="${surface}" stroke="${accent}" stroke-opacity="0.5" stroke-width="1.4"/>
      <circle cx="335" cy="116" r="34" stroke="${accent}" stroke-width="1.5"/>
      <ellipse cx="335" cy="116" rx="16" ry="34" stroke="${accent2}" stroke-width="1.2"/>
      <line x1="301" y1="116" x2="369" y2="116" stroke="${accent}" stroke-width="1.2"/>
      <path d="M282 174H388M298 190H372" stroke="${muted}" stroke-opacity="0.7" stroke-width="2" stroke-linecap="round"/>
    </svg>`;
  }

  // Default: telemetry / SaaS / developer showcase
  return `<svg viewBox="0 0 440 250" width="100%" height="100%" fill="none" aria-hidden="true">
    <defs>
      <linearGradient id="t_${uid}" x1="0" y1="0" x2="0" y2="250" gradientUnits="userSpaceOnUse">
        <stop offset="0%" stop-color="${accent}" stop-opacity="0.32"/>
        <stop offset="100%" stop-color="${accent}" stop-opacity="0"/>
      </linearGradient>
    </defs>
    <rect width="440" height="250" fill="${surface}"/>
    <g stroke="${border}" stroke-width="0.8">
      <line x1="28" y1="68" x2="412" y2="68"/><line x1="28" y1="124" x2="412" y2="124"/><line x1="28" y1="180" x2="412" y2="180"/>
    </g>
    <path d="M28 188L96 154L154 166L222 104L296 122L364 62L412 74V212H28Z" fill="url(#t_${uid})"/>
    <path d="M28 188L96 154L154 166L222 104L296 122L364 62L412 74" stroke="${accent}" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/>
    <circle cx="222" cy="104" r="5" fill="${solid}" stroke="${surface}" stroke-width="2"/>
    <circle cx="364" cy="62" r="5.5" fill="${accent2}" stroke="${surface}" stroke-width="2"/>
    <rect x="44" y="34" width="118" height="46" rx="8" fill="${surface}" stroke="${border}" stroke-width="1.2"/>
    <path d="M58 50H116M58 64H142" stroke="${text}" stroke-opacity="0.7" stroke-width="2" stroke-linecap="round"/>
    <rect x="276" y="138" width="124" height="58" rx="8" fill="${surface}" stroke="${accent}" stroke-opacity="0.55" stroke-width="1.2"/>
    <path d="M292 158H364M292 174H382" stroke="${accent}" stroke-opacity="0.8" stroke-width="2" stroke-linecap="round"/>
  </svg>`;
}

/**
 * Generates varied bespoke SVG plates for gallery / lookbook items instead of blank colored slabs.
 */
export function renderThemeGalleryPlateSvg(
  manifest: CmsThemeManifest,
  plateIdx: number,
): string {
  const accent = escAttr(manifest.palette.accent);
  const accent2 = escAttr(manifest.palette.accent_secondary);
  const solid = escAttr(manifest.palette.accent_solid);
  const surface = escAttr(manifest.palette.surface);
  const border = escAttr(manifest.palette.border);
  const variant = plateIdx % 3;

  if (variant === 0) {
    return `<svg viewBox="0 0 320 170" width="100%" height="100%" fill="none" aria-hidden="true">
      <rect width="320" height="170" fill="${surface}"/>
      <circle cx="236" cy="58" r="56" fill="${accent}" fill-opacity="0.16"/>
      <circle cx="102" cy="116" r="42" stroke="${accent2}" stroke-opacity="0.55" stroke-width="1.5"/>
      <rect x="48" y="36" width="142" height="94" rx="10" fill="${surface}" stroke="${border}" stroke-width="1.4"/>
      <path d="M68 68L108 104L142 78L174 110" stroke="${accent}" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/>
      <circle cx="72" cy="54" r="5" fill="${solid}"/>
    </svg>`;
  }
  if (variant === 1) {
    return `<svg viewBox="0 0 320 170" width="100%" height="100%" fill="none" aria-hidden="true">
      <rect width="320" height="170" fill="${surface}"/>
      <path d="M24 128Q96 42 164 102T300 44" stroke="${accent}" stroke-width="2.4" stroke-linecap="round"/>
      <path d="M24 142Q106 78 176 118T300 84" stroke="${accent2}" stroke-opacity="0.55" stroke-width="1.6" stroke-dasharray="4 4"/>
      <rect x="190" y="96" width="94" height="46" rx="8" fill="${surface}" stroke="${accent}" stroke-opacity="0.5" stroke-width="1.2"/>
      <path d="M206 114H264M206 128H246" stroke="${solid}" stroke-width="2.2" stroke-linecap="round"/>
    </svg>`;
  }
  return `<svg viewBox="0 0 320 170" width="100%" height="100%" fill="none" aria-hidden="true">
    <rect width="320" height="170" fill="${surface}"/>
    <polygon points="84,132 160,36 236,132" fill="${accent}" fill-opacity="0.16" stroke="${accent}" stroke-width="1.8"/>
    <circle cx="160" cy="96" r="24" fill="${surface}" stroke="${accent2}" stroke-width="1.8"/>
    <circle cx="160" cy="96" r="8" fill="${solid}"/>
  </svg>`;
}
