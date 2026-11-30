import {
  AlertTriangle,
  Ban,
  CheckCircle2,
  Clock3,
  SearchX,
  ShieldAlert,
  ShieldCheck,
} from "lucide-react";
import type { ReactNode } from "react";

import { Badge } from "@/components/ui/badge";
import { cn } from "@/lib/utils";
import type { OverallStatus, SatStatus } from "@/types";

const overallConfig: Record<
  OverallStatus,
  { label: string; variant: "success" | "warning" | "danger"; icon: ReactNode }
> = {
  valido: { label: "Válido", variant: "success", icon: <CheckCircle2 className="size-3" /> },
  advertencia: {
    label: "Advertencia",
    variant: "warning",
    icon: <AlertTriangle className="size-3" />,
  },
  invalido: {
    label: "Inválido",
    variant: "danger",
    icon: <ShieldAlert className="size-3" />,
  },
};

const satConfig: Record<
  SatStatus,
  { label: string; variant: "success" | "warning" | "danger" | "muted"; icon: ReactNode }
> = {
  vigente: { label: "Vigente", variant: "success", icon: <ShieldCheck className="size-3" /> },
  cancelado: { label: "Cancelado", variant: "danger", icon: <Ban className="size-3" /> },
  no_encontrado: {
    label: "No encontrado",
    variant: "warning",
    icon: <SearchX className="size-3" />,
  },
  error: { label: "Error", variant: "danger", icon: <AlertTriangle className="size-3" /> },
  pendiente: {
    label: "Validando…",
    variant: "muted",
    icon: <Clock3 className="size-3 animate-pulse" />,
  },
};

export function OverallBadge({
  status,
  className,
}: {
  status: OverallStatus;
  className?: string;
}) {
  const config = overallConfig[status];
  return (
    <Badge variant={config.variant} className={cn("gap-1", className)}>
      {config.icon}
      {config.label}
    </Badge>
  );
}

export function SatBadge({
  status,
  className,
}: {
  status: SatStatus;
  className?: string;
}) {
  const config = satConfig[status];
  return (
    <Badge variant={config.variant} className={cn("gap-1", className)}>
      {config.icon}
      {config.label}
    </Badge>
  );
}
