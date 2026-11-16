// [LAYER: UI]
import {
  forwardRef,
  useEffect,
  useId,
  useState,
  type InputHTMLAttributes,
  type ReactNode,
  type SelectHTMLAttributes,
  type TextareaHTMLAttributes,
} from "react";
import { cn } from "@/lib/utils";

const BASE_CONTROL_CLASS =
  "w-full rounded-lg border border-border bg-background text-xs text-foreground transition-colors placeholder:text-muted-foreground/75 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:border-ring disabled:cursor-not-allowed disabled:opacity-50";

export const Input = forwardRef<
  HTMLInputElement,
  InputHTMLAttributes<HTMLInputElement>
>(({ className, ...props }, ref) => (
  <input
    ref={ref}
    className={cn(BASE_CONTROL_CLASS, "h-8 px-2.5 py-1.5", className)}
    {...props}
  />
));
Input.displayName = "Input";

export const Select = forwardRef<
  HTMLSelectElement,
  SelectHTMLAttributes<HTMLSelectElement>
>(({ className, ...props }, ref) => (
  <select
    ref={ref}
    className={cn(BASE_CONTROL_CLASS, "h-8 px-2.5 py-1 cursor-pointer", className)}
    {...props}
  />
));
Select.displayName = "Select";

export const Textarea = forwardRef<
  HTMLTextAreaElement,
  TextareaHTMLAttributes<HTMLTextAreaElement>
>(({ className, ...props }, ref) => (
  <textarea
    ref={ref}
    className={cn(BASE_CONTROL_CLASS, "px-2.5 py-2 leading-relaxed", className)}
    {...props}
  />
));
Textarea.displayName = "Textarea";

interface FieldProps {
  label: string;
  hint?: string;
  error?: string | null;
  className?: string;
  children: ReactNode;
}

export function Field({ label, hint, error, className, children }: FieldProps) {
  const hintId = useId();
  return (
    <label className={cn("block space-y-1", className)}>
      <div className="flex items-center justify-between gap-2">
        <span className="text-[11px] font-medium text-muted-foreground">
          {label}
        </span>
        {hint && (
          <span id={hintId} className="text-[10px] text-muted-foreground">
            {hint}
          </span>
        )}
      </div>
      {children}
      {error && (
        <p role="alert" className="text-[11px] font-medium text-destructive">
          {error}
        </p>
      )}
    </label>
  );
}

type StatusTone = "neutral" | "info" | "success" | "warning" | "danger";

const TONE_MAP: Record<StatusTone, string> = {
  neutral: "border-border bg-muted/70 text-foreground",
  info: "border-primary/30 bg-primary/10 text-primary",
  success:
    "border-emerald-500/30 bg-emerald-500/12 text-emerald-700 dark:text-emerald-300",
  warning:
    "border-amber-500/35 bg-amber-500/12 text-amber-800 dark:text-amber-300",
  danger:
    "border-destructive/35 bg-destructive/10 text-destructive",
};

export function StatusPill({
  tone = "neutral",
  className,
  children,
}: {
  tone?: StatusTone;
  className?: string;
  children: ReactNode;
}) {
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-[10px] font-semibold tracking-tight",
        TONE_MAP[tone],
        className,
      )}
    >
      {children}
    </span>
  );
}

interface ConfirmButtonProps {
  label: string;
  confirmLabel?: string;
  title?: string;
  disabled?: boolean;
  tone?: "danger" | "warning" | "primary";
  onConfirm: () => Promise<void> | void;
  className?: string;
}

/**
 * Two-step inline confirmation button that prevents accidental clicks on
 * irreversible financial, lifecycle, or RBAC mutations without heavy modals.
 */
export function ConfirmButton({
  label,
  confirmLabel = "Confirm?",
  title,
  disabled = false,
  tone = "danger",
  onConfirm,
  className,
}: ConfirmButtonProps) {
  const [armed, setArmed] = useState(false);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!armed) return;
    const timer = window.setTimeout(() => setArmed(false), 4000);
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setArmed(false);
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.clearTimeout(timer);
      window.removeEventListener("keydown", onKey);
    };
  }, [armed]);

  const handleClick = async () => {
    if (disabled || busy) return;
    if (!armed) {
      setArmed(true);
      return;
    }
    setBusy(true);
    try {
      await onConfirm();
    } finally {
      setBusy(false);
      setArmed(false);
    }
  };

  return (
    <button
      type="button"
      disabled={disabled || busy}
      title={armed ? "Click again to confirm (Esc cancels)" : title}
      aria-label={armed ? `${confirmLabel} (click again to confirm)` : label}
      onClick={() => void handleClick()}
      onBlur={() => setArmed(false)}
      className={cn(
        "inline-flex items-center rounded-md border px-2 py-1 text-[11px] font-medium transition-colors cursor-pointer",
        "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-45 disabled:cursor-not-allowed",
        armed
          ? tone === "primary"
            ? "border-primary bg-primary text-primary-foreground font-semibold"
            : tone === "warning"
              ? "border-amber-600 bg-amber-600 text-white font-semibold"
              : "border-destructive bg-destructive text-destructive-foreground font-semibold"
          : tone === "danger"
            ? "border-destructive/30 text-destructive hover:bg-destructive/10"
            : "border-border text-muted-foreground hover:bg-muted hover:text-foreground",
        className,
      )}
    >
      {busy ? "Working…" : armed ? confirmLabel : label}
    </button>
  );
}
