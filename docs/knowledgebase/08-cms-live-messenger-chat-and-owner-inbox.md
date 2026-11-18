<!-- [LAYER: UI] -->

# KB-08: CMS Live Messenger Chat & Multi-Tenant Owner Inbox

Every published **HEAV3NS-PRESS** / **HEAV3NS-MICRO** CMS site provides a Facebook Messenger-style **Live Chat** experience directly on its Contact page (`/pages/contact`), an interactive **Floating Chat Drawer + Proactive Teaser** across non-contact pages, and a multi-tenant **Owner Messenger Inbox** (`/inbox/:appId`) with real-time Server-Sent Events (SSE), private internal whisper notes, visitor journey context, conversation tags, site-grounded AI draft replies, Away auto-acknowledgement, and CSAT feedback.

---

## 1. Zone Ownership & Modules

| Layer | Module(s) | Responsibility |
| :--- | :--- | :--- |
| `DOMAIN` | [`src/domain/cms/chat.rs`](../../src/domain/cms/chat.rs), [`src/domain/cms/chat_commands.rs`](../../src/domain/cms/chat_commands.rs), [`src/domain/cms/i18n.rs`](../../src/domain/cms/i18n.rs), [`src/domain/interfaces/mod.rs`](../../src/domain/interfaces/mod.rs) | Pure 0% I/O `ChatSenderRole`, `CmsChatMessage` (`is_internal`), `CmsChatThread` (`visitor_email`, `visitor_locale`, `source_page`, `topic`, `visited_pages`, `tags`, `status`, `csat_rating`, `csat_comment`), `PostChatMessageInput`, `PostChatOutcome`, sanitization helpers, `draft_owner_reply_from_site`, and `ICmsBridge` chat ports. |
| `CORE` | [`src/execution.rs`](../../src/execution.rs) | `HeavensFabric` `cms_chat_tx` (`tokio::sync::broadcast::channel(256)`) and `app_id`-tagged `CmsChatSignal` (`Message`, `Typing`, `Seen`, `Status`, `Csat`, `Presence`) for O(1) SSE tenant routing. |
| `INFRASTRUCTURE` | [`src/infrastructure/cms_chat.rs`](../../src/infrastructure/cms_chat.rs), [`src/infrastructure/press_bridge.rs`](../../src/infrastructure/press_bridge.rs) | R2-backed `CmsChatStore` (`cms/chat/{slug}/threads.json` and `cms/chat/{slug}/threads/{thread_id}.json`), SHA-256 `visitor_token_hash` capability enforcement, open-first overflow eviction (`MAX_THREADS_PER_SITE = 200`, `MAX_MESSAGES_PER_THREAD = 200`), 60s owner presence TTL, and Away auto-reply generation. |
| `UI` (Rust) | [`src/ui/cms_chat_api.rs`](../../src/ui/cms_chat_api.rs), [`src/ui/cms_messenger_renderer.rs`](../../src/ui/cms_messenger_renderer.rs), [`src/ui/cms_renderer.rs`](../../src/ui/cms_renderer.rs) | Visitor & owner REST/SSE router (`cms_chat_router`), shared `signal_to_sse_event` encoder, `render_contact_messenger_html`, and `render_floating_messenger_launcher_html`. |
| `UI` (Frontend) | [`frontend/src/components/workspace/CmsChatInbox.tsx`](../../frontend/src/components/workspace/CmsChatInbox.tsx), [`frontend/src/components/workspace/CmsChatThreadList.tsx`](../../frontend/src/components/workspace/CmsChatThreadList.tsx), [`frontend/src/components/workspace/WorkspaceHeader.tsx`](../../frontend/src/components/workspace/WorkspaceHeader.tsx), [`frontend/src/lib/galxai-client.ts`](../../frontend/src/lib/galxai-client.ts), [`frontend/src/lib/cms-app-source.ts`](../../frontend/src/lib/cms-app-source.ts) | Two-pane Owner Inbox (`/inbox/:appId`) with `fetch` + `ReadableStream` SSE, internal note mode, tag editor, page journey strip, visitor locale pill (`visitor_locale`), AI Draft Copilot button, canned macros, presence heartbeat, Workspace Header shortcut, and unconditional Contact page Messenger widget in React bundles. |

---

## 2. Visitor & Owner HTTP / SSE Endpoints

| Endpoint | Auth | Caching | Behavior |
| :--- | :--- | :--- | :--- |
| `POST /v1/cms/sites/:slug/chat/messages` | Public (creates thread + mints `vis_*` token) or matching `visitor_token` | `Cache-Control: no-store` | Appends a visitor message (`201` on new thread, `200` on reply), stores `visitor_email`, `source_page`, `topic`, and `visited_pages`, reopens resolved threads, and emits `auto_reply` if owner presence is explicitly `Away`. |
| `GET /v1/cms/sites/:slug/chat/threads/:thread_id` | `x-visitor-token` / `?visitor_token=` or owning tenant Bearer | `Cache-Control: no-store` | Returns thread metadata and message history. Redacts all `is_internal == true` notes when caller is not the owning tenant. |
| `POST /v1/cms/sites/:slug/chat/typing` | Matching visitor token or owning tenant Bearer | — | Broadcasts bidirectional `CmsChatSignal::Typing` (`sender_role: "visitor"`). Returns `204 No Content`. |
| `POST /v1/cms/sites/:slug/chat/threads/:thread_id/seen` | Matching visitor token or owning tenant Bearer | — | Resets `unread_visitor_count = 0` and broadcasts `CmsChatSignal::Seen`. |
| `POST /v1/cms/sites/:slug/chat/threads/:thread_id/csat` | Matching visitor token | — | Records `csat_rating` (`1..=5`) + optional `csat_comment` (up to 240 chars) and broadcasts `CmsChatSignal::Csat`. |
| `GET /v1/cms/sites/:slug/chat/presence` | Public (published site) | `Cache-Control: no-store` | Returns `{ "online": bool }` (true when owner heartbeat is active and within the 60-second TTL). |
| `GET /v1/cms/sites/:slug/chat/events` | `thread_id` + matching `visitor_token` or owning tenant Bearer | `text/event-stream` | Streams `message`, `typing`, `seen`, `status`, and `presence` SSE events matching the visitor's thread/app. Strictly filters out `is_internal` owner notes. |
| `GET /v1/cms/apps/:app_id/chat/threads` | Tenant Bearer | `Cache-Control: no-store` | Lists all threads for the owned app sorted by `updated_at` descending. |
| `GET /v1/cms/apps/:app_id/chat/threads/:thread_id` | Tenant Bearer | `Cache-Control: no-store` | Returns full owner view including private `is_internal` whisper notes, visitor email, `topic`, `visited_pages`, `tags`, and CSAT feedback. |
| `POST /v1/cms/apps/:app_id/chat/threads/:thread_id/reply` | Tenant Bearer | `Cache-Control: no-store` | Posts a public owner reply or private whisper note (`"is_internal": true`) and broadcasts `CmsChatSignal::Message`. |
| `POST /v1/cms/apps/:app_id/chat/threads/:thread_id/suggest` | Tenant Bearer | `Cache-Control: no-store` | Calls `draft_owner_reply_from_site` (pure domain 0% I/O) to synthesize a grounded suggested reply (`suggested_reply` + `referenced_pages`) from published page overlays, recent visitor messages, and selected `topic`. |
| `POST /v1/cms/apps/:app_id/chat/threads/:thread_id/status` | Tenant Bearer | — | Transitions thread status (`open` or `resolved`) and broadcasts `CmsChatSignal::Status`. |
| `POST /v1/cms/apps/:app_id/chat/threads/:thread_id/tags` | Tenant Bearer | — | Updates sanitized lowercase kebab tags (up to 8 per thread). |
| `POST /v1/cms/apps/:app_id/chat/threads/:thread_id/typing` | Tenant Bearer | — | Broadcasts owner typing state (`204 No Content`). |
| `POST /v1/cms/apps/:app_id/chat/threads/:thread_id/seen` | Tenant Bearer | — | Resets `unread_owner_count = 0` and broadcasts `CmsChatSignal::Seen`. |
| `POST /v1/cms/apps/:app_id/chat/presence` | Tenant Bearer | `Cache-Control: no-store` | Sets `online` state (`60s` TTL) and broadcasts `CmsChatSignal::Presence`. |
| `GET /v1/cms/apps/:app_id/chat/events` | Tenant Bearer | `text/event-stream` | Multi-tenant owner stream filtering signals in O(1) memory via `sig.app_id() == app_id`. |

---

## 3. Security, Redaction & Resilience Guarantees

1. **Per-Thread Capability Isolation**: New threads mint an opaque `vis_<uuid>` secret returned once to the visitor browser (`localStorage`) and store only `sha256("{slug}:{secret}")` in `visitor_token_hash` (marked `#[serde(skip_serializing)]`). Requests without a matching token or owning tenant Bearer token fail with `401 Unauthorized`.
2. **Strict Internal Note Non-Leakage**: Owner private notes (`is_internal == true`) are rejected unless authenticated as the owning tenant, never update visitor-facing `last_message_preview` or `unread_visitor_count`, are removed from visitor `get_chat_thread` responses, and are skipped by `visitor_chat_sse_handler`.
3. **O(1) SSE Tenant Filtering**: `owner_chat_sse_handler` checks `sig.app_id() == app_id` directly on the broadcast enum without deserializing thread or message blobs from `R2ObjectStore` on every signal.
4. **Open-Thread Priority Eviction & Typing Hygiene**: When `threads.len() > 200` on a site, `CmsChatStore::evict_excess_threads` preserves `open` threads before trimming oldest `resolved` threads and evicts stale `messages_cache` keys. Client widgets pair throttled `typing: true` heartbeats with `2.5s` idle-clear timers so stale typing indicators cannot linger.
5. **Verification**: Exercised end-to-end by `test_cms_contact_messenger_live_chat_and_thread_isolation` in [`tests/cms_mods/cms_bridge.rs`](../../tests/cms_mods/cms_bridge.rs) and React Contact Messenger checks in [`frontend/tests/app-builder.test.ts`](../../frontend/tests/app-builder.test.ts).
