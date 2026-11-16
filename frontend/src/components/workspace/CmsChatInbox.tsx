// [LAYER: UI]
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  ArrowLeft,
  Download,
  ExternalLink,
  Lock,
  MessageCircle,
  RefreshCw,
  Send,
  Sparkles,
  Tag,
  Volume2,
  VolumeX,
} from "lucide-react";
import { Link, useParams } from "react-router-dom";
import { Button } from "@/components/ui/Button";
import { CmsChatThreadList } from "@/components/workspace/CmsChatThreadList";
import { getCmsLocaleSpec } from "@/lib/cms-i18n";
import { GalxaiClient } from "@/lib/galxai-client";
import { sectionToPath } from "@/lib/routes";
import { cn } from "@/lib/utils";
import type {
  AppSettings,
  BuilderApp,
  CmsChatMessage,
  CmsChatThread,
} from "@/types/galxai";

interface CmsChatInboxProps {
  apps: BuilderApp[];
  settings: AppSettings;
}

function playInboxChime() {
  try {
    const AudioCtx =
      window.AudioContext ||
      (window as unknown as { webkitAudioContext?: typeof AudioContext })
        .webkitAudioContext;
    if (!AudioCtx) return;
    const ctx = new AudioCtx();
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    osc.type = "sine";
    osc.frequency.setValueAtTime(720, ctx.currentTime);
    osc.frequency.exponentialRampToValueAtTime(940, ctx.currentTime + 0.07);
    gain.gain.setValueAtTime(0.05, ctx.currentTime);
    gain.gain.exponentialRampToValueAtTime(0.001, ctx.currentTime + 0.14);
    osc.connect(gain);
    gain.connect(ctx.destination);
    osc.start();
    osc.stop(ctx.currentTime + 0.15);
  } catch {
    // Web Audio unavailable in headless or restricted contexts
  }
}

export function CmsChatInbox({ apps, settings }: CmsChatInboxProps) {
  const { appId = "" } = useParams<{ appId: string }>();
  const app = useMemo(() => apps.find((a) => a.id === appId) ?? null, [apps, appId]);
  const client = useMemo(() => new GalxaiClient(settings), [settings]);

  const [threads, setThreads] = useState<CmsChatThread[]>([]);
  const [activeThreadId, setActiveThreadId] = useState<string>("");
  const activeThreadIdRef = useRef<string>("");
  useEffect(() => {
    activeThreadIdRef.current = activeThreadId;
  }, [activeThreadId]);

  const [messages, setMessages] = useState<CmsChatMessage[]>([]);
  const [replyText, setReplyText] = useState("");
  const [isInternalNote, setIsInternalNote] = useState(false);
  const [tagDraft, setTagDraft] = useState("");
  const [statusFilter, setStatusFilter] = useState<"all" | "open" | "resolved">("all");
  const [searchQuery, setSearchQuery] = useState("");
  const [isOnline, setIsOnline] = useState(true);
  const [soundEnabled, setSoundEnabled] = useState(true);
  const soundEnabledRef = useRef(true);
  useEffect(() => {
    soundEnabledRef.current = soundEnabled;
  }, [soundEnabled]);

  const [visitorTypingThreadId, setVisitorTypingThreadId] = useState<string | null>(null);
  const typingExpireRef = useRef<number | null>(null);
  const ownerTypingLastAtRef = useRef(0);
  const ownerTypingClearRef = useRef<number | null>(null);

  const [loading, setLoading] = useState(true);
  const [sending, setSending] = useState(false);
  const [suggesting, setSuggesting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const endRef = useRef<HTMLDivElement>(null);

  const CANNED_MACROS = [
    { label: "Greeting", text: "Hi! Thanks for reaching out — how can I help today?" },
    { label: "Pricing", text: "Our Starter tier is free, and Pro Studio is $29/mo with custom domains." },
    { label: "Schedule Call", text: "Happy to walk through a live demo! What time works best this week?" },
    { label: "Resolved", text: "Glad we could help! Let me know anytime if anything else comes up." },
  ] as const;

  const inboxMetrics = useMemo(() => {
    const openCount = threads.filter((t) => (t.status ?? "open") !== "resolved").length;
    const unreadCount = threads.filter((t) => t.unread_owner_count > 0).length;
    const rated = threads.filter((t) => typeof t.csat_rating === "number");
    const avgCsat =
      rated.length > 0
        ? (
            rated.reduce((sum, t) => sum + (t.csat_rating ?? 0), 0) / rated.length
          ).toFixed(1)
        : null;
    return { openCount, unreadCount, avgCsat };
  }, [threads]);

  const filteredThreads = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return threads.filter((t) => {
      const st = t.status ?? "open";
      if (statusFilter !== "all" && st !== statusFilter) return false;
      if (!q) return true;
      return (
        t.visitor_name.toLowerCase().includes(q) ||
        t.last_message_preview.toLowerCase().includes(q) ||
        (t.visitor_email ?? "").toLowerCase().includes(q) ||
        (t.source_page ?? "").toLowerCase().includes(q) ||
        (t.topic ?? "").toLowerCase().includes(q) ||
        (t.tags ?? []).some((tag) => tag.toLowerCase().includes(q))
      );
    });
  }, [searchQuery, statusFilter, threads]);

  const loadThreads = useCallback(async () => {
    if (!appId) return;
    setLoading(true);
    setError(null);
    try {
      const list = await client.listOwnerChatThreads(appId);
      setThreads(list);
      if (list.length > 0 && !list.some((t) => t.thread_id === activeThreadIdRef.current)) {
        setActiveThreadId(list[0].thread_id);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to load inbox threads.");
    } finally {
      setLoading(false);
    }
  }, [appId, client]);

  const loadMessages = useCallback(
    async (tid: string) => {
      if (!appId || !tid) {
        setMessages([]);
        return;
      }
      try {
        const res = await client.getOwnerChatThread(appId, tid);
        setMessages(res.messages);
      } catch (err) {
        setError(err instanceof Error ? err.message : "Failed to load conversation.");
      }
    },
    [appId, client],
  );

  useEffect(() => {
    void loadThreads();
  }, [loadThreads]);

  useEffect(() => {
    if (activeThreadId) {
      void loadMessages(activeThreadId);
      void client.markOwnerChatThreadSeen(appId, activeThreadId);
    }
  }, [activeThreadId, appId, client, loadMessages]);

  // Separate presence heartbeat so switching activeThreadId never resets presence.
  useEffect(() => {
    if (!appId) return;
    void client.setOwnerChatPresence(appId, isOnline);
    const heartbeat = window.setInterval(() => {
      void client.setOwnerChatPresence(appId, isOnline);
    }, 30_000);
    return () => window.clearInterval(heartbeat);
  }, [appId, client, isOnline]);

  // Stable SSE stream keyed only to [appId, client] — zero reconnects when changing threads.
  useEffect(() => {
    if (!appId) return;
    const stopSse = client.subscribeOwnerChatEvents(appId, (evName, data) => {
      if (!data || typeof data !== "object") return;
      if (evName === "message") {
        const msg = data as CmsChatMessage;
        setVisitorTypingThreadId((cur) => (cur === msg.thread_id ? null : cur));
        if (msg.sender_role === "visitor" && soundEnabledRef.current) {
          playInboxChime();
        }
        void loadThreads();
        if (msg.thread_id === activeThreadIdRef.current) {
          setMessages((prev) =>
            prev.some((m) => m.id === msg.id) ? prev : [...prev, msg],
          );
          if (msg.sender_role === "visitor") {
            void client.markOwnerChatThreadSeen(appId, msg.thread_id);
          }
        }
      } else if (evName === "typing") {
        const sig = data as { thread_id?: string; sender_role?: string; is_typing?: boolean };
        if (sig.sender_role === "visitor" && sig.thread_id) {
          if (typingExpireRef.current) window.clearTimeout(typingExpireRef.current);
          if (sig.is_typing) {
            const tid = sig.thread_id;
            setVisitorTypingThreadId(tid);
            typingExpireRef.current = window.setTimeout(() => {
              setVisitorTypingThreadId((cur) => (cur === tid ? null : cur));
            }, 5000);
          } else {
            setVisitorTypingThreadId(null);
          }
        }
      } else if (evName === "status") {
        const sig = data as { thread_id?: string; status?: "open" | "resolved" };
        if (sig.thread_id && sig.status) {
          setThreads((prev) =>
            prev.map((t) =>
              t.thread_id === sig.thread_id ? { ...t, status: sig.status } : t,
            ),
          );
        }
      } else if (evName === "csat") {
        const sig = data as { thread_id?: string; rating?: number; comment?: string };
        if (sig.thread_id && typeof sig.rating === "number") {
          setThreads((prev) =>
            prev.map((t) =>
              t.thread_id === sig.thread_id
                ? { ...t, csat_rating: sig.rating, csat_comment: sig.comment }
                : t,
            ),
          );
        }
      }
    });
    return () => {
      if (typingExpireRef.current) window.clearTimeout(typingExpireRef.current);
      stopSse();
    };
  }, [appId, client, loadThreads]);

  useEffect(() => {
    endRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [messages.length]);

  const sendReplyPayload = async () => {
    const trimmed = replyText.trim();
    if (!trimmed || !activeThreadId || sending) return;
    if (ownerTypingClearRef.current) window.clearTimeout(ownerTypingClearRef.current);
    void client.sendOwnerTyping(appId, activeThreadId, false);
    setSending(true);
    setError(null);
    try {
      const res = await client.replyToOwnerChatThread(
        appId,
        activeThreadId,
        trimmed,
        app?.name ?? "Site Owner",
        isInternalNote,
      );
      setMessages((prev) =>
        prev.some((m) => m.id === res.message.id) ? prev : [...prev, res.message],
      );
      setThreads((prev) =>
        prev.map((t) => (t.thread_id === res.thread.thread_id ? res.thread : t)),
      );
      setReplyText("");
      setIsInternalNote(false);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to send reply.");
    } finally {
      setSending(false);
    }
  };

  const handleSendReply = async (e: React.FormEvent) => {
    e.preventDefault();
    await sendReplyPayload();
  };

  const activeThread = threads.find((t) => t.thread_id === activeThreadId) ?? null;
  const publishedSlug = app?.published?.slug;

  const handleAddTag = async (rawTag: string) => {
    if (!activeThread) return;
    const clean = rawTag.trim().toLowerCase().replace(/\s+/g, "-");
    if (!clean) return;
    const existing = activeThread.tags ?? [];
    if (existing.includes(clean)) {
      setTagDraft("");
      return;
    }
    try {
      const updated = await client.setOwnerChatThreadTags(appId, activeThread.thread_id, [
        ...existing,
        clean,
      ]);
      setThreads((prev) =>
        prev.map((t) => (t.thread_id === updated.thread_id ? updated : t)),
      );
      setTagDraft("");
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to add tag.");
    }
  };

  const handleRemoveTag = async (tagToRemove: string) => {
    if (!activeThread) return;
    const next = (activeThread.tags ?? []).filter((t) => t !== tagToRemove);
    try {
      const updated = await client.setOwnerChatThreadTags(
        appId,
        activeThread.thread_id,
        next,
      );
      setThreads((prev) =>
        prev.map((t) => (t.thread_id === updated.thread_id ? updated : t)),
      );
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to remove tag.");
    }
  };

  const handleAiSuggest = async () => {
    if (!activeThread || suggesting) return;
    setSuggesting(true);
    setError(null);
    try {
      const res = await client.suggestOwnerChatReply(appId, activeThread.thread_id);
      if (res.suggested_reply) {
        setIsInternalNote(false);
        setReplyText(res.suggested_reply);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to generate suggested reply.");
    } finally {
      setSuggesting(false);
    }
  };

  const handleExportTranscript = () => {
    if (!activeThread) return;
    const lines = messages.map(
      (m) =>
        `[${m.created_at}] ${m.sender_name} (${m.sender_role}${m.is_internal ? " · internal" : ""}): ${m.body}`,
    );
    const blob = new Blob([lines.join("\n") || "No messages yet."], {
      type: "text/plain;charset=utf-8",
    });
    const a = document.createElement("a");
    a.href = URL.createObjectURL(blob);
    a.download = `${activeThread.slug}-${activeThread.thread_id.slice(0, 12)}.txt`;
    a.click();
  };

  return (
    <div className="mx-auto flex h-[calc(100vh-3.5rem)] max-w-6xl flex-col px-6 py-5 gap-3.5">
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-border pb-3">
        <div className="space-y-1">
          <Link
            to={sectionToPath("workspace", appId)}
            className="inline-flex items-center gap-1.5 text-xs font-medium text-muted-foreground hover:text-foreground"
          >
            <ArrowLeft className="h-3.5 w-3.5" />
            <span>Back to Workspace</span>
          </Link>
          <div className="flex flex-wrap items-center gap-2.5">
            <h1 className="text-lg font-semibold tracking-tight flex items-center gap-2">
              <MessageCircle className="h-4 w-4 text-[#0084ff]" />
              <span>{app?.name ?? appId} · Messenger Inbox</span>
            </h1>
            <div className="flex items-center gap-1.5 text-[11px]">
              <span className="rounded-full bg-muted px-2 py-0.5 text-muted-foreground">
                Open: <strong className="text-foreground">{inboxMetrics.openCount}</strong>
              </span>
              {inboxMetrics.unreadCount > 0 && (
                <span className="rounded-full bg-[#0084ff]/15 px-2 py-0.5 font-medium text-[#0084ff]">
                  Needs reply: {inboxMetrics.unreadCount}
                </span>
              )}
              {inboxMetrics.avgCsat && (
                <span className="rounded-full bg-emerald-500/10 px-2 py-0.5 text-emerald-600 dark:text-emerald-400">
                  CSAT: ★ {inboxMetrics.avgCsat}/5
                </span>
              )}
            </div>
          </div>
        </div>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => setSoundEnabled((v) => !v)}
            title={soundEnabled ? "Mute new message sound" : "Enable new message sound"}
            aria-label="Toggle inbox notification sound"
            className="inline-flex items-center justify-center rounded-full border border-border bg-card p-1.5 text-muted-foreground hover:text-foreground cursor-pointer"
          >
            {soundEnabled ? <Volume2 className="h-3.5 w-3.5" /> : <VolumeX className="h-3.5 w-3.5" />}
          </button>
          <button
            type="button"
            onClick={() => setIsOnline((v) => !v)}
            className={cn(
              "inline-flex items-center gap-1.5 rounded-full border px-3 py-1 text-xs font-medium cursor-pointer transition-colors",
              isOnline
                ? "border-emerald-500/40 bg-emerald-500/10 text-emerald-600 dark:text-emerald-400"
                : "border-amber-500/40 bg-amber-500/10 text-amber-600 dark:text-amber-400",
            )}
          >
            <span
              className={cn(
                "h-2 w-2 rounded-full",
                isOnline ? "bg-emerald-500" : "bg-amber-500",
              )}
            />
            <span>{isOnline ? "Online (Live)" : "Away"}</span>
          </button>
          {publishedSlug && (
            <a
              href={`/v1/cms/sites/${encodeURIComponent(publishedSlug)}/pages/contact`}
              target="_blank"
              rel="noopener noreferrer"
              className="inline-flex items-center gap-1.5 rounded-lg border border-border bg-card px-3 py-1.5 text-xs font-medium text-foreground hover:border-primary/40"
            >
              <span>Open Contact Page</span>
              <ExternalLink className="h-3 w-3" />
            </a>
          )}
          <Button
            variant="outline"
            size="sm"
            onClick={() => {
              void loadThreads();
              if (activeThreadId) void loadMessages(activeThreadId);
            }}
            disabled={loading}
            className="gap-1.5"
          >
            <RefreshCw className={cn("h-3.5 w-3.5", loading && "animate-spin")} />
            <span>Refresh</span>
          </Button>
        </div>
      </div>

      {error && (
        <div className="rounded-xl border border-red-500/30 bg-red-500/10 px-4 py-2 text-xs text-red-500">
          {error}
        </div>
      )}

      <div className="grid min-h-0 flex-1 grid-cols-1 overflow-hidden rounded-2xl border border-border bg-card md:grid-cols-[300px_minmax(0,1fr)]">
        <CmsChatThreadList
          threads={filteredThreads}
          activeThreadId={activeThreadId}
          statusFilter={statusFilter}
          searchQuery={searchQuery}
          onSelectThread={setActiveThreadId}
          onStatusFilterChange={setStatusFilter}
          onSearchQueryChange={setSearchQuery}
        />

        <section className="flex min-h-0 flex-col">
          {activeThread ? (
            <>
              <header className="flex flex-wrap items-center justify-between gap-2 border-b border-border px-4 py-3">
                <div className="flex items-center gap-2.5">
                  <div className="relative flex h-8 w-8 items-center justify-center rounded-full bg-[#0084ff] text-xs font-bold text-white">
                    {activeThread.visitor_name.slice(0, 2).toUpperCase()}
                    <span className="absolute right-0 bottom-0 h-2.5 w-2.5 rounded-full border-2 border-card bg-emerald-500" />
                  </div>
                  <div>
                    <div className="text-xs font-semibold flex flex-wrap items-center gap-1.5">
                      <span>{activeThread.visitor_name}</span>
                      {activeThread.visitor_email && (
                        <span className="rounded-full bg-muted px-2 py-0.5 text-[10px] font-normal text-muted-foreground">
                          {activeThread.visitor_email}
                        </span>
                      )}
                      {activeThread.topic && (
                        <span className="rounded-full bg-[#0084ff]/10 px-2 py-0.5 text-[10px] font-medium text-[#0084ff]">
                          {activeThread.topic}
                        </span>
                      )}
                    </div>
                    <div className="text-[11px] text-muted-foreground flex flex-wrap items-center gap-2 mt-0.5">
                      <span>
                        Messenger thread · /{activeThread.slug} · {activeThread.status ?? "open"}
                      </span>
                      {activeThread.visitor_locale && (
                        <span className="rounded-full bg-muted px-2 py-0.5 text-[10px] font-medium text-foreground">
                          🌐 {getCmsLocaleSpec(activeThread.visitor_locale).nativeName} ({activeThread.visitor_locale})
                        </span>
                      )}
                      {activeThread.source_page && (
                        <span className="rounded-full bg-muted px-2 py-0.5 text-[10px] font-mono">
                          from {activeThread.source_page}
                        </span>
                      )}
                      {typeof activeThread.csat_rating === "number" && (
                        <span className="rounded-full bg-emerald-500/10 px-2 py-0.5 text-[10px] font-medium text-emerald-600 dark:text-emerald-400">
                          {activeThread.csat_rating >= 4 ? "👍 Helpful" : "👎 Feedback"} (
                          {activeThread.csat_rating}/5
                          {activeThread.csat_comment ? ` · “${activeThread.csat_comment}”` : ""})
                        </span>
                      )}
                    </div>
                  </div>
                </div>
                <div className="flex items-center gap-1.5">
                  <Button
                    variant="outline"
                    size="sm"
                    onClick={handleExportTranscript}
                    title="Export conversation transcript"
                    className="gap-1"
                  >
                    <Download className="h-3 w-3" />
                    <span>Export</span>
                  </Button>
                  <Button
                    variant="outline"
                    size="sm"
                    onClick={() => {
                      const nextStatus =
                        (activeThread.status ?? "open") === "resolved" ? "open" : "resolved";
                      void client
                        .setOwnerChatThreadStatus(appId, activeThread.thread_id, nextStatus)
                        .then((updated) => {
                          setThreads((prev) =>
                            prev.map((t) =>
                              t.thread_id === updated.thread_id ? updated : t,
                            ),
                          );
                        });
                    }}
                  >
                    {(activeThread.status ?? "open") === "resolved"
                      ? "Reopen Thread"
                      : "Mark Resolved"}
                  </Button>
                </div>
              </header>

              {/* Visitor Journey Trail & Owner Tags Bar (tawk.to / Zendesk / Zoho pattern) */}
              <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border/60 bg-muted/15 px-4 py-1.5 text-[10px]">
                <div className="flex flex-wrap items-center gap-1.5">
                  <Tag className="h-3 w-3 text-muted-foreground" />
                  {(activeThread.tags ?? []).map((tag) => (
                    <button
                      key={tag}
                      type="button"
                      onClick={() => void handleRemoveTag(tag)}
                      title="Click to remove tag"
                      className="rounded-full border border-[#0084ff]/30 bg-[#0084ff]/10 px-2 py-0.5 font-medium text-[#0084ff] hover:bg-red-500/15 hover:text-red-500 hover:border-red-500/30 cursor-pointer"
                    >
                      #{tag} ×
                    </button>
                  ))}
                  <form
                    onSubmit={(e) => {
                      e.preventDefault();
                      void handleAddTag(tagDraft);
                    }}
                    className="inline-flex items-center"
                  >
                    <input
                      type="text"
                      value={tagDraft}
                      onChange={(e) => setTagDraft(e.target.value)}
                      placeholder="+ add tag"
                      aria-label="Add thread tag"
                      maxLength={24}
                      className="w-20 rounded-full border border-border bg-background px-2 py-0.5 text-[10px] text-foreground focus:w-28 focus:border-[#0084ff] focus:outline-none transition-all"
                    />
                  </form>
                </div>
                {activeThread.visited_pages && activeThread.visited_pages.length > 0 && (
                  <div className="text-muted-foreground font-mono truncate max-w-md">
                    Journey: {activeThread.visited_pages.join(" → ")}
                  </div>
                )}
              </div>

              <div className="flex-1 space-y-3 overflow-y-auto bg-muted/20 p-4">
                {messages.map((m) => {
                  const isOwner = m.sender_role === "owner";
                  const isNote = !!m.is_internal;
                  return (
                    <div
                      key={m.id}
                      className={cn(
                        "flex flex-col max-w-[78%]",
                        isOwner ? "ml-auto items-end" : "mr-auto items-start",
                      )}
                    >
                      <div
                        className={cn(
                          "rounded-2xl px-3.5 py-2 text-xs leading-relaxed whitespace-pre-wrap",
                          isNote
                            ? "border border-amber-500/40 bg-amber-500/15 text-foreground rounded-br-sm"
                            : isOwner
                              ? "bg-[#0084ff] text-white rounded-br-sm"
                              : "bg-card border border-border text-foreground rounded-bl-sm",
                        )}
                      >
                        {isNote && (
                          <div className="mb-1 flex items-center gap-1 text-[10px] font-semibold text-amber-600 dark:text-amber-400">
                            <Lock className="h-2.5 w-2.5" />
                            <span>Private Note · Hidden from visitor</span>
                          </div>
                        )}
                        {m.body}
                      </div>
                      <span className="mt-1 px-1 text-[10px] text-muted-foreground">
                        {m.sender_name} ·{" "}
                        {new Date(m.created_at).toLocaleTimeString([], {
                          hour: "2-digit",
                          minute: "2-digit",
                        })}
                      </span>
                    </div>
                  );
                })}
                {visitorTypingThreadId === activeThread.thread_id && (
                  <div className="text-[11px] italic text-muted-foreground px-1">
                    {activeThread.visitor_name} is typing…
                  </div>
                )}
                <div ref={endRef} />
              </div>

              <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border/60 px-3 pt-2">
                <div className="flex flex-wrap items-center gap-1.5">
                  <button
                    type="button"
                    onClick={() => void handleAiSuggest()}
                    disabled={suggesting}
                    className="inline-flex items-center gap-1 rounded-full border border-[#0084ff]/40 bg-[#0084ff]/10 px-2.5 py-0.5 text-[10px] font-semibold text-[#0084ff] hover:bg-[#0084ff]/20 cursor-pointer disabled:opacity-50"
                  >
                    <Sparkles className="h-2.5 w-2.5" />
                    <span>{suggesting ? "Drafting..." : "AI Draft"}</span>
                  </button>
                  {CANNED_MACROS.map((macro) => (
                    <button
                      key={macro.label}
                      type="button"
                      onClick={() => {
                        setIsInternalNote(false);
                        setReplyText(macro.text);
                      }}
                      className="rounded-full border border-border bg-muted/40 px-2.5 py-0.5 text-[10px] font-medium text-muted-foreground hover:text-foreground hover:border-[#0084ff]/40 cursor-pointer"
                    >
                      / {macro.label}
                    </button>
                  ))}
                </div>
                <div className="flex items-center rounded-full border border-border bg-muted/40 p-0.5 text-[10px]">
                  <button
                    type="button"
                    onClick={() => setIsInternalNote(false)}
                    className={cn(
                      "rounded-full px-2.5 py-0.5 font-medium cursor-pointer",
                      !isInternalNote ? "bg-[#0084ff] text-white" : "text-muted-foreground",
                    )}
                  >
                    Reply
                  </button>
                  <button
                    type="button"
                    onClick={() => setIsInternalNote(true)}
                    className={cn(
                      "inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 font-medium cursor-pointer",
                      isInternalNote
                        ? "bg-amber-500 text-white"
                        : "text-muted-foreground",
                    )}
                  >
                    <Lock className="h-2.5 w-2.5" />
                    <span>Internal Note</span>
                  </button>
                </div>
              </div>
              <form
                onSubmit={(e) => void handleSendReply(e)}
                className="flex items-end gap-2 p-3 pt-2"
              >
                <textarea
                  rows={1}
                  value={replyText}
                  onChange={(e) => {
                    const val = e.target.value;
                    setReplyText(val);
                    if (isInternalNote) return;
                    const now = Date.now();
                    if (val.trim().length > 0 && now - ownerTypingLastAtRef.current >= 1200) {
                      ownerTypingLastAtRef.current = now;
                      void client.sendOwnerTyping(appId, activeThread.thread_id, true);
                    }
                    if (ownerTypingClearRef.current) {
                      window.clearTimeout(ownerTypingClearRef.current);
                    }
                    ownerTypingClearRef.current = window.setTimeout(() => {
                      void client.sendOwnerTyping(appId, activeThread.thread_id, false);
                    }, 2500);
                  }}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" && !e.shiftKey) {
                      e.preventDefault();
                      void sendReplyPayload();
                    }
                  }}
                  placeholder={
                    isInternalNote
                      ? `Add a private internal note about ${activeThread.visitor_name}...`
                      : `Reply to ${activeThread.visitor_name}...`
                  }
                  aria-label="Owner reply message"
                  className={cn(
                    "flex-1 resize-none rounded-2xl border bg-background px-4 py-2 text-xs text-foreground focus:outline-none max-h-24",
                    isInternalNote
                      ? "border-amber-500/50 focus:border-amber-500"
                      : "border-border focus:border-[#0084ff]",
                  )}
                />
                <Button
                  type="submit"
                  variant="primary"
                  size="sm"
                  disabled={!replyText.trim() || sending}
                  className={cn(
                    "rounded-full px-4 gap-1.5",
                    isInternalNote
                      ? "bg-amber-500 hover:bg-amber-600"
                      : "bg-[#0084ff] hover:bg-[#0073e6]",
                  )}
                >
                  {isInternalNote ? <Lock className="h-3.5 w-3.5" /> : <Send className="h-3.5 w-3.5" />}
                  <span>{isInternalNote ? "Save Note" : "Send"}</span>
                </Button>
              </form>
            </>
          ) : (
            <div className="flex flex-1 items-center justify-center p-6 text-xs text-muted-foreground">
              Select a conversation on the left to reply as the site owner.
            </div>
          )}
        </section>
      </div>
    </div>
  );
}
