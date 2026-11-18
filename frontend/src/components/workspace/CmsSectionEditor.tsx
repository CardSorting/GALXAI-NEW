// [LAYER: UI]
import { useState, type DragEvent } from "react";
import { ArrowDown, ArrowUp, ChevronDown, ChevronRight, Copy, GripVertical, Plus, QrCode, Trash2 } from "lucide-react";
import { SUPPORTED_BIO_PLATFORMS, normalizeSocialAccount } from "@/lib/cms-bio";
import type { BioQrTarget } from "@/components/workspace/BioQrModal";
import { cn } from "@/lib/utils";
import type { CmsSectionBlock } from "@/types/galxai";

interface CmsSectionEditorProps {
  section: CmsSectionBlock;
  canMoveUp?: boolean;
  canMoveDown?: boolean;
  draggable?: boolean;
  isDragOver?: boolean;
  onDragStart?: (e: DragEvent<HTMLDivElement>) => void;
  onDragOver?: (e: DragEvent<HTMLDivElement>) => void;
  onDrop?: (e: DragEvent<HTMLDivElement>) => void;
  onDragEnd?: () => void;
  onMove?: (delta: -1 | 1) => void;
  onDuplicate?: () => void;
  onOpenQr?: (target: BioQrTarget) => void;
  onChange: (updated: CmsSectionBlock) => void;
  onRemove: () => void;
}

export function CmsSectionEditor({
  section,
  canMoveUp = false,
  canMoveDown = false,
  draggable = false,
  isDragOver = false,
  onDragStart,
  onDragOver,
  onDrop,
  onDragEnd,
  onMove,
  onDuplicate,
  onOpenQr,
  onChange,
  onRemove,
}: CmsSectionEditorProps) {
  const [expanded, setExpanded] = useState(false);

  const handleAddItem = () => {
    if (section.type === "stats") {
      onChange({
        ...section,
        items: [...section.items, { label: "New Metric", value: "100%" }],
      });
    } else if (section.type === "cards") {
      onChange({
        ...section,
        items: [
          ...section.items,
          { title: "New Card", tag: "Tag", description: "Describe this item." },
        ],
      });
    } else if (section.type === "faq") {
      onChange({
        ...section,
        items: [
          ...section.items,
          { question: "New Question?", answer: "Provide a clear answer." },
        ],
      });
    } else if (section.type === "links") {
      const next = normalizeSocialAccount("website", "https://heav3ns.dev", `Link ${section.items.length + 1}`);
      onChange({
        ...section,
        items: [...section.items, { ...next, id: `${next.id}-${Date.now().toString(36)}` }],
      });
    } else if (section.type === "testimonials") {
      onChange({
        ...section,
        items: [...section.items, { quote: "Great experience.", author: "Alex K.", role: "Customer" }],
      });
    } else if (section.type === "timeline") {
      onChange({
        ...section,
        items: [...section.items, { phase: "Step", title: "Milestone", description: "Details" }],
      });
    } else if (section.type === "gallery") {
      onChange({
        ...section,
        items: [...section.items, { title: "New Plate", caption: "2026", aspect: "16:9" }],
      });
    } else if (section.type === "pricing_tiers") {
      onChange({
        ...section,
        items: [...section.items, { name: "Tier", price: "$19", period: "/ mo", badge: "Plan", features: ["Core access"], ctaLabel: "Choose" }],
      });
    } else if (section.type === "feature_split") {
      onChange({
        ...section,
        bullets: [...section.bullets, "New highlight"],
      });
    }
    setExpanded(true);
  };

  return (
    <div
      draggable={draggable}
      onDragStart={onDragStart}
      onDragOver={onDragOver}
      onDrop={onDrop}
      onDragEnd={onDragEnd}
      className={cn(
        "rounded-lg border border-border bg-background-lighter/40 overflow-hidden transition-shadow",
        isDragOver && "ring-2 ring-primary/50 border-primary/60",
      )}
    >
      <div className="flex items-center gap-2 px-2.5 py-2">
        {draggable && (
          <GripVertical
            aria-hidden="true"
            className="h-3.5 w-3.5 shrink-0 cursor-grab text-muted-foreground/60"
          />
        )}
        <button
          type="button"
          onClick={() => setExpanded((v) => !v)}
          aria-label={`Toggle ${section.type} items`}
          className="p-0.5 text-muted-foreground hover:text-foreground cursor-pointer"
        >
          {expanded ? (
            <ChevronDown className="h-3.5 w-3.5" />
          ) : (
            <ChevronRight className="h-3.5 w-3.5" />
          )}
        </button>
        <span className="rounded bg-primary/10 px-1.5 py-0.5 font-mono text-[10px] font-semibold uppercase text-primary">
          {section.type}
        </span>
        <input
          type="text"
          value={section.heading}
          aria-label={`${section.type} section heading`}
          onChange={(e) => onChange({ ...section, heading: e.target.value })}
          className="min-w-0 flex-1 rounded border border-transparent bg-transparent px-1.5 py-0.5 text-xs text-foreground focus:border-border focus:bg-card focus:outline-none"
        />
        {onMove && (
          <div className="flex items-center gap-0.5">
            <button
              type="button"
              disabled={!canMoveUp}
              onClick={() => onMove(-1)}
              aria-label={`Move ${section.type} section up`}
              className="p-1 text-muted-foreground hover:text-foreground disabled:opacity-25 cursor-pointer"
            >
              <ArrowUp className="h-3 w-3" />
            </button>
            <button
              type="button"
              disabled={!canMoveDown}
              onClick={() => onMove(1)}
              aria-label={`Move ${section.type} section down`}
              className="p-1 text-muted-foreground hover:text-foreground disabled:opacity-25 cursor-pointer"
            >
              <ArrowDown className="h-3 w-3" />
            </button>
          </div>
        )}
        {onDuplicate && (
          <button
            type="button"
            onClick={onDuplicate}
            title={`Duplicate ${section.type} section`}
            aria-label={`Duplicate ${section.type} section`}
            className="p-1 text-muted-foreground hover:text-foreground cursor-pointer"
          >
            <Copy className="h-3 w-3" />
          </button>
        )}
        <button
          type="button"
          onClick={onRemove}
          aria-label={`Remove ${section.type} section`}
          className="p-1 text-muted-foreground hover:text-destructive cursor-pointer"
        >
          <Trash2 className="h-3.5 w-3.5" />
        </button>
      </div>

      {expanded && (
        <div className="border-t border-border/60 bg-background/60 p-2.5 space-y-2">
          {section.type === "stats" &&
            section.items.map((item, idx) => (
              <div key={idx} className="flex items-center gap-1.5">
                <input
                  type="text"
                  value={item.label}
                  aria-label={`Stat ${idx + 1} label`}
                  onChange={(e) => {
                    const items = section.items.map((it, i) =>
                      i === idx ? { ...it, label: e.target.value } : it,
                    );
                    onChange({ ...section, items });
                  }}
                  placeholder="Label"
                  className="min-w-0 flex-1 rounded border border-border bg-card px-2 py-1 text-[11px] text-foreground focus:border-primary focus:outline-none"
                />
                <input
                  type="text"
                  value={item.value}
                  aria-label={`Stat ${idx + 1} value`}
                  onChange={(e) => {
                    const items = section.items.map((it, i) =>
                      i === idx ? { ...it, value: e.target.value } : it,
                    );
                    onChange({ ...section, items });
                  }}
                  placeholder="Value"
                  className="w-28 rounded border border-border bg-card px-2 py-1 font-mono text-[11px] text-foreground focus:border-primary focus:outline-none"
                />
                <button
                  type="button"
                  onClick={() =>
                    onChange({
                      ...section,
                      items: section.items.filter((_, i) => i !== idx),
                    })
                  }
                  aria-label={`Delete stat ${idx + 1}`}
                  className="p-1 text-muted-foreground hover:text-destructive cursor-pointer"
                >
                  <Trash2 className="h-3 w-3" />
                </button>
              </div>
            ))}

          {section.type === "cards" &&
            section.items.map((item, idx) => (
              <div
                key={idx}
                className="rounded border border-border/70 bg-card/70 p-2 space-y-1.5"
              >
                <div className="flex items-center gap-1.5">
                  <input
                    type="text"
                    value={item.title}
                    aria-label={`Card ${idx + 1} title`}
                    onChange={(e) => {
                      const items = section.items.map((it, i) =>
                        i === idx ? { ...it, title: e.target.value } : it,
                      );
                      onChange({ ...section, items });
                    }}
                    placeholder="Title"
                    className="min-w-0 flex-1 rounded border border-border bg-background px-2 py-1 text-[11px] font-medium text-foreground focus:border-primary focus:outline-none"
                  />
                  <input
                    type="text"
                    value={item.tag}
                    aria-label={`Card ${idx + 1} tag`}
                    onChange={(e) => {
                      const items = section.items.map((it, i) =>
                        i === idx ? { ...it, tag: e.target.value } : it,
                      );
                      onChange({ ...section, items });
                    }}
                    placeholder="Tag"
                    className="w-24 rounded border border-border bg-background px-2 py-1 text-[11px] text-foreground focus:border-primary focus:outline-none"
                  />
                  <button
                    type="button"
                    onClick={() =>
                      onChange({
                        ...section,
                        items: section.items.filter((_, i) => i !== idx),
                      })
                    }
                    aria-label={`Delete card ${idx + 1}`}
                    className="p-1 text-muted-foreground hover:text-destructive cursor-pointer"
                  >
                    <Trash2 className="h-3 w-3" />
                  </button>
                </div>
                <input
                  type="text"
                  value={item.description}
                  aria-label={`Card ${idx + 1} description`}
                  onChange={(e) => {
                    const items = section.items.map((it, i) =>
                      i === idx ? { ...it, description: e.target.value } : it,
                    );
                    onChange({ ...section, items });
                  }}
                  placeholder="Description"
                  className="w-full rounded border border-border bg-background px-2 py-1 text-[11px] text-foreground focus:border-primary focus:outline-none"
                />
              </div>
            ))}

          {section.type === "faq" &&
            section.items.map((item, idx) => (
              <div
                key={idx}
                className="rounded border border-border/70 bg-card/70 p-2 space-y-1.5"
              >
                <div className="flex items-center gap-1.5">
                  <input
                    type="text"
                    value={item.question}
                    aria-label={`FAQ ${idx + 1} question`}
                    onChange={(e) => {
                      const items = section.items.map((it, i) =>
                        i === idx ? { ...it, question: e.target.value } : it,
                      );
                      onChange({ ...section, items });
                    }}
                    placeholder="Question"
                    className="min-w-0 flex-1 rounded border border-border bg-background px-2 py-1 text-[11px] font-medium text-foreground focus:border-primary focus:outline-none"
                  />
                  <button
                    type="button"
                    onClick={() =>
                      onChange({
                        ...section,
                        items: section.items.filter((_, i) => i !== idx),
                      })
                    }
                    aria-label={`Delete FAQ ${idx + 1}`}
                    className="p-1 text-muted-foreground hover:text-destructive cursor-pointer"
                  >
                    <Trash2 className="h-3 w-3" />
                  </button>
                </div>
                <textarea
                  rows={2}
                  value={item.answer}
                  aria-label={`FAQ ${idx + 1} answer`}
                  onChange={(e) => {
                    const items = section.items.map((it, i) =>
                      i === idx ? { ...it, answer: e.target.value } : it,
                    );
                    onChange({ ...section, items });
                  }}
                  placeholder="Answer"
                  className="w-full rounded border border-border bg-background px-2 py-1 text-[11px] text-foreground focus:border-primary focus:outline-none"
                />
              </div>
            ))}

          {section.type === "links" && (
            <div className="space-y-2">
              <div className="grid grid-cols-2 gap-1.5">
                <input
                  type="text"
                  value={section.handle ?? ""}
                  aria-label="Bio handle"
                  onChange={(e) => onChange({ ...section, handle: e.target.value })}
                  placeholder="@handle"
                  className="rounded border border-border bg-card px-2 py-1 text-[11px] text-foreground focus:border-primary focus:outline-none"
                />
                <input
                  type="text"
                  value={section.bio ?? ""}
                  aria-label="Bio description"
                  onChange={(e) => onChange({ ...section, bio: e.target.value })}
                  placeholder="Short bio line"
                  className="rounded border border-border bg-card px-2 py-1 text-[11px] text-foreground focus:border-primary focus:outline-none"
                />
              </div>
              {section.items.map((item, idx) => (
                <div
                  key={item.id || idx}
                  className="rounded-md border border-border/70 bg-card p-2 space-y-1.5"
                >
                  <div className="flex items-center gap-1.5">
                    <select
                      aria-label={`Platform ${idx + 1}`}
                      value={item.platform}
                      onChange={(e) => {
                        const updated = normalizeSocialAccount(
                          e.target.value,
                          item.handle || item.href,
                          item.label,
                        );
                        onChange({
                          ...section,
                          items: section.items.map((it, i) =>
                            i === idx ? { ...updated, id: item.id } : it,
                          ),
                        });
                      }}
                      className="rounded border border-border bg-background px-1.5 py-1 text-[11px] text-foreground focus:border-primary focus:outline-none"
                    >
                      {SUPPORTED_BIO_PLATFORMS.map((p) => (
                        <option key={p} value={p}>
                          {p}
                        </option>
                      ))}
                    </select>
                    <input
                      type="text"
                      value={item.label}
                      aria-label={`Link label ${idx + 1}`}
                      onChange={(e) =>
                        onChange({
                          ...section,
                          items: section.items.map((it, i) =>
                            i === idx ? { ...it, label: e.target.value } : it,
                          ),
                        })
                      }
                      placeholder="Display label"
                      className="flex-1 rounded border border-border bg-background px-2 py-1 text-[11px] text-foreground focus:border-primary focus:outline-none"
                    />
                    <button
                      type="button"
                      aria-label={`Show QR code for ${item.label || `link ${idx + 1}`}`}
                      title="Show QR code for in-person sharing"
                      onClick={() =>
                        onOpenQr?.({
                          label: item.label || item.platform,
                          url: item.href,
                          linkId: item.id,
                        })
                      }
                      className="p-1 text-muted-foreground hover:text-primary cursor-pointer"
                    >
                      <QrCode className="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      aria-label={`Remove link ${idx + 1}`}
                      onClick={() =>
                        onChange({
                          ...section,
                          items: section.items.filter((_, i) => i !== idx),
                        })
                      }
                      className="p-1 text-muted-foreground hover:text-red-500 cursor-pointer"
                    >
                      <Trash2 className="h-3 w-3" />
                    </button>
                  </div>
                  <input
                    type="text"
                    value={item.href}
                    aria-label={`Account URL or handle ${idx + 1}`}
                    onChange={(e) => {
                      const val = e.target.value;
                      const normalized =
                        val.startsWith("http://") ||
                        val.startsWith("https://") ||
                        val.startsWith("mailto:")
                          ? { ...item, href: val }
                          : normalizeSocialAccount(item.platform, val, item.label);
                      onChange({
                        ...section,
                        items: section.items.map((it, i) =>
                          i === idx ? { ...normalized, id: item.id } : it,
                        ),
                      });
                    }}
                    placeholder="@handle or https://..."
                    className="w-full rounded border border-border bg-background px-2 py-1 text-[11px] text-foreground focus:border-primary focus:outline-none"
                  />
                </div>
              ))}
            </div>
          )}

          {section.type === "cta" && (
            <div className="space-y-1.5">
              <input
                type="text"
                value={section.subtext}
                aria-label="CTA subtext"
                onChange={(e) => onChange({ ...section, subtext: e.target.value })}
                placeholder="Subtext"
                className="w-full rounded border border-border bg-card px-2 py-1 text-[11px] text-foreground focus:border-primary focus:outline-none"
              />
              <input
                type="text"
                value={section.buttonLabel}
                aria-label="CTA button label"
                onChange={(e) =>
                  onChange({ ...section, buttonLabel: e.target.value })
                }
                placeholder="Button label"
                className="w-full rounded border border-border bg-card px-2 py-1 text-[11px] text-foreground focus:border-primary focus:outline-none"
              />
            </div>
          )}

          {section.type === "testimonials" &&
            section.items.map((item, idx) => (
              <div key={idx} className="rounded border border-border/70 bg-card/70 p-2 space-y-1.5">
                <input
                  type="text"
                  value={item.quote}
                  onChange={(e) =>
                    onChange({
                      ...section,
                      items: section.items.map((it, i) =>
                        i === idx ? { ...it, quote: e.target.value } : it,
                      ),
                    })
                  }
                  placeholder="Quote"
                  className="w-full rounded border border-border bg-background px-2 py-1 text-[11px] text-foreground"
                />
                <div className="flex items-center gap-1.5">
                  <input
                    type="text"
                    value={item.author}
                    onChange={(e) =>
                      onChange({
                        ...section,
                        items: section.items.map((it, i) =>
                          i === idx ? { ...it, author: e.target.value } : it,
                        ),
                      })
                    }
                    placeholder="Author"
                    className="flex-1 rounded border border-border bg-background px-2 py-1 text-[11px] text-foreground"
                  />
                  <input
                    type="text"
                    value={item.role ?? ""}
                    onChange={(e) =>
                      onChange({
                        ...section,
                        items: section.items.map((it, i) =>
                          i === idx ? { ...it, role: e.target.value } : it,
                        ),
                      })
                    }
                    placeholder="Role"
                    className="flex-1 rounded border border-border bg-background px-2 py-1 text-[11px] text-foreground"
                  />
                </div>
              </div>
            ))}

          {section.type === "timeline" &&
            section.items.map((item, idx) => (
              <div key={idx} className="rounded border border-border/70 bg-card/70 p-2 space-y-1.5">
                <div className="flex items-center gap-1.5">
                  <input
                    type="text"
                    value={item.phase}
                    onChange={(e) =>
                      onChange({
                        ...section,
                        items: section.items.map((it, i) =>
                          i === idx ? { ...it, phase: e.target.value } : it,
                        ),
                      })
                    }
                    placeholder="Phase / Date"
                    className="w-24 rounded border border-border bg-background px-2 py-1 text-[11px] text-foreground"
                  />
                  <input
                    type="text"
                    value={item.title}
                    onChange={(e) =>
                      onChange({
                        ...section,
                        items: section.items.map((it, i) =>
                          i === idx ? { ...it, title: e.target.value } : it,
                        ),
                      })
                    }
                    placeholder="Title"
                    className="flex-1 rounded border border-border bg-background px-2 py-1 text-[11px] text-foreground"
                  />
                </div>
                <input
                  type="text"
                  value={item.description}
                  onChange={(e) =>
                    onChange({
                      ...section,
                      items: section.items.map((it, i) =>
                        i === idx ? { ...it, description: e.target.value } : it,
                      ),
                    })
                  }
                  placeholder="Description"
                  className="w-full rounded border border-border bg-background px-2 py-1 text-[11px] text-foreground"
                />
              </div>
            ))}

          {section.type === "gallery" &&
            section.items.map((item, idx) => (
              <div key={idx} className="rounded border border-border/70 bg-card/70 p-2 flex items-center gap-1.5">
                <input
                  type="text"
                  value={item.title}
                  onChange={(e) =>
                    onChange({
                      ...section,
                      items: section.items.map((it, i) =>
                        i === idx ? { ...it, title: e.target.value } : it,
                      ),
                    })
                  }
                  placeholder="Title"
                  className="flex-1 rounded border border-border bg-background px-2 py-1 text-[11px] text-foreground"
                />
                <input
                  type="text"
                  value={item.caption}
                  onChange={(e) =>
                    onChange({
                      ...section,
                      items: section.items.map((it, i) =>
                        i === idx ? { ...it, caption: e.target.value } : it,
                      ),
                    })
                  }
                  placeholder="Caption"
                  className="flex-1 rounded border border-border bg-background px-2 py-1 text-[11px] text-foreground"
                />
              </div>
            ))}

          {section.type === "pricing_tiers" &&
            section.items.map((item, idx) => (
              <div key={idx} className="rounded border border-border/70 bg-card/70 p-2 space-y-1.5">
                <div className="flex items-center gap-1.5">
                  <input
                    type="text"
                    value={item.name}
                    onChange={(e) =>
                      onChange({
                        ...section,
                        items: section.items.map((it, i) =>
                          i === idx ? { ...it, name: e.target.value } : it,
                        ),
                      })
                    }
                    placeholder="Tier name"
                    className="flex-1 rounded border border-border bg-background px-2 py-1 text-[11px] text-foreground"
                  />
                  <input
                    type="text"
                    value={item.price}
                    onChange={(e) =>
                      onChange({
                        ...section,
                        items: section.items.map((it, i) =>
                          i === idx ? { ...it, price: e.target.value } : it,
                        ),
                      })
                    }
                    placeholder="Price"
                    className="w-24 rounded border border-border bg-background px-2 py-1 text-[11px] text-foreground"
                  />
                </div>
              </div>
            ))}

          {section.type === "feature_split" && (
            <div className="space-y-1.5">
              <input
                type="text"
                value={section.title}
                onChange={(e) => onChange({ ...section, title: e.target.value })}
                placeholder="Split title"
                className="w-full rounded border border-border bg-card px-2 py-1 text-[11px] text-foreground"
              />
              <input
                type="text"
                value={section.description}
                onChange={(e) => onChange({ ...section, description: e.target.value })}
                placeholder="Split description"
                className="w-full rounded border border-border bg-card px-2 py-1 text-[11px] text-foreground"
              />
            </div>
          )}

          {section.type !== "cta" && (
            <button
              type="button"
              onClick={handleAddItem}
              className="inline-flex items-center gap-1 rounded border border-border bg-card px-2 py-1 text-[10px] font-medium text-muted-foreground hover:text-foreground hover:border-primary/40 cursor-pointer"
            >
              <Plus className="h-3 w-3" />
              <span>Add item</span>
            </button>
          )}
        </div>
      )}
    </div>
  );
}

