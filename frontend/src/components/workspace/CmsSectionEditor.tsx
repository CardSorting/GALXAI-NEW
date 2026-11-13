// [LAYER: UI]
import { useState } from "react";
import { ChevronDown, ChevronRight, Plus, Trash2 } from "lucide-react";
import type { CmsSectionBlock } from "@/types/galxai";

interface CmsSectionEditorProps {
  section: CmsSectionBlock;
  onChange: (updated: CmsSectionBlock) => void;
  onRemove: () => void;
}

export function CmsSectionEditor({
  section,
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
    }
    setExpanded(true);
  };

  return (
    <div className="rounded-lg border border-border bg-background-lighter/40 overflow-hidden">
      <div className="flex items-center gap-2 px-2.5 py-2">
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
          onChange={(e) => onChange({ ...section, heading: e.target.value })}
          className="min-w-0 flex-1 rounded border border-transparent bg-transparent px-1.5 py-0.5 text-xs text-foreground focus:border-border focus:bg-card focus:outline-none"
        />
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

