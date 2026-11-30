import { Search, X } from "lucide-react";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import type { SatFilter, TipoNominaFilter } from "@/hooks/useFilters";
import { cn } from "@/lib/utils";
import type { MainStatus } from "@/lib/status";

interface FilterBarProps {
  search: string;
  onSearch: (value: string) => void;
  statuses: MainStatus[];
  onToggleStatus: (status: MainStatus) => void;
  satFilter: SatFilter;
  onSatFilter: (value: SatFilter) => void;
  tipoNomina: TipoNominaFilter;
  onTipoNomina: (value: TipoNominaFilter) => void;
  onClear: () => void;
  resultCount: number;
}

const statusChips: {
  value: MainStatus;
  label: string;
  variant: "success" | "warning" | "danger";
}[] = [
  { value: "valido", label: "Válidas", variant: "success" },
  { value: "advertencia", label: "Advertencias", variant: "warning" },
  { value: "invalido", label: "Inválidas", variant: "danger" },
];

const satOptions: { value: SatFilter; label: string }[] = [
  { value: "all", label: "SAT: todas" },
  { value: "vigente", label: "Vigentes" },
  { value: "cancelado", label: "Canceladas" },
  { value: "no_encontrado", label: "No encontradas" },
  { value: "error", label: "Con error" },
  { value: "pendiente", label: "Validando" },
];

const tipoOptions: { value: TipoNominaFilter; label: string }[] = [
  { value: "all", label: "Nómina: todas" },
  { value: "O", label: "Ordinarias" },
  { value: "E", label: "Extraordinarias" },
];

export function FilterBar({
  search,
  onSearch,
  statuses,
  onToggleStatus,
  satFilter,
  onSatFilter,
  tipoNomina,
  onTipoNomina,
  onClear,
  resultCount,
}: FilterBarProps) {
  const hasFilters =
    search.length > 0 ||
    statuses.length > 0 ||
    satFilter !== "all" ||
    tipoNomina !== "all";

  const selectClass =
    "h-10 rounded-lg border border-input bg-surface px-3 text-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring";

  return (
    <div className="flex flex-wrap items-center gap-3">
      <div className="relative min-w-[240px] flex-1">
        <Search className="pointer-events-none absolute left-3 top-1/2 size-4 -translate-y-1/2 text-muted-foreground" />
        <Input
          value={search}
          onChange={(e) => onSearch(e.target.value)}
          placeholder="Buscar por empleado, RFC, UUID, departamento…"
          className="pl-9"
        />
      </div>

      <div className="flex flex-wrap items-center gap-1.5">
        {statusChips.map((chip) => {
          const active = statuses.includes(chip.value);
          return (
            <button key={chip.value} type="button" onClick={() => onToggleStatus(chip.value)}>
              <Badge
                variant={active ? chip.variant : "outline"}
                className={cn(
                  "cursor-pointer transition-colors",
                  !active && "opacity-70 hover:opacity-100",
                )}
              >
                {chip.label}
              </Badge>
            </button>
          );
        })}
      </div>

      <select
        value={satFilter}
        onChange={(e) => onSatFilter(e.target.value as SatFilter)}
        className={selectClass}
        aria-label="Filtro SAT"
      >
        {satOptions.map((opt) => (
          <option key={opt.value} value={opt.value}>
            {opt.label}
          </option>
        ))}
      </select>

      <select
        value={tipoNomina}
        onChange={(e) => onTipoNomina(e.target.value as TipoNominaFilter)}
        className={selectClass}
        aria-label="Filtro tipo de nómina"
      >
        {tipoOptions.map((opt) => (
          <option key={opt.value} value={opt.value}>
            {opt.label}
          </option>
        ))}
      </select>

      <span className="text-sm text-muted-foreground">
        {resultCount} resultado{resultCount === 1 ? "" : "s"}
      </span>

      {hasFilters && (
        <Button variant="ghost" size="sm" onClick={onClear}>
          <X className="size-3.5" />
          Limpiar
        </Button>
      )}
    </div>
  );
}
