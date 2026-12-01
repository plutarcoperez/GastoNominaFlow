import {
  AlertTriangle,
  Ban,
  CheckCircle2,
  Clock3,
  Database,
  Loader2,
  SearchX,
  ShieldAlert,
  ShieldCheck,
  UserCheck,
  UserPlus,
  UserX,
} from "lucide-react";
import type { ReactNode } from "react";

import { Badge } from "@/components/ui/badge";
import { cn } from "@/lib/utils";
import type {
  OverallStatus,
  ProviderLookupResult,
  ProviderLookupStatus,
  SatStatus,
} from "@/types";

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

const providerConfig: Record<
  ProviderLookupStatus,
  {
    label: string;
    variant: "info" | "success" | "warning" | "danger" | "muted";
    icon: ReactNode;
  }
> = {
  por_agregar: {
    label: "Por agregar",
    variant: "info",
    icon: <UserPlus className="size-3" />,
  },
  ya_existe: {
    label: "Ya existe",
    variant: "success",
    icon: <UserCheck className="size-3" />,
  },
  sin_proveedor: {
    label: "Sin proveedor",
    variant: "warning",
    icon: <UserX className="size-3" />,
  },
  sin_configuracion: {
    label: "Sin config.",
    variant: "muted",
    icon: <Database className="size-3" />,
  },
  error: {
    label: "Error",
    variant: "danger",
    icon: <AlertTriangle className="size-3" />,
  },
};

export function ProviderLookupBadge({
  lookup,
  sample,
  className,
}: {
  lookup?: ProviderLookupResult | null;
  /** En datos de ejemplo no se consulta SQL. */
  sample?: boolean;
  className?: string;
}) {
  if (!lookup) {
    if (sample) {
      return (
        <Badge variant="outline" className={cn("gap-1", className)}>
          <Database className="size-3" />
          Ejemplo
        </Badge>
      );
    }
    return (
      <Badge variant="muted" className={cn("gap-1", className)}>
        <Loader2 className="size-3 animate-spin" />
        Buscando…
      </Badge>
    );
  }

  const config = providerConfig[lookup.estado];
  const title = [
    lookup.proveedor ? `Proveedor: ${lookup.proveedor}` : null,
    lookup.nombreProveedor
      ? `Nombre: ${lookup.nombreProveedor}`
      : null,
    lookup.databaseName ? `BD: ${lookup.databaseName}` : null,
    lookup.mensaje,
  ]
    .filter(Boolean)
    .join(" · ");

  return (
    <Badge
      variant={config.variant}
      className={cn("gap-1", className)}
      title={title || undefined}
    >
      {config.icon}
      {config.label}
    </Badge>
  );
}
