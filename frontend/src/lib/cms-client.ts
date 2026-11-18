// [LAYER: UI]
import type {
  AppFile,
  AppSettings,
  CmsAppRecord,
  CmsChatMessage,
  CmsChatThread,
  CmsPageOverlay,
  CmsSiteAnalytics,
} from "@/types/galxai";
import type { LocalFabricSimulator } from "./local-fabric-simulator.ts";

export interface CmsTransportAdapter {
  settings: () => AppSettings;
  url: (path: string) => string;
  headers: (extra?: Record<string, string>) => Record<string, string>;
  fetchCmsOrFallback: <T>(
    path: string,
    init: RequestInit | undefined,
    fallback: () => T | Promise<T>,
  ) => Promise<T>;
  simulator: () => LocalFabricSimulator;
}

export class CmsClientOps {
  private readonly transport: CmsTransportAdapter;

  constructor(transport: CmsTransportAdapter) {
    this.transport = transport;
  }

  async listCmsApps(): Promise<CmsAppRecord[]> {
    const tenantId = this.transport.settings().tenantId;
    return this.transport.fetchCmsOrFallback("/v1/cms/apps", undefined, () =>
      Array.from(this.transport.simulator().cmsApps.values()).filter(
        (a) => a.tenant_id === tenantId,
      ),
    );
  }

  async createCmsApp(req: {
    app_id?: string;
    name: string;
    description: string;
    model: string;
    pool_id?: string | null;
    files: AppFile[];
    pages: CmsPageOverlay[];
  }): Promise<CmsAppRecord> {
    const tenantId = this.transport.settings().tenantId;
    return this.transport.fetchCmsOrFallback(
      "/v1/cms/apps",
      { method: "POST", body: JSON.stringify(req) },
      () => {
        const now = new Date().toISOString();
        const record: CmsAppRecord = {
          app_id: req.app_id ?? `cms_${Math.random().toString(36).slice(2, 10)}`,
          tenant_id: tenantId,
          name: req.name,
          description: req.description,
          model: req.model,
          pool_id: req.pool_id ?? null,
          files: req.files,
          pages: req.pages,
          micro_revision: 1,
          published: null,
          created_at: now,
          updated_at: now,
        };
        this.transport.simulator().cmsApps.set(`${record.tenant_id}:${record.app_id}`, record);
        return record;
      },
    );
  }

  async applyMicroUpdate(
    appId: string,
    req: { summary?: string; files?: AppFile[]; pages?: CmsPageOverlay[] },
  ): Promise<CmsAppRecord> {
    const tenantId = this.transport.settings().tenantId;
    const microFiles = req.files?.filter(
      (f) => f.path !== "press.runtime.json" && f.layer !== "press-core",
    );
    const wirePayload = {
      ...req,
      ...(microFiles ? { files: microFiles } : {}),
    };
    return this.transport.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}/micro`,
      { method: "POST", body: JSON.stringify(wirePayload) },
      () => {
        const key = `${tenantId}:${appId}`;
        const existing = this.transport.simulator().cmsApps.get(key);
        if (!existing) throw new Error(`CMS app '${appId}' not found`);
        const coreFiles = existing.files.filter(
          (f) => f.path === "press.runtime.json" || f.layer === "press-core",
        );
        const nextFiles =
          microFiles && microFiles.length > 0
            ? [...coreFiles, ...microFiles]
            : existing.files;
        const next: CmsAppRecord = {
          ...existing,
          description: req.summary ?? existing.description,
          files: nextFiles,
          pages: req.pages && req.pages.length > 0 ? req.pages : existing.pages,
          micro_revision: existing.micro_revision + 1,
          updated_at: new Date().toISOString(),
        };
        this.transport.simulator().cmsApps.set(key, next);
        return next;
      },
    );
  }

  async publishCmsApp(
    appId: string,
    req: {
      slug: string;
      visibility: "public" | "workspace" | "private";
      custom_domain?: string;
    },
  ): Promise<CmsAppRecord> {
    const tenantId = this.transport.settings().tenantId;
    return this.transport.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}/publish`,
      {
        method: "POST",
        body: JSON.stringify({
          publish_target: "heav3ns-press",
          slug: req.slug,
          visibility: req.visibility,
          custom_domain: req.custom_domain ?? null,
        }),
      },
      async () => this.transport.simulator().simulatePublishCmsApp(tenantId, appId, req),
    );
  }

  async unpublishCmsApp(appId: string): Promise<CmsAppRecord> {
    const tenantId = this.transport.settings().tenantId;
    return this.transport.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}/publish`,
      { method: "DELETE" },
      () => {
        const key = `${tenantId}:${appId}`;
        const existing = this.transport.simulator().cmsApps.get(key);
        if (!existing) throw new Error(`CMS app '${appId}' not found`);
        const next: CmsAppRecord = {
          ...existing,
          published: null,
          updated_at: new Date().toISOString(),
        };
        this.transport.simulator().cmsApps.set(key, next);
        return next;
      },
    );
  }

  async getCmsAnalytics(appId: string): Promise<CmsSiteAnalytics> {
    return this.transport.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}/analytics`,
      { method: "GET" },
      () => ({
        app_id: appId,
        slug: appId,
        total_visits: 0,
        unique_visitors: 0,
        bio_visits: 0,
        total_link_clicks: 0,
        page_views: {},
        link_clicks: {},
        daily_visits: [],
        referrer_counts: {},
        updated_at: new Date().toISOString(),
      }),
    );
  }

  async listOwnerChatThreads(appId: string): Promise<CmsChatThread[]> {
    return this.transport.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}/chat/threads`,
      { method: "GET" },
      () => [],
    );
  }

  async getOwnerChatThread(
    appId: string,
    threadId: string,
  ): Promise<{ thread: CmsChatThread; messages: CmsChatMessage[] }> {
    return this.transport.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}/chat/threads/${encodeURIComponent(threadId)}`,
      { method: "GET" },
      () => {
        throw new Error("Chat thread unavailable in offline simulation mode");
      },
    );
  }

  async replyToOwnerChatThread(
    appId: string,
    threadId: string,
    body: string,
    senderName?: string,
    isInternal?: boolean,
  ): Promise<{ thread: CmsChatThread; message: CmsChatMessage }> {
    return this.transport.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}/chat/threads/${encodeURIComponent(threadId)}/reply`,
      {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          body,
          sender_name: senderName,
          is_internal: isInternal ?? false,
        }),
      },
      () => {
        throw new Error("Owner chat reply unavailable in offline simulation mode");
      },
    );
  }

  async setOwnerChatThreadStatus(
    appId: string,
    threadId: string,
    status: "open" | "resolved",
  ): Promise<CmsChatThread> {
    return this.transport.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}/chat/threads/${encodeURIComponent(threadId)}/status`,
      {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ status }),
      },
      () => {
        throw new Error("Status update unavailable offline");
      },
    );
  }

  async setOwnerChatThreadTags(
    appId: string,
    threadId: string,
    tags: string[],
  ): Promise<CmsChatThread> {
    return this.transport.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}/chat/threads/${encodeURIComponent(threadId)}/tags`,
      {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ tags }),
      },
      () => {
        throw new Error("Tag update unavailable offline");
      },
    );
  }

  async suggestOwnerChatReply(
    appId: string,
    threadId: string,
  ): Promise<{ suggested_reply: string; referenced_pages: string[] }> {
    return this.transport.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}/chat/threads/${encodeURIComponent(threadId)}/suggest`,
      { method: "POST" },
      () => ({ suggested_reply: "", referenced_pages: [] }),
    );
  }

  async markOwnerChatThreadSeen(appId: string, threadId: string): Promise<void> {
    await this.transport
      .fetchCmsOrFallback(
        `/v1/cms/apps/${encodeURIComponent(appId)}/chat/threads/${encodeURIComponent(threadId)}/seen`,
        { method: "POST" },
        () => undefined,
      )
      .catch(() => undefined);
  }

  async sendOwnerTyping(
    appId: string,
    threadId: string,
    isTyping: boolean,
  ): Promise<void> {
    await this.transport
      .fetchCmsOrFallback(
        `/v1/cms/apps/${encodeURIComponent(appId)}/chat/threads/${encodeURIComponent(threadId)}/typing`,
        {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ is_typing: isTyping }),
        },
        () => undefined,
      )
      .catch(() => undefined);
  }

  async setOwnerChatPresence(appId: string, online: boolean): Promise<void> {
    await this.transport
      .fetchCmsOrFallback(
        `/v1/cms/apps/${encodeURIComponent(appId)}/chat/presence`,
        {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ online }),
        },
        () => undefined,
      )
      .catch(() => undefined);
  }

  subscribeOwnerChatEvents(
    appId: string,
    onEvent: (eventName: string, data: unknown) => void,
  ): () => void {
    const controller = new AbortController();
    const url = this.transport.url(`/v1/cms/apps/${encodeURIComponent(appId)}/chat/events`);
    const waitAbortable = (ms: number) =>
      new Promise<void>((resolve) => {
        if (controller.signal.aborted) return resolve();
        const tid = setTimeout(() => {
          controller.signal.removeEventListener("abort", onAbort);
          resolve();
        }, ms);
        const onAbort = () => {
          clearTimeout(tid);
          resolve();
        };
        controller.signal.addEventListener("abort", onAbort, { once: true });
      });

    void (async () => {
      let backoffMs = 1000;
      while (!controller.signal.aborted) {
        try {
          const res = await fetch(url, {
            headers: this.transport.headers(),
            signal: controller.signal,
          });
          if (res.status === 401 || res.status === 403) break;
          if (res.ok && res.body) {
            backoffMs = 1000;
            const reader = res.body.getReader();
            const decoder = new TextDecoder();
            let buffer = "";
            while (!controller.signal.aborted) {
              const { done, value } = await reader.read();
              if (done) break;
              buffer += decoder.decode(value, { stream: true });
              const frames = buffer.split(/\n\n/);
              buffer = frames.pop() ?? "";
              for (const frame of frames) {
                let evName = "message";
                const dataLines: string[] = [];
                for (const line of frame.split("\n")) {
                  if (line.startsWith("event:")) evName = line.slice(6).trim();
                  else if (line.startsWith("data:")) dataLines.push(line.slice(5).trim());
                }
                if (dataLines.length > 0) {
                  try {
                    onEvent(evName, JSON.parse(dataLines.join("\n")));
                  } catch {
                    // ignore keepalive / non-JSON frame
                  }
                }
              }
            }
          }
        } catch {
          // Ignore abort / transient offline disconnect
        }
        if (controller.signal.aborted) break;
        await waitAbortable(backoffMs);
        backoffMs = Math.min(backoffMs * 2, 15000);
      }
    })();
    return () => controller.abort();
  }

  async deleteCmsApp(appId: string): Promise<void> {
    const tenantId = this.transport.settings().tenantId;
    return this.transport.fetchCmsOrFallback(
      `/v1/cms/apps/${encodeURIComponent(appId)}`,
      { method: "DELETE" },
      () => {
        this.transport.simulator().cmsApps.delete(`${tenantId}:${appId}`);
      },
    );
  }
}
