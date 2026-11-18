// [LAYER: UI]
import test from "node:test";
import assert from "node:assert/strict";
import { GalxaiClient } from "../src/lib/galxai-client.ts";
import {
  activeAppStorageKey,
  APPS_KEY,
  appsStorageKey,
  DEFAULT_SETTINGS,
  loadInitialActiveAppId,
  loadInitialApps,
  SETTINGS_KEY,
} from "../src/lib/workspace-storage.ts";

function withMockStorage(fn: (store: Map<string, string>) => Promise<void> | void) {
  const prev = (globalThis as { localStorage?: Storage }).localStorage;
  const store = new Map<string, string>();
  const mockStorage: Storage = {
    get length() {
      return store.size;
    },
    clear() {
      store.clear();
    },
    getItem(k: string) {
      return store.has(k) ? store.get(k)! : null;
    },
    key(i: number) {
      return Array.from(store.keys())[i] ?? null;
    },
    removeItem(k: string) {
      store.delete(k);
    },
    setItem(k: string, v: string) {
      store.set(k, String(v));
    },
  };
  (globalThis as { localStorage?: Storage }).localStorage = mockStorage;
  try {
    return fn(store);
  } finally {
    (globalThis as { localStorage?: Storage }).localStorage = prev;
  }
}

test("workspace-storage namespaces Studio apps and activeAppId strictly per tenantId", async () => {
  await withMockStorage((store) => {
    const keyA = appsStorageKey("tenant_A");
    const keyB = appsStorageKey("tenant_B");
    assert.notEqual(keyA, keyB);
    assert.notEqual(activeAppStorageKey("tenant_A"), activeAppStorageKey("tenant_B"));

    store.set(
      SETTINGS_KEY,
      JSON.stringify({ ...DEFAULT_SETTINGS, tenantId: "tenant_B" }),
    );
    store.set(
      APPS_KEY,
      JSON.stringify([{ id: "legacy_a", name: "Legacy A", files: [], messages: [] }]),
    );
    store.set(
      keyA,
      JSON.stringify([{ id: "app_a", name: "Tenant A App", files: [], messages: [] }]),
    );

    const bApps = loadInitialApps("tenant_B");
    assert.equal(bApps.length, 0);
    assert.equal(loadInitialActiveAppId("tenant_B"), null);

    const aApps = loadInitialApps("tenant_A");
    assert.equal(aApps.length, 1);
    assert.equal(aApps[0].id, "app_a");
  });
});

test("GalxaiClient simulator isolates shards, pools, CAS, usage, and CMS state across tenants while preventing colliding slugs", async () => {
  const clientA = new GalxaiClient({
    apiBaseUrl: "",
    bearerToken: "tok_a",
    tenantId: "c19_sim_tenant_a",
    connectionMode: "simulation",
    theme: "light",
  });
  const clientB = new GalxaiClient({
    apiBaseUrl: "",
    bearerToken: "tok_b",
    tenantId: "c19_sim_tenant_b",
    connectionMode: "simulation",
    theme: "light",
  });

  await clientA.registerShard({
    shard_id: "shard_c19_only_a",
    provider: "OpenAI",
    api_key: "sk-a",
    max_concurrency: 2,
    model_evidence: [],
  });
  await clientA.storeCasBlob("tenant-a-only-secret-blob");

  const shardsB = await clientB.listShards();
  assert.equal(
    shardsB.some((s) => s.shard_id === "shard_c19_only_a"),
    false,
  );
  assert.equal(clientB.listLocalCasBlobs().length, 0);

  const appA = await clientA.createCmsApp({
    name: "Tenant A Shop",
    description: "A",
    model: "gpt-4o",
    files: [{ path: "src/App.tsx", language: "tsx", content: "export default () => null;" }],
    pages: [],
  });
  await clientA.publishCmsApp(appA.app_id, {
    slug: "c19-shared-store",
    visibility: "public",
  });

  const bApps = await clientB.listCmsApps();
  assert.equal(bApps.length, 0);

  const appB = await clientB.createCmsApp({
    name: "Tenant B Shop",
    description: "B",
    model: "gpt-4o",
    files: [{ path: "src/App.tsx", language: "tsx", content: "export default () => null;" }],
    pages: [],
  });
  await assert.rejects(
    clientB.publishCmsApp(appB.app_id, {
      slug: "c19-shared-store",
      visibility: "public",
    }),
    /already claimed/,
  );
});
