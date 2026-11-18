// [LAYER: INFRASTRUCTURE]
// Cloudflare Email Service (Beta): Outbound `[[send_email]]` dispatch, `/internal/email/send`
// bridge, and Inbound `email(message, env, ctx)` MIME routing + ticket/auto-reply handling.
import { constantTimeEqual, edgeSha256Hex, type Env } from "./worker_auth";
import { edgeErrorJson, tryParseJsonObject } from "./shared";

export interface WorkerEmailDispatchInput {
  siteSlug: string;
  orderId?: string | null;
  templateKind: string;
  to: string;
  from?: string;
  fromName?: string;
  subject: string;
  text: string;
  html: string;
  headers?: Record<string, string>;
  direction?: "outbound" | "inbound";
}

export function escapeHtmlEdge(raw: string): string {
  return raw
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

export function sanitizeEmailHeaderValue(raw: string): string {
  return raw.replace(/[\r\n\0]+/g, " ").trim();
}

export function normalizeSingleEmailEdge(raw: string): string | null {
  const trimmed = raw.trim().toLowerCase();
  if (!trimmed || trimmed.length > 254) return null;
  if (/[\r\n\0,;<>()[\]\\"'\s]/.test(trimmed)) return null;
  const parts = trimmed.split("@");
  if (parts.length !== 2) return null;
  const [local, domain] = parts;
  if (!local || !domain || !domain.includes(".") || domain.startsWith(".") || domain.endsWith(".") || domain.includes("..")) {
    return null;
  }
  return trimmed;
}

function isAutomatedOrSelfInboundEdge(
  fromEmail: string,
  toEmail: string,
  subject: string,
  headers: Headers,
  configuredFrom?: string
): boolean {
  const autoSubmitted = (headers.get("auto-submitted") || "").trim().toLowerCase();
  if (autoSubmitted && autoSubmitted !== "no") return true;
  const precedence = (headers.get("precedence") || "").trim().toLowerCase();
  if (precedence === "bulk" || precedence === "junk" || precedence === "list") return true;
  if (fromEmail === toEmail) return true;
  if (configuredFrom && fromEmail === configuredFrom.trim().toLowerCase()) return true;
  const local = fromEmail.split("@")[0] ?? "";
  if (["noreply", "no-reply", "mailer-daemon", "postmaster", "bounce", "bounces", "do-not-reply"].includes(local)) {
    return true;
  }
  const subj = subject.trim().toLowerCase();
  return (
    subj.startsWith("auto:") ||
    subj.startsWith("automatic reply") ||
    subj.startsWith("out of office") ||
    subj.startsWith("undelivered") ||
    subj.startsWith("delivery status notification")
  );
}

async function logEmailMessageD1(
  env: Env,
  params: {
    messageId: string;
    siteSlug: string;
    orderId: string | null;
    direction: "outbound" | "inbound";
    templateKind: string;
    senderEmail: string;
    recipientEmail: string;
    subject: string;
    status: string;
    cfMessageId: string | null;
  }
): Promise<void> {
  try {
    await env.DB.prepare(
      `INSERT INTO cms_email_messages
       (message_id, site_slug, order_id, direction, template_kind, sender_email, recipient_email, subject, status, cf_message_id)
       VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
       ON CONFLICT(message_id) DO UPDATE SET
         status = excluded.status,
         cf_message_id = COALESCE(excluded.cf_message_id, cms_email_messages.cf_message_id)`
    )
      .bind(
        params.messageId,
        params.siteSlug,
        params.orderId,
        params.direction,
        params.templateKind,
        params.senderEmail,
        params.recipientEmail,
        params.subject,
        params.status,
        params.cfMessageId
      )
      .run();
  } catch {
    // Best-effort D1 audit write; never break request or email processing if migration pending
  }
}

export async function sendWorkerTransactionalEmail(
  env: Env,
  input: WorkerEmailDispatchInput
): Promise<{ message_id: string; cf_message_id: string | null; status: string }> {
  const rawFrom = (input.from || env.GALXAI_EMAIL_FROM || "orders@galx.ai").trim();
  const fromEmail = normalizeSingleEmailEdge(rawFrom);
  if (!fromEmail) {
    throw new Error("invalid sender email address");
  }
  const toEmail = normalizeSingleEmailEdge(input.to);
  if (!toEmail) {
    throw new Error("invalid recipient email address");
  }
  const rawFromName = input.fromName || env.GALXAI_EMAIL_FROM_NAME || "GALXAI Storefront";
  if (/[\r\n\0<>]/.test(rawFromName) || /[\r\n\0]/.test(input.subject)) {
    throw new Error("invalid control characters in email header");
  }
  const fromName = sanitizeEmailHeaderValue(rawFromName);
  const subjectClean = sanitizeEmailHeaderValue(input.subject);
  const messageId = `eml_${crypto.randomUUID().replace(/-/g, "")}`;
  let cfMessageId: string | null = null;
  let status = "skipped_no_binding";

  if (env.EMAIL && typeof env.EMAIL.send === "function") {
    const res = await env.EMAIL.send({
      to: [{ email: toEmail }],
      from: { email: fromEmail, name: fromName },
      subject: subjectClean,
      text: input.text,
      html: input.html,
      ...(input.headers ? { headers: input.headers } : {}),
    });
    cfMessageId = res && typeof res === "object" && typeof res.messageId === "string"
      ? res.messageId
      : null;
    status = "sent_worker_binding";
  }

  await logEmailMessageD1(env, {
    messageId,
    siteSlug: input.siteSlug,
    orderId: input.orderId ?? null,
    direction: "outbound",
    templateKind: input.templateKind,
    senderEmail: fromEmail,
    recipientEmail: toEmail,
    subject: subjectClean,
    status,
    cfMessageId,
  });

  return { message_id: messageId, cf_message_id: cfMessageId, status };
}

export async function handleInternalEmailSendRoute(
  request: Request,
  env: Env
): Promise<Response> {
  if (!env.GALXAI_INTERNAL_SECRET) {
    return edgeErrorJson(503, "internal_secret_not_configured", "GALXAI_INTERNAL_SECRET unset");
  }
  const provided = request.headers.get("x-galxai-internal-secret") ?? "";
  if (!(await constantTimeEqual(provided, env.GALXAI_INTERNAL_SECRET))) {
    return edgeErrorJson(401, "unauthorized", "invalid internal secret");
  }

  const body = tryParseJsonObject(await request.text());
  if (!body) {
    return edgeErrorJson(400, "bad_request", "invalid JSON email payload");
  }
  const to = typeof body.to === "string" ? body.to.trim() : "";
  const subject = typeof body.subject === "string" ? body.subject.trim() : "";
  if (!to || !subject) {
    return edgeErrorJson(400, "bad_request", "email 'to' and 'subject' are required");
  }

  try {
    const sent = await sendWorkerTransactionalEmail(env, {
      siteSlug: typeof body.site_slug === "string" && body.site_slug.trim() ? body.site_slug.trim() : "default",
      orderId: typeof body.order_id === "string" && body.order_id.trim() ? body.order_id.trim() : null,
      templateKind: typeof body.template_kind === "string" && body.template_kind.trim()
        ? body.template_kind.trim()
        : "transactional",
      to,
      from: typeof body.from === "string" ? body.from : undefined,
      fromName: typeof body.from_name === "string" ? body.from_name : undefined,
      subject,
      text: typeof body.text === "string" ? body.text : subject,
      html: typeof body.html === "string" ? body.html : `<p>${escapeHtmlEdge(subject)}</p>`,
    });
    return Response.json(sent);
  } catch (err) {
    return edgeErrorJson(400, "bad_request", err instanceof Error ? err.message : "invalid email payload");
  }
}

async function readBoundedEmailBody(raw: ReadableStream<Uint8Array>, maxBytes = 65536): Promise<string> {
  const reader = raw.getReader();
  const chunks: Uint8Array[] = [];
  let total = 0;
  try {
    while (total < maxBytes) {
      const { value, done } = await reader.read();
      if (done || !value) break;
      const slice = total + value.byteLength > maxBytes ? value.subarray(0, maxBytes - total) : value;
      chunks.push(slice);
      total += slice.byteLength;
    }
  } finally {
    reader.releaseLock();
  }
  const merged = new Uint8Array(total);
  let offset = 0;
  for (const c of chunks) {
    merged.set(c, offset);
    offset += c.byteLength;
  }
  const fullText = new TextDecoder("utf-8", { fatal: false }).decode(merged);
  const splitIdx = fullText.indexOf("\r\n\r\n");
  if (splitIdx !== -1) return fullText.slice(splitIdx + 4).trim();
  const lfIdx = fullText.indexOf("\n\n");
  return lfIdx !== -1 ? fullText.slice(lfIdx + 2).trim() : fullText.trim();
}

export async function handleWorkerInboundEmail(
  message: ForwardableEmailMessage,
  env: Env,
  ctx: ExecutionContext
): Promise<void> {
  const fromEmail = normalizeSingleEmailEdge(message.from || "");
  const toEmail = normalizeSingleEmailEdge(message.to || "");
  if (!fromEmail || !toEmail) {
    return;
  }
  const subject = sanitizeEmailHeaderValue(
    message.headers.get("subject") || "Customer email inquiry"
  ) || "Customer email inquiry";
  const providerMsgId = message.headers.get("message-id")?.trim() || null;
  const textBody = await readBoundedEmailBody(message.raw);
  const orderMatch = `${subject}\n${textBody}`.match(/\b(ord_[a-zA-Z0-9]{6,64})\b/);
  const matchedOrderId = orderMatch ? orderMatch[1] : null;

  let siteSlug: string | null = null;
  const subAddrMatch = toEmail.match(/^[^+]+?\+([a-z0-9][a-z0-9-]{1,62})@/i);
  if (subAddrMatch) {
    siteSlug = subAddrMatch[1].toLowerCase();
  }

  let cachedOrder: {
    site_slug: string;
    customer_email_hash: string | null;
    owner_view_json: string;
  } | null = null;
  if (matchedOrderId) {
    try {
      cachedOrder = siteSlug
        ? await env.DB.prepare(
            `SELECT site_slug, customer_email_hash, owner_view_json
             FROM cms_order_tracking_cache WHERE order_id = ?1 AND (site_slug = ?2 OR app_id = ?2) LIMIT 1`
          )
            .bind(matchedOrderId, siteSlug)
            .first<{ site_slug: string; customer_email_hash: string | null; owner_view_json: string }>()
        : await env.DB.prepare(
            `SELECT site_slug, customer_email_hash, owner_view_json
             FROM cms_order_tracking_cache WHERE order_id = ?1 LIMIT 1`
          )
            .bind(matchedOrderId)
            .first<{ site_slug: string; customer_email_hash: string | null; owner_view_json: string }>();
      if (!siteSlug && cachedOrder?.site_slug) {
        siteSlug = cachedOrder.site_slug;
      }
    } catch {
      // Ignore if cache table unavailable
    }
  }

  if (!siteSlug) {
    if (providerMsgId) {
      try {
        const dup = await env.DB.prepare(
          `SELECT message_id FROM cms_email_messages
           WHERE site_slug = '__unrouted__' AND direction = 'inbound' AND cf_message_id = ?1 LIMIT 1`
        )
          .bind(providerMsgId)
          .first<{ message_id: string }>();
        if (dup) {
          return;
        }
      } catch {
        // Ignore if index/query unavailable
      }
    }
    await logEmailMessageD1(env, {
      messageId: `eml_${crypto.randomUUID().replace(/-/g, "")}`,
      siteSlug: "__unrouted__",
      orderId: matchedOrderId,
      direction: "inbound",
      templateKind: "inbound_support",
      senderEmail: fromEmail,
      recipientEmail: toEmail,
      subject,
      status: "quarantined_unrouted",
      cfMessageId: providerMsgId,
    });
    return;
  }

  const effectiveSlug = siteSlug;
  if (providerMsgId) {
    try {
      const dup = await env.DB.prepare(
        `SELECT message_id FROM cms_email_messages
         WHERE site_slug = ?1 AND direction = 'inbound' AND cf_message_id = ?2 LIMIT 1`
      )
        .bind(effectiveSlug, providerMsgId)
        .first<{ message_id: string }>();
      if (dup) {
        return;
      }
    } catch {
      // Ignore if index/query unavailable
    }
  }

  await logEmailMessageD1(env, {
    messageId: `eml_${crypto.randomUUID().replace(/-/g, "")}`,
    siteSlug: effectiveSlug,
    orderId: matchedOrderId,
    direction: "inbound",
    templateKind: "inbound_support",
    senderEmail: fromEmail,
    recipientEmail: toEmail,
    subject,
    status: "received",
    cfMessageId: providerMsgId,
  });

  const automatedInbound = isAutomatedOrSelfInboundEdge(
    fromEmail,
    toEmail,
    subject,
    message.headers,
    env.GALXAI_EMAIL_FROM
  );
  let autoRepliedAtEdge = false;
  if (!automatedInbound && matchedOrderId && cachedOrder?.customer_email_hash && fromEmail && env.EMAIL) {
    const senderHash = await edgeSha256Hex(fromEmail);
    if (await constantTimeEqual(senderHash, cachedOrder.customer_email_hash)) {
      const parsed = tryParseJsonObject(cachedOrder.owner_view_json);
      const status = typeof parsed?.status === "string" ? parsed.status : "confirmed";
      const fulfill = typeof parsed?.fulfillment_status === "string" ? parsed.fulfillment_status : "pending";
      const token = typeof parsed?.tracking_token === "string" ? parsed.tracking_token : "";
      const tokenQs = token ? `&order_token=${encodeURIComponent(token)}` : "";
      const configuredBase = (env.GALXAI_PUBLIC_BASE_URL || "").trim().replace(/\/+$/, "");
      const linkPrefix = /^https?:\/\//i.test(configuredBase)
        ? configuredBase
        : `https://${effectiveSlug}.galx.ai`;
      const portalLink = `${linkPrefix}/v1/cms/sites/${encodeURIComponent(effectiveSlug)}/portal?view=order&order_id=${encodeURIComponent(matchedOrderId)}${tokenQs}`;
      const dispatched = await sendWorkerTransactionalEmail(env, {
        siteSlug: effectiveSlug,
        orderId: matchedOrderId,
        templateKind: "auto_status_reply",
        to: fromEmail,
        subject: `Re: ${subject} (${matchedOrderId})`,
        text: `Your order ${matchedOrderId} is currently '${status}' (fulfillment: '${fulfill}'). Track live progress here: ${portalLink}`,
        html: `<p>Your order <code>${escapeHtmlEdge(matchedOrderId)}</code> is currently <strong>${escapeHtmlEdge(status)}</strong> (fulfillment: <strong>${escapeHtmlEdge(fulfill)}</strong>).</p><p><a href="${escapeHtmlEdge(portalLink)}">Open Live Order Status</a></p>`,
      });
      if (dispatched.status === "sent_worker_binding") {
        autoRepliedAtEdge = true;
      }
    }
  }

  if (siteSlug && env.GALXAI_INTERNAL_SECRET) {
    const containerId = env.GALXAI_CONTAINER.idFromName("galxai-primary");
    const containerStub = env.GALXAI_CONTAINER.get(containerId);
    const forwardPromise = containerStub.fetch(
      `http://container.internal/internal/cms/ops/inbound-email?slug=${encodeURIComponent(siteSlug)}`,
      {
        method: "POST",
        headers: {
          "content-type": "application/json",
          "x-galxai-internal-secret": env.GALXAI_INTERNAL_SECRET,
        },
        body: JSON.stringify({
          from_email: fromEmail,
          to_email: toEmail,
          subject,
          text_body: textBody.slice(0, 4000),
          order_id: matchedOrderId,
          provider_message_id: providerMsgId,
          auto_replied_at_edge: autoRepliedAtEdge,
        }),
      }
    );
    ctx.waitUntil(forwardPromise.catch(() => undefined));
  }
}
