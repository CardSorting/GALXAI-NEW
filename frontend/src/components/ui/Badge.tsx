// [LAYER: UI]
import type { ReactNode } from "react";
import { cn } from "@/lib/utils";

export interface BadgeProps {
  children: ReactNode;
  variant?: "default" | "primary" | "success" | "warning" | "destructive" | "outline";
  className?: string;
}

const VARIANT_CLASSES: Record<NonNullable<BadgeProps["variant"]>, string> = {
  default: "bg-muted text-muted-foreground",
  primary: "bg-primary/12 text-primary border border-primary/20",
  success:
    "bg-emerald-500/12 text-emerald-700 dark:text-emerald-400 border border-emerald-500/20",
  warning:
    "bg-amber-500/12 text-amber-700 dark:text-amber-400 border border-amber-500/25",
  destructive:
    "bg-destructive/12 text-destructive border border-destructive/20",
  outline: "border border-border text-muted-foreground bg-background",
};

export function Badge({
  children,
  variant = "default",
  className,
}: BadgeProps) {
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1 rounded-md px-2 py-0.5 text-[11px] font-medium leading-tight",
        VARIANT_CLASSES[variant],
        className,
      )}
    >
      {children}
    </span>
  );
}
