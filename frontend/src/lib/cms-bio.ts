// [LAYER: UI]
import type { BioLinkItem, CmsPageOverlay, CmsSectionBlock } from "@/types/galxai";

export interface SocialPlatformSpec {
  id: string;
  label: string;
  buildUrl: (handle: string) => string;
}

const SOCIAL_PLATFORMS: Record<string, SocialPlatformSpec> = {
  instagram: {
    id: "instagram",
    label: "Instagram",
    buildUrl: (h) => `https://instagram.com/${h.replace(/^@+/, "")}`,
  },
  x: {
    id: "x",
    label: "X (Twitter)",
    buildUrl: (h) => `https://x.com/${h.replace(/^@+/, "")}`,
  },
  twitter: {
    id: "x",
    label: "X (Twitter)",
    buildUrl: (h) => `https://x.com/${h.replace(/^@+/, "")}`,
  },
  youtube: {
    id: "youtube",
    label: "YouTube",
    buildUrl: (h) => `https://youtube.com/@${h.replace(/^@+/, "")}`,
  },
  github: {
    id: "github",
    label: "GitHub",
    buildUrl: (h) => `https://github.com/${h.replace(/^@+/, "")}`,
  },
  tiktok: {
    id: "tiktok",
    label: "TikTok",
    buildUrl: (h) => `https://tiktok.com/@${h.replace(/^@+/, "")}`,
  },
  linkedin: {
    id: "linkedin",
    label: "LinkedIn",
    buildUrl: (h) => `https://linkedin.com/in/${h.replace(/^@+/, "")}`,
  },
  discord: {
    id: "discord",
    label: "Discord",
    buildUrl: (h) => `https://discord.gg/${h.replace(/^@+/, "")}`,
  },
  substack: {
    id: "substack",
    label: "Substack",
    buildUrl: (h) => `https://${h.replace(/^@+/, "")}.substack.com`,
  },
  spotify: {
    id: "spotify",
    label: "Spotify",
    buildUrl: (h) => `https://open.spotify.com/search/${encodeURIComponent(h)}`,
  },
  twitch: {
    id: "twitch",
    label: "Twitch",
    buildUrl: (h) => `https://twitch.tv/${h.replace(/^@+/, "")}`,
  },
  email: {
    id: "email",
    label: "Email",
    buildUrl: (h) => (h.startsWith("mailto:") ? h : `mailto:${h}`),
  },
  website: {
    id: "website",
    label: "Website",
    buildUrl: (h) => (h.startsWith("http://") || h.startsWith("https://") ? h : `https://${h}`),
  },
};

export const SUPPORTED_BIO_PLATFORMS = [
  "instagram",
  "x",
  "youtube",
  "github",
  "tiktok",
  "linkedin",
  "discord",
  "substack",
  "spotify",
  "twitch",
  "email",
  "website",
] as const;

export function normalizeSocialAccount(
  platformRaw: string,
  handleOrUrl: string,
  customLabel?: string,
): BioLinkItem {
  const key = platformRaw.trim().toLowerCase();
  const spec = SOCIAL_PLATFORMS[key] ?? SOCIAL_PLATFORMS.website;
  const raw = handleOrUrl.trim();
  const isFullUrl =
    raw.startsWith("https://") || raw.startsWith("http://") || raw.startsWith("mailto:");
  const href = isFullUrl ? raw : spec.buildUrl(raw || "creator");
  const cleanHandle = !isFullUrl && raw
    ? key === "email" || key === "website"
      ? raw
      : raw.startsWith("@")
        ? raw
        : `@${raw}`
    : undefined;
  const label = customLabel?.trim() || (cleanHandle ? `${spec.label} · ${cleanHandle}` : spec.label);
  const slugId = (customLabel || spec.id)
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "") || "link";

  return {
    id: slugId,
    platform: spec.id,
    label,
    handle: cleanHandle,
    href,
  };
}

export function createBioPageOverlay(
  siteTitle: string,
  initialLinks: BioLinkItem[] = [],
): CmsPageOverlay {
  const handle = `@${siteTitle.toLowerCase().replace(/[^a-z0-9]+/g, "").slice(0, 20) || "creator"}`;
  const linksSection: CmsSectionBlock = {
    id: `sec-links-${Date.now().toString(36)}`,
    type: "links",
    heading: siteTitle,
    handle,
    bio: `Official links, social accounts, and highlights for ${siteTitle}.`,
    items: initialLinks,
  };

  return {
    slug: "bio",
    title: "Link in Bio",
    badge: "Link in Bio",
    summary: `All official links and accounts for ${siteTitle}.`,
    body: [
      "Zero-maintenance Link-in-Bio page synced with your published CMS theme.",
      "Chat with the builder or use Studio to add, update, or remove connected accounts anytime.",
    ],
    sections: [linksSection],
    nav_placement: "header",
    nav_group: "Social",
  };
}

function ensureBioLinksSection(
  pages: CmsPageOverlay[],
  siteTitle: string,
): { nextPages: CmsPageOverlay[]; bioIdx: number; secIdx: number } {
  let bioIdx = pages.findIndex((p) => p.slug === "bio");
  const nextPages: CmsPageOverlay[] = pages.map((p) => ({
    ...p,
    sections: p.sections ? [...p.sections] : [],
  }));

  if (bioIdx < 0) {
    nextPages.unshift(createBioPageOverlay(siteTitle, []));
    bioIdx = 0;
  }

  let secIdx = (nextPages[bioIdx].sections ?? []).findIndex((s) => s.type === "links");
  if (secIdx < 0) {
    const newSec: CmsSectionBlock = {
      id: `sec-links-${Date.now().toString(36)}`,
      type: "links",
      heading: siteTitle,
      handle: `@${siteTitle.toLowerCase().replace(/[^a-z0-9]+/g, "").slice(0, 20) || "creator"}`,
      bio: nextPages[bioIdx].summary || `Official links for ${siteTitle}.`,
      items: [],
    };
    nextPages[bioIdx].sections = [newSec, ...(nextPages[bioIdx].sections ?? [])];
    secIdx = 0;
  }

  return { nextPages, bioIdx, secIdx };
}

function parseAccountMentions(prompt: string): BioLinkItem[] {
  const found: BioLinkItem[] = [];
  const seen = new Set<string>();

  const platformNames = Object.keys(SOCIAL_PLATFORMS).join("|");
  const pairRegex = new RegExp(
    `\\b(${platformNames})\\b\\s*(?::|is|to|at)?\\s*(https?:\\/\\/[^\\s,;]+|mailto:[^\\s,;]+|@[a-zA-Z0-9._-]+|[a-zA-Z0-9._-]+\\.[a-z]{2,}[^\\s,;]*|[a-zA-Z0-9._-]{2,})`,
    "gi",
  );

  let m: RegExpExecArray | null;
  while ((m = pairRegex.exec(prompt)) !== null) {
    const platform = m[1].toLowerCase();
    const val = m[2].replace(/[.,;!?]+$/, "");
    if (["to", "my", "the", "and", "with", "link", "bio", "page", "in"].includes(val.toLowerCase())) {
      continue;
    }
    const item = normalizeSocialAccount(platform, val);
    let uniqueId = item.id;
    let suffix = 2;
    while (seen.has(uniqueId)) {
      uniqueId = `${item.id}-${suffix}`;
      suffix++;
    }
    seen.add(uniqueId);
    found.push({ ...item, id: uniqueId });
  }

  // Also parse explicit "add link <Label> https://..."
  const customLinkRegex = /(?:add|update|set)\s+(?:custom\s+)?link\s+([a-zA-Z0-9 _-]{2,32}?)\s+(https?:\/\/[^\s,;]+)/gi;
  while ((m = customLinkRegex.exec(prompt)) !== null) {
    const label = m[1].trim();
    const url = m[2].replace(/[.,;!?]+$/, "");
    const item = normalizeSocialAccount("website", url, label);
    if (!seen.has(item.id)) {
      seen.add(item.id);
      found.push(item);
    }
  }

  return found;
}

export type BioChatUpdateResult =
  | { matched: false }
  | { matched: true; pages: CmsPageOverlay[]; summary: string };

/**
 * Dynamically creates or updates Link-in-Bio accounts, handle, bio copy, and links
 * directly from natural-language builder chat prompts.
 */
export function parseBioChatIntent(
  prompt: string,
  pages: CmsPageOverlay[],
  siteTitle: string,
): BioChatUpdateResult {
  const lower = prompt.toLowerCase();
  const isRemoval = /\b(remove|delete|drop|unlink)\b/.test(lower);
  const mentionsBio =
    /\b(link\s*in\s*bio|linktree|bio\s*page|bio\s*links?|social\s*accounts?|my\s*accounts?)\b/.test(
      lower,
    );
  const parsedAccounts = parseAccountMentions(prompt);

  if (isRemoval && (mentionsBio || Object.keys(SOCIAL_PLATFORMS).some((p) => lower.includes(p)))) {
    const { nextPages, bioIdx, secIdx } = ensureBioLinksSection(pages, siteTitle);
    const sec = nextPages[bioIdx].sections![secIdx];
    if (sec.type === "links") {
      const before = sec.items.length;
      const filtered = sec.items.filter((item) => {
        const platMatch = lower.includes(item.platform.toLowerCase());
        const labelMatch = lower.includes(item.label.toLowerCase());
        return !(platMatch || labelMatch);
      });
      if (filtered.length < before) {
        nextPages[bioIdx].sections![secIdx] = { ...sec, items: filtered };
        return {
          matched: true,
          pages: nextPages,
          summary: `Removed ${before - filtered.length} link(s) from your Link in Bio page.`,
        };
      }
    }
  }

  const handleMatch = prompt.match(/(?:bio\s+)?handle\s*(?:to|is|:)?\s*(@?[a-zA-Z0-9._-]{2,32})/i);
  const headlineMatch = prompt.match(/(?:bio\s+(?:title|headline|bio|description))\s*(?:to|is|:)\s*"?([^"\n]{3,140})"?/i);

  if (!mentionsBio && parsedAccounts.length === 0 && !handleMatch && !headlineMatch) {
    return { matched: false };
  }

  const { nextPages, bioIdx, secIdx } = ensureBioLinksSection(pages, siteTitle);
  const sec = nextPages[bioIdx].sections![secIdx];
  if (sec.type !== "links") return { matched: false };

  let nextItems = [...sec.items];
  for (const incoming of parsedAccounts) {
    const existingIdx = nextItems.findIndex(
      (i) => i.id === incoming.id || (i.platform === incoming.platform && incoming.platform !== "website"),
    );
    if (existingIdx >= 0) {
      nextItems[existingIdx] = incoming;
    } else {
      nextItems.push(incoming);
    }
  }

  const nextHandle = handleMatch
    ? handleMatch[1].startsWith("@")
      ? handleMatch[1]
      : `@${handleMatch[1]}`
    : sec.handle;
  const nextBio = headlineMatch ? headlineMatch[1].trim() : sec.bio;

  nextPages[bioIdx].sections![secIdx] = {
    ...sec,
    handle: nextHandle,
    bio: nextBio,
    items: nextItems,
  };

  const parts: string[] = [];
  if (parsedAccounts.length > 0) {
    parts.push(
      `updated ${parsedAccounts.length} account link(s) (${parsedAccounts.map((a) => a.label).join(", ")})`,
    );
  }
  if (nextHandle && handleMatch) parts.push(`set handle to ${nextHandle}`);
  if (nextBio && headlineMatch) parts.push(`updated bio copy`);
  if (parts.length === 0) parts.push("enabled Link in Bio page (/bio)");

  return {
    matched: true,
    pages: nextPages,
    summary: `HEAV3NS-MICRO ${parts.join(" and ")} on your Link in Bio page.`,
  };
}
