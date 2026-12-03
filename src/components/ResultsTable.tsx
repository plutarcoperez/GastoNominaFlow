import {
  ChevronDown,
  ChevronUp,
  Eye,
  FileCode2,
  FolderSearch,
  TriangleAlert,
} from "lucide-react";

import {
  OverallBadge,
  ProviderLookupBadge,
  SatBadge,
} from "@/components/StatusBadge";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { abbreviate, formatCurrency, formatDate, tipoNominaLabel } from "@/lib/format";
import { cn } from "@/lib/utils";
import type { SortDir, SortKey } from "@/hooks/useFilters";
import type { ProcessedNomina } from "@/types";

interface ResultsTableProps {
  items: ProcessedNomina[];
  sortKey: SortKey;
  sortDir: SortDir;
  onSort: (key: SortKey) => void;
  onSelect: (item: ProcessedNomina) => void;
  onReveal: (path: string) => void;
  onOpenFile: (path: string) => void;
  /** En datos de ejemplo no se consulta Prov. */
  isSample?: boolean;
}

interface Column {
  key: SortKey | "tipo" | "personal" | "acciones";
  label: string;
  sortable: boolean;
  className?: string;
}

const columns: Column[] = [
  { key: "overall", label: "Estado", sortable: true, className: "w-[120px]" },
  { key: "uuid", label: "Folio Fiscal (UUID)", sortable: true, className: "w-[230px]" },
  { key: "empleado", label: "Empleado", sortable: true },
  { key: "empresa", label: "Empresa", sortable: true },
  { key: "personal", label: "Proveedor", sortable: false, className: "w-[175px]" },
  { key: "tipo", label: "Tipo", sortable: false, className: "w-[105px]" },
  { key: "fechaPago", label: "Fecha pago", sortable: true, className: "w-[115px]" },
  { key: "percepciones", label: "Percepciones", sortable: true, className: "w-[130px] text-right" },
  { key: "deducciones", label: "Deducciones", sortable: true, className: "w-[125px] text-right" },
  { key: "total", label: "Neto", sortable: true, className: "w-[125px] text-right" },
  { key: "sat", label: "SAT", sortable: true, className: "w-[125px]" },
  { key: "acciones", label: "Acciones", sortable: false, className: "w-[130px]" },
];

export function ResultsTable({
  items,
  sortKey,
  sortDir,
  onSort,
  onSelect,
  onReveal,
  onOpenFile,
  isSample,
}: ResultsTableProps) {
  if (items.length === 0) {
    return (
      <div className="flex flex-col items-center justify-center rounded-xl border border-border bg-surface py-16 text-center">
        <p className="text-sm font-medium">No hay resultados que coincidan</p>
        <p className="mt-1 text-sm text-muted-foreground">
          Ajusta la búsqueda o los filtros para ver más nóminas.
        </p>
      </div>
    );
  }

  return (
    <div className="overflow-hidden rounded-xl border border-border bg-surface shadow-sm">
      <div className="overflow-x-auto">
        <table className="w-full border-collapse text-sm">
          <thead>
            <tr className="border-b border-border bg-surface-muted/60">
              {columns.map((col) => {
                const isActive = col.sortable && sortKey === col.key;
                return (
                  <th
                    key={col.key}
                    className={cn(
                      "px-3 py-2.5 text-left text-xs font-semibold uppercase tracking-wide text-muted-foreground",
                      col.className,
                    )}
                  >
                    {col.sortable ? (
                      <button
                        type="button"
                        onClick={() => onSort(col.key as SortKey)}
                        className={cn(
                          "inline-flex items-center gap-1 transition-colors hover:text-foreground",
                          isActive && "text-foreground",
                          col.className?.includes("text-right") && "w-full justify-end",
                        )}
                      >
                        {col.label}
                        {isActive &&
                          (sortDir === "asc" ? (
                            <ChevronUp className="size-3" />
                          ) : (
                            <ChevronDown className="size-3" />
                          ))}
                      </button>
                    ) : (
                      col.label
                    )}
                  </th>
                );
              })}
            </tr>
          </thead>
          <tbody>
            {items.map((item) => {
              const { nomina } = item;
              const tipo = tipoNominaLabel[nomina.datos.tipoNomina] ?? nomina.datos.tipoNomina;
              const hasWarnings = item.warnings.length > 0;

              return (
                <tr
                  key={nomina.uuid || nomina.rutaXml}
                  className={cn(
                    "cursor-pointer border-b border-border/70 transition-colors last:border-0",
                    item.overall === "valido" && "hover:bg-accent/40",
                    item.overall === "advertencia" &&
                      "bg-warning/5 hover:bg-warning/10",
                    item.overall === "invalido" &&
                      "bg-destructive/5 hover:bg-destructive/10",
                  )}
                  onClick={() => onSelect(item)}
                >
                  <td className="px-3 py-2.5">
                    <div className="flex items-center gap-1">
                      <OverallBadge status={item.overall} />
                      {hasWarnings && (
                        <TriangleAlert
                          className="size-3.5 text-warning"
                          aria-label="Tiene avisos"
                        />
                      )}
                    </div>
                  </td>
                  <td className="px-3 py-2.5">
                    <span className="font-mono text-xs text-muted-foreground">
                      {abbreviate(nomina.uuid, 24)}
                    </span>
                  </td>
                  <td className="px-3 py-2.5">
                    <div className="font-medium">
                      {abbreviate(nomina.receptor.nombre, 28)}
                    </div>
                    <div className="flex items-center gap-2 font-mono text-xs text-muted-foreground">
                      <span>{nomina.receptor.rfc}</span>
                      {nomina.datos.receptor.numEmpleado && (
                        <span className="rounded bg-muted px-1 py-0.5">
                          {nomina.datos.receptor.numEmpleado}
                        </span>
                      )}
                    </div>
                  </td>
                  <td className="px-3 py-2.5">
                    <div className="font-medium">
                      {abbreviate(nomina.emisor.nombre, 26)}
                    </div>
                    <div className="font-mono text-xs text-muted-foreground">
                      {nomina.emisor.rfc}
                    </div>
                  </td>
                  <td className="px-3 py-2.5">
                    <div className="flex flex-wrap items-center gap-1">
                      {item.providerLookup?.procesado && (
                        <Badge
                          variant="success"
                          title="Ya registrado en la tabla de control GastoNominaXML"
                        >
                          Procesado
                        </Badge>
                      )}
                      <ProviderLookupBadge
                        lookup={item.providerLookup}
                        sample={isSample}
                      />
                      {item.providerLookup?.conceptosFaltantes &&
                        item.providerLookup.conceptosFaltantes.length > 0 && (
                          <Badge
                            variant="danger"
                            title={`Faltan en Concepto (GAS): ${item.providerLookup.conceptosFaltantes.join(", ")}`}
                          >
                            Falta concepto
                          </Badge>
                        )}
                      {item.providerLookup?.sinProyecto &&
                        item.providerLookup.proveedor &&
                        item.providerLookup.estado !== "sin_configuracion" &&
                        item.providerLookup.estado !== "error" && (
                          <Badge variant="warning" title="No tiene proyecto en Prov ni en ProvPoyecto">
                            Sin proyecto
                          </Badge>
                        )}
                    </div>
                  </td>
                  <td className="px-3 py-2.5">
                    <Badge variant="outline">{tipo || "—"}</Badge>
                  </td>
                  <td className="whitespace-nowrap px-3 py-2.5 text-muted-foreground">
                    {formatDate(nomina.datos.fechaPago)}
                  </td>
                  <td className="whitespace-nowrap px-3 py-2.5 text-right font-medium tabular-nums">
                    {formatCurrency(nomina.datos.totalPercepciones, nomina.moneda)}
                  </td>
                  <td className="whitespace-nowrap px-3 py-2.5 text-right tabular-nums text-muted-foreground">
                    {formatCurrency(nomina.datos.totalDeducciones, nomina.moneda)}
                  </td>
                  <td className="whitespace-nowrap px-3 py-2.5 text-right font-semibold tabular-nums">
                    {formatCurrency(nomina.total, nomina.moneda)}
                  </td>
                  <td className="px-3 py-2.5">
                    <SatBadge status={item.sat.status} />
                  </td>
                  <td className="px-3 py-2.5">
                    <div className="flex items-center gap-1">
                      <Button
                        variant="ghost"
                        size="icon"
                        title="Ver detalle"
                        onClick={(e) => {
                          e.stopPropagation();
                          onSelect(item);
                        }}
                      >
                        <Eye className="size-4" />
                      </Button>
                      <Button
                        variant="ghost"
                        size="icon"
                        title="Abrir XML"
                        onClick={(e) => {
                          e.stopPropagation();
                          onOpenFile(nomina.rutaXml);
                        }}
                      >
                        <FileCode2 className="size-4" />
                      </Button>
                      <Button
                        variant="ghost"
                        size="icon"
                        title="Mostrar en carpeta"
                        onClick={(e) => {
                          e.stopPropagation();
                          onReveal(nomina.rutaXml);
                        }}
                      >
                        <FolderSearch className="size-4" />
                      </Button>
                    </div>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </div>
  );
}
