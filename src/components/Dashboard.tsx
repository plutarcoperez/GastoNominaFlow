import { useMemo } from "react";
import {
  CircleDollarSign,
  FileCheck2,
  FileX2,
  Files,
  TriangleAlert,
} from "lucide-react";

import { Card } from "@/components/ui/card";
import { computeStats } from "@/lib/status";
import { formatCurrency } from "@/lib/format";
import { cn } from "@/lib/utils";
import type { ProcessedNomina } from "@/types";

interface DashboardProps {
  items: ProcessedNomina[];
}

export function Dashboard({ items }: DashboardProps) {
  // Cada nómina se clasifica en un único estado principal (sin doble conteo).
  const stats = useMemo(() => computeStats(items), [items]);

  const segments = [
    { label: "Válidas", value: stats.validos, className: "bg-success" },
    { label: "Advertencias", value: stats.advertencias, className: "bg-warning" },
    { label: "Inválidas", value: stats.invalidos, className: "bg-destructive" },
  ];
  const totalForBar = stats.total || 1;

  return (
    <div className="grid gap-4 lg:grid-cols-[minmax(0,2fr)_minmax(0,1fr)]">
      <div className="grid grid-cols-2 gap-4 xl:grid-cols-4">
        <MetricCard
          label="Nóminas"
          value={String(stats.total)}
          icon={<Files className="size-4" />}
          tone="neutral"
        />
        <MetricCard
          label="Válidas"
          value={String(stats.validos)}
          icon={<FileCheck2 className="size-4" />}
          tone="success"
        />
        <MetricCard
          label="Advertencias"
          value={String(stats.advertencias)}
          icon={<TriangleAlert className="size-4" />}
          tone="warning"
        />
        <MetricCard
          label="Inválidas"
          value={String(stats.invalidos)}
          icon={<FileX2 className="size-4" />}
          tone="danger"
        />
      </div>

      <Card className="flex flex-col justify-between p-5">
        <div className="flex items-start justify-between">
          <div>
            <p className="text-sm text-muted-foreground">Neto a pagar (válidas)</p>
            <p className="mt-1 text-2xl font-semibold tracking-tight">
              {formatCurrency(stats.netoValido)}
            </p>
            <p className="mt-1 text-xs text-muted-foreground">
              Percepciones: {formatCurrency(stats.percepcionesValidas)}
            </p>
          </div>
          <div className="flex size-9 items-center justify-center rounded-lg bg-primary/10 text-primary">
            <CircleDollarSign className="size-5" />
          </div>
        </div>

        <div className="mt-4 space-y-2">
          <div className="flex h-2.5 w-full overflow-hidden rounded-full bg-muted">
            {segments.map((s) =>
              s.value > 0 ? (
                <div
                  key={s.label}
                  className={cn("h-full transition-all duration-500", s.className)}
                  style={{ width: `${(s.value / totalForBar) * 100}%` }}
                  title={`${s.label}: ${s.value}`}
                />
              ) : null,
            )}
          </div>
          <div className="flex flex-wrap gap-x-4 gap-y-1 text-xs text-muted-foreground">
            {segments.map((s) => (
              <span key={s.label} className="inline-flex items-center gap-1.5">
                <span className={cn("size-2 rounded-full", s.className)} />
                {s.label}: {s.value}
              </span>
            ))}
          </div>
        </div>
      </Card>
    </div>
  );
}

type Tone = "neutral" | "success" | "danger" | "warning";

const toneClasses: Record<Tone, string> = {
  neutral: "bg-muted text-muted-foreground",
  success: "bg-success/10 text-success",
  danger: "bg-destructive/10 text-destructive",
  warning: "bg-warning/15 text-warning-foreground dark:text-warning",
};

function MetricCard({
  label,
  value,
  icon,
  tone,
}: {
  label: string;
  value: string;
  icon: React.ReactNode;
  tone: Tone;
}) {
  return (
    <Card className="p-4">
      <div className="flex items-center justify-between">
        <p className="text-xs font-medium text-muted-foreground">{label}</p>
        <span
          className={cn(
            "flex size-7 items-center justify-center rounded-md",
            toneClasses[tone],
          )}
        >
          {icon}
        </span>
      </div>
      <p className="mt-2 text-2xl font-semibold tracking-tight">{value}</p>
    </Card>
  );
}
