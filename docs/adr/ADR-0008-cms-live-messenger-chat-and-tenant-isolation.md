<!-- [LAYER: UI] -->
# ADR-0008: CMS Live Messenger Chat Isolation, O(1) SSE Routing & Grounded Draft Synthesis

- **Status**: Accepted
- **Date**: 2026-11-16
- **Deciders**: GALXAI Core & CMS Maintainers
- **Related work**: [KB-08](../knowledgebase/08-cms-live-messenger-chat-and-owner-inbox.md), [`src/domain/cms/chat.rs`](../../src/domain/cms/chat.rs), [`src/ui/cms_chat_api.rs`](../../src/ui/cms_chat_api.rs)

## Status

Accepted and implemented across `DOMAIN`, `CORE`, `INFRASTRUCTURE`, and `UI` zones in the local workspace.

## Context

Published CMS sites needed Facebook Messenger-style live visitor support on `/pages/contact` and across non-contact pages (`#msgr-float-drawer`) paired with a multi-tenant Owner Inbox (`/inbox/:appId`). Three architectural hazards emerged during design and testing:

1. Visitors need session continuity without forcing account registration, yet threads and private owner notes must remain strictly isolated per visitor and per tenant.
2. Broadcast SSE handlers initially looked up thread state from the store on every event across tenants, creating unnecessary deserialization work and cross-tenant amplification on typing bursts.
3. Owners benefit from instant draft replies grounded in published site copy, including when offline, running locally, or lacking external provider credentials.

## Decision

1. **Hashed Visitor Capability Tokens + Server-Enforced Internal Whisper Redaction**:
   - New visitor threads mint a client-retained token (`vis_*`) and persist only its salted digest (`sha256("{slug}:{token}")` in `visitor_token_hash`).
   - Owner team notes use `is_internal: true` on `CmsChatMessage`, never overwrite visitor-facing `last_message_preview` or `unread_visitor_count`, and are filtered out on non-owner `get_chat_thread` reads and `visitor_chat_sse_handler` streams.
2. **Tenant-Keyed `CmsChatSignal` (`app_id`) in `CORE`**:
   - Every `CmsChatSignal` variant (`Message`, `Typing`, `Seen`, `Status`, `Csat`, `Presence`) carries `app_id: String`. `owner_chat_sse_handler` checks tenant ownership once on connect (`get_app`) and filters events in O(1) memory by `sig.app_id() == app_id`.
3. **Pure-Domain Site-Grounded AI Draft Helper**:
   - `draft_owner_reply_from_site` resides in [`src/domain/cms/chat.rs`](../../src/domain/cms/chat.rs) with 0% I/O, scoring published `CmsPageOverlay` entries (excluding `contact*`) against the last 3 non-internal visitor messages plus `thread.topic` so quick acknowledgements (such as `👍`) do not erase prior question context.

### Options considered

- **Requiring visitor login accounts**: Rejected because anonymous Contact-page friction drastically reduces live support inquiries.
- **Polling-only inbox updates**: Rejected in favor of SSE (`CmsChatSignal`) so replies, typing signals, seen receipts, presence transitions, and CSAT feedback propagate interactively.
- **Mandatory external LLM calls for draft suggestions**: Deferred/rejected as a hard dependency because Owner Inbox assists must remain deterministic and functional without external API keys.

## Consequences

### Positive

- Strict capability-based thread isolation without visitor accounts.
- Private owner whisper notes cannot leak to visitor DOM or SSE streams.
- Zero per-signal `R2ObjectStore` deserialization in owner SSE fan-out.
- Deterministic, zero-dependency draft replies grounded in published site copy.

### Negative / trade-offs

- Visitor thread access depends on the browser preserving `localStorage` (`galxai_msgr_{slug}`); clearing storage starts a fresh thread.
- Broadcast signals live in process memory (`tokio::sync::broadcast`), matching the workspace's single-process runtime boundary in [KB-01](../knowledgebase/01-system-architecture.md).

## Verification

- Rust integration suite (`test_cms_contact_messenger_live_chat_and_thread_isolation` in [`tests/cms_mods/cms_bridge.rs`](../../tests/cms_mods/cms_bridge.rs)) covering hashed capability rejection (`401`), `is_internal` redaction, tags, grounded draft synthesis, Away auto-reply, CSAT comment persistence, and floating drawer markup.
- Frontend unit suite (`Contact page renders Facebook Messenger UI even when sections array is empty` in [`frontend/tests/app-builder.test.ts`](../../frontend/tests/app-builder.test.ts)).
- Gate verification via `npm run verify` and `npm run verify:frontend`.
