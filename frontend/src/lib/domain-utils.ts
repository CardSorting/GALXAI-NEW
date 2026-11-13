// [LAYER: UI]

export const PARENT_CMS_DOMAIN = "galx.ai";

const RESERVED_SUBDOMAINS = new Set([
  "api",
  "admin",
  "healthz",
  "readyz",
  "metrics",
  "internal",
  "v1",
  "feed",
  "sitemap",
  "www",
]);

export function slugifyDomainLabel(raw: string, fallbackId = "site"): string {
  const cleaned = raw
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .replace(/-{2,}/g, "-");
  const candidate = cleaned.slice(0, 52).replace(/-+$/g, "");
  if (candidate && !RESERVED_SUBDOMAINS.has(candidate)) {
    return candidate;
  }
  const fallback = fallbackId
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "")
    .slice(0, 12);
  return fallback || "site";
}

export function isValidDnsLabel(slug: string): boolean {
  const s = slug.trim().toLowerCase();
  if (!s || s.length > 63) return false;
  if (s.startsWith("-") || s.endsWith("-") || s.includes("--")) return false;
  if (!/^[a-z0-9-]+$/.test(s)) return false;
  return !RESERVED_SUBDOMAINS.has(s);
}

/**
 * Allocates a collision-free `<slug>.galx.ai` subdomain for an app,
 * appending a deterministic short `appId` suffix (and counter if needed)
 * whenever the base label is already claimed by another app.
 */
export function allocateUniqueSubdomain(
  desiredOrName: string,
  appId: string,
  takenSlugs: Iterable<string>,
): string {
  const taken = new Set(Array.from(takenSlugs, (s) => s.trim().toLowerCase()));
  const base = slugifyDomainLabel(desiredOrName, appId);
  if (!taken.has(base)) return base;

  const idSuffix =
    appId
      .toLowerCase()
      .replace(/[^a-z0-9]/g, "")
      .slice(-6) || "app";
  const clippedBase = base.slice(0, Math.max(1, 63 - idSuffix.length - 1)).replace(/-+$/g, "");
  const candidate = `${clippedBase}-${idSuffix}`;
  if (!taken.has(candidate)) return candidate;

  for (let n = 2; n < 1000; n += 1) {
    const numSuffix = `${idSuffix}${n}`;
    const head = base.slice(0, Math.max(1, 63 - numSuffix.length - 1)).replace(/-+$/g, "");
    const next = `${head}-${numSuffix}`;
    if (!taken.has(next)) return next;
  }
  return candidate;
}

export function buildAppDomain(slug: string): string {
  const clean = slug.trim().toLowerCase() || "site";
  return `${clean}.${PARENT_CMS_DOMAIN}`;
}

export function normalizeCustomDomain(raw?: string | null): string | undefined {
  const cleaned = raw?.trim().replace(/\.+$/, "").toLowerCase();
  return cleaned || undefined;
}

/**
 * Validates an optional custom domain (bare FQDN without scheme, port, or path),
 * rejecting `localhost`, raw IP addresses, and `galx.ai` / `*.galx.ai`.
 * Returns `null` when valid, or a human-readable error message when invalid.
 */
export function validateCustomDomain(raw?: string | null): string | null {
  const trimmed = raw?.trim() ?? "";
  if (!trimmed) return null;
  if (
    trimmed.includes("://") ||
    trimmed.includes("/") ||
    trimmed.includes(":") ||
    trimmed.includes("?") ||
    trimmed.includes("#") ||
    trimmed.includes("@") ||
    /\s/.test(trimmed)
  ) {
    return "Enter a bare hostname without https://, port, or path (e.g. app.yourdomain.com)";
  }
  const domain = trimmed.replace(/\.+$/, "").toLowerCase();
  if (domain.length > 253) {
    return "Custom domain must be 253 characters or fewer";
  }
  if (domain === PARENT_CMS_DOMAIN || domain.endsWith(`.${PARENT_CMS_DOMAIN}`)) {
    return `Cannot use ${PARENT_CMS_DOMAIN} as a custom domain; edit the subdomain above instead`;
  }
  if (
    domain === "localhost" ||
    domain.endsWith(".localhost") ||
    domain.endsWith(".local") ||
    domain.endsWith(".internal")
  ) {
    return "Local or internal hostnames cannot be used as a custom domain";
  }
  const labels = domain.split(".");
  if (labels.length < 2) {
    return "Custom domain must include a valid domain and TLD";
  }
  for (const label of labels) {
    if (
      !label ||
      label.length > 63 ||
      label.startsWith("-") ||
      label.endsWith("-") ||
      !/^[a-z0-9-]+$/.test(label)
    ) {
      return `Invalid DNS label '${label}' in custom domain`;
    }
  }
  const tld = labels[labels.length - 1] ?? "";
  if (tld.length < 2 || !/^[a-z]+$/.test(tld)) {
    return "Custom domain must end with a valid alphabetic TLD";
  }
  return null;
}

export function buildAppUrl(slug: string, customDomain?: string | null): string {
  const custom = normalizeCustomDomain(customDomain);
  if (custom && !validateCustomDomain(custom)) return `https://${custom}`;
  return `https://${buildAppDomain(slug)}`;
}

