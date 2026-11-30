import type { HTMLAttributes } from "react";

import { cn } from "@/lib/utils";

type Variant =
  | "default"
  | "success"
  | "danger"
  | "warning"
  | "info"
  | "muted"
  | "outline";

const variants: Record<Variant, string> = {
  default: "bg-primary/15 text-primary border-primary/20",
  success: "bg-success/15 text-success border-success/20",
  danger: "bg-destructive/15 text-destructive border-destructive/20",
  warning: "bg-warning/20 text-warning-foreground border-warning/30 dark:text-warning",
  info: "bg-primary/10 text-primary border-primary/20",
  muted: "bg-muted text-muted-foreground border-border",
  outline: "bg-transparent text-muted-foreground border-border",
};

export interface BadgeProps extends HTMLAttributes<HTMLSpanElement> {
  variant?: Variant;
}

export function Badge({ className, variant = "default", ...props }: BadgeProps) {
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1 whitespace-nowrap rounded-full border px-2.5 py-0.5 text-xs font-medium",
        variants[variant],
        className,
      )}
      {...props}
    />
  );
}
