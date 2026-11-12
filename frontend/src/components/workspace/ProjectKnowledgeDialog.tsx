// [LAYER: UI]
import { useEffect, useState } from "react";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";

interface ProjectKnowledgeDialogProps {
  open: boolean;
  onClose: () => void;
  initialValue: string;
  onSave: (knowledge: string) => void;
}

export function ProjectKnowledgeDialog({
  open,
  onClose,
  initialValue,
  onSave,
}: ProjectKnowledgeDialogProps) {
  const [value, setValue] = useState(initialValue);

  useEffect(() => {
    if (open) setValue(initialValue);
  }, [open, initialValue]);

  return (
    <Dialog
      open={open}
      onClose={onClose}
      title="Project Knowledge"
      description="Persistent instructions included with every build, plan, and iteration for this app."
    >
      <div className="space-y-3">
        <textarea
          value={value}
          onChange={(e) => setValue(e.target.value)}
          rows={5}
          placeholder="e.g. Use crisp neutral surfaces, WCAG AA contrast, concise microcopy, and keyboard-accessible controls."
          className="w-full rounded-xl border border-border bg-background p-3 text-xs text-foreground placeholder:text-muted-foreground/70 focus:outline-none focus:border-ring"
        />
        <p className="text-[11px] text-muted-foreground">
          Mirrors Lovable’s project-level knowledge base so your design rules stay consistent across turns.
        </p>
        <div className="flex justify-end gap-2 pt-1">
          <Button variant="secondary" size="sm" onClick={onClose}>
            Cancel
          </Button>
          <Button
            variant="primary"
            size="sm"
            onClick={() => {
              onSave(value.trim());
              onClose();
            }}
          >
            Save Instructions
          </Button>
        </div>
      </div>
    </Dialog>
  );
}
