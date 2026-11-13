// [LAYER: UI]
import { extractMicroPagesFromFiles } from "@/lib/app-builder";
import { buildAppDomain, buildAppUrl } from "@/lib/domain-utils";
import type { GalxaiClient } from "@/lib/galxai-client";
import type { BuilderApp, CmsAppRecord, PublishedState } from "@/types/galxai";

export function toPublishedState(record: CmsAppRecord): PublishedState | undefined {
  const authPub = record.published;
  if (!authPub) return undefined;
  return {
    isPublished: authPub.is_published,
    publishTarget: "heav3ns-press",
    microEngine: "heav3ns-micro",
    microRevision: authPub.micro_revision,
    slug: authPub.slug,
    domain: authPub.domain ?? buildAppDomain(authPub.slug),
    publishedUrl:
      authPub.published_url ?? buildAppUrl(authPub.slug, authPub.custom_domain),
    visibility: authPub.visibility,
    customDomain: authPub.custom_domain ?? undefined,
    publishedAt: authPub.published_at,
  };
}

export async function publishAppWithFallback(
  client: GalxaiClient,
  appId: string,
  targetApp: BuilderApp | undefined,
  normalizedPublished: PublishedState,
): Promise<CmsAppRecord> {
  try {
    return await client.publishCmsApp(appId, {
      slug: normalizedPublished.slug,
      visibility: normalizedPublished.visibility,
      custom_domain: normalizedPublished.customDomain,
    });
  } catch (firstErr) {
    if (!targetApp) throw firstErr;
    await client
      .createCmsApp({
        app_id: targetApp.id,
        name: targetApp.name,
        description: targetApp.description,
        model: targetApp.model,
        pool_id: targetApp.pool_id,
        files: targetApp.files,
        pages: extractMicroPagesFromFiles(targetApp.files),
      })
      .catch(() => undefined);
    return await client.publishCmsApp(appId, {
      slug: normalizedPublished.slug,
      visibility: normalizedPublished.visibility,
      custom_domain: normalizedPublished.customDomain,
    });
  }
}

