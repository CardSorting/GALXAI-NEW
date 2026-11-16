// [LAYER: UI]
import { cn } from "@/lib/utils";
import type { CmsChatThread } from "@/types/galxai";

interface CmsChatThreadListProps {
  threads: CmsChatThread[];
  activeThreadId: string;
  statusFilter: "all" | "open" | "resolved";
  searchQuery: string;
  onSelectThread: (threadId: string) => void;
  onStatusFilterChange: (filter: "all" | "open" | "resolved") => void;
  onSearchQueryChange: (query: string) => void;
}

export function CmsChatThreadList({
  threads,
  activeThreadId,
  statusFilter,
  searchQuery,
  onSelectThread,
  onStatusFilterChange,
  onSearchQueryChange,
}: CmsChatThreadListProps) {
  return (
    <aside className="flex flex-col border-b border-border md:border-b-0 md:border-r">
      <div className="border-b border-border px-3 py-2.5 space-y-2">
        <div className="flex items-center justify-between text-xs font-semibold text-muted-foreground uppercase tracking-wider">
          <span>Chats ({threads.length})</span>
          <div className="flex gap-1">
            {(["all", "open", "resolved"] as const).map((tab) => (
              <button
                key={tab}
                type="button"
                onClick={() => onStatusFilterChange(tab)}
                className={cn(
                  "rounded-full px-2 py-0.5 text-[10px] font-semibold capitalize cursor-pointer",
                  statusFilter === tab
                    ? "bg-[#0084ff] text-white"
                    : "bg-muted text-muted-foreground hover:text-foreground",
                )}
              >
                {tab}
              </button>
            ))}
          </div>
        </div>
        <input
          type="search"
          value={searchQuery}
          onChange={(e) => onSearchQueryChange(e.target.value)}
          placeholder="Search name, email, tag, topic..."
          aria-label="Search chat threads"
          className="w-full rounded-lg border border-border bg-background px-2.5 py-1 text-[11px] text-foreground focus:border-[#0084ff] focus:outline-none"
        />
      </div>
      <div className="flex-1 overflow-y-auto divide-y divide-border/60">
        {threads.length === 0 ? (
          <div className="p-5 text-center text-xs text-muted-foreground">
            No conversations match this filter yet.
          </div>
        ) : (
          threads.map((t) => {
            const selected = t.thread_id === activeThreadId;
            return (
              <button
                key={t.thread_id}
                type="button"
                onClick={() => onSelectThread(t.thread_id)}
                className={cn(
                  "flex w-full items-start gap-3 px-4 py-3 text-left transition-colors cursor-pointer",
                  selected ? "bg-[#0084ff]/10" : "hover:bg-muted/50",
                )}
              >
                <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-full bg-[#0084ff] text-xs font-bold text-white">
                  {t.visitor_name.slice(0, 2).toUpperCase()}
                </div>
                <div className="min-w-0 flex-1">
                  <div className="flex items-center justify-between gap-2">
                    <span className="truncate text-xs font-semibold text-foreground">
                      {t.visitor_name}
                    </span>
                    <div className="flex items-center gap-1 shrink-0">
                      {t.topic && (
                        <span className="rounded bg-muted px-1.5 py-0.5 text-[9px] font-medium text-muted-foreground">
                          {t.topic}
                        </span>
                      )}
                      {t.unread_owner_count > 0 && (
                        <span className="rounded-full bg-[#0084ff] px-1.5 py-0.5 text-[10px] font-bold text-white">
                          {t.unread_owner_count}
                        </span>
                      )}
                    </div>
                  </div>
                  <p className="truncate text-[11px] text-muted-foreground mt-0.5">
                    {t.last_message_preview}
                  </p>
                </div>
              </button>
            );
          })
        )}
      </div>
    </aside>
  );
}
