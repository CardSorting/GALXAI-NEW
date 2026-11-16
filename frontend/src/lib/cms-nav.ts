// [LAYER: UI]
import type { CmsNavPlacement, CmsPageOverlay } from "@/types/galxai";

export const MAX_INLINE_NO_OVERFLOW = 5;
export const MAX_INLINE_WITH_OVERFLOW = 4;

export interface SiteNavGroup {
  label: string;
  pages: CmsPageOverlay[];
}

export interface SiteNavigationPlan {
  primaryPages: CmsPageOverlay[];
  overflowPages: CmsPageOverlay[];
  overflowGroups: SiteNavGroup[];
  footerColumns: SiteNavGroup[];
  routablePages: CmsPageOverlay[];
  availableGroups: string[];
}

export function normalizeNavPlacement(page: CmsPageOverlay): CmsNavPlacement {
  const raw = page.nav_placement?.trim();
  if (raw === "header" || raw === "footer" || raw === "hidden") return raw;
  return "auto";
}

function groupIntoSections(
  pages: CmsPageOverlay[],
  fallbackFor: (page: CmsPageOverlay) => string,
): SiteNavGroup[] {
  const order: string[] = [];
  const map = new Map<string, CmsPageOverlay[]>();
  for (const page of pages) {
    const label = page.nav_group?.trim() || fallbackFor(page);
    if (!map.has(label)) {
      order.push(label);
      map.set(label, []);
    }
    map.get(label)!.push(page);
  }
  return order.map((label) => ({ label, pages: map.get(label)! }));
}

/**
 * Deterministic navigation & routing partition for growing CMS sites:
 * - Shows up to 5 inline header links cleanly on small sites
 * - Caps top bar at 4 links + "More (+N)" overflow menu once 6+ header candidates exist
 * - Surfaces footer-only & overflow pages in <= 3 clean multi-column footer groups
 * - Omits "hidden" pages from chrome while keeping them directly routable (#/slug)
 */
export function resolveSiteNavigation(pages: CmsPageOverlay[]): SiteNavigationPlan {
  const headerPinned: CmsPageOverlay[] = [];
  const headerAuto: CmsPageOverlay[] = [];
  const routablePages: CmsPageOverlay[] = [];

  for (const p of pages) {
    const placement = normalizeNavPlacement(p);
    if (placement !== "hidden") routablePages.push(p);
    if (placement === "header") headerPinned.push(p);
    else if (placement === "auto") headerAuto.push(p);
  }

  const headerCandidates = [...headerPinned, ...headerAuto];
  const primaryPages =
    headerCandidates.length <= MAX_INLINE_NO_OVERFLOW
      ? headerCandidates
      : headerCandidates.slice(0, MAX_INLINE_WITH_OVERFLOW);
  const overflowPages =
    headerCandidates.length <= MAX_INLINE_NO_OVERFLOW
      ? []
      : headerCandidates.slice(MAX_INLINE_WITH_OVERFLOW);

  const overflowSlugs = new Set(overflowPages.map((p) => p.slug));
  const overflowGroups = groupIntoSections(overflowPages, () => "More Pages");

  const rawFooterGroups = groupIntoSections(routablePages, (p) =>
    normalizeNavPlacement(p) === "footer" || overflowSlugs.has(p.slug)
      ? "More Pages"
      : "Explore",
  );

  // Fold extra topic groups past 3 columns so no routable page drops from footer chrome
  const footerColumns: SiteNavGroup[] = [];
  rawFooterGroups.forEach((grp, idx) => {
    if (idx < 3) {
      footerColumns.push({ label: grp.label, pages: [...grp.pages] });
    } else {
      const target = footerColumns[2];
      target.label = "More & Archive";
      target.pages.push(...grp.pages);
    }
  });

  const groupSet = new Set<string>();
  for (const p of routablePages) {
    const g = p.nav_group?.trim();
    if (g) groupSet.add(g);
  }

  return {
    primaryPages,
    overflowPages,
    overflowGroups,
    footerColumns,
    routablePages,
    availableGroups: Array.from(groupSet),
  };
}

export function describePageNavLocation(
  page: CmsPageOverlay,
  plan: SiteNavigationPlan,
): string {
  const placement = normalizeNavPlacement(page);
  if (placement === "hidden") return "Unlisted (direct #/slug route only)";
  if (placement === "footer") return "Footer directory & mobile menu";
  if (plan.primaryPages.some((p) => p.slug === page.slug)) {
    return "Top header bar & footer directory";
  }
  return "Header More ▾ dropdown & footer";
}

export function describePageSeoStatus(page: CmsPageOverlay): string {
  const placement = normalizeNavPlacement(page);
  if (placement === "hidden") {
    return "noindex · excluded from Sitemap, RSS, Atom & llms.txt";
  }
  return "Indexed in Sitemap, RSS, Atom, JSON Feed & llms.txt";
}
