import { useCallback, useEffect, useMemo, useState } from "react";
import {
  CheckCircle2,
  History,
  Loader2,
  Trash2,
  X,
} from "lucide-react";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import { formatCurrency } from "@/lib/format";
import {
  getHistorialPruebas,
  isTauri,
  limpiarHistorial,
} from "@/lib/tauri";
import { cn, formatearMensajeError } from "@/lib/utils";
import type {
  HistoryCleanupResult,
  HistoryMovement,
} from "@/types";

interface HistoryDialogProps {
  open: boolean;
  onClose: () => void;
}

type DatePreset = "hoy" | "ayer" | "7d" | "todos" | "rango";

const SELECT_CLASS =
  "flex h-9 rounded-lg border border-input bg-surface px-3 py-2 text-sm " +
  "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring";

function localDateKey(date: Date): string {
  const year = date.getFullYear();
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${year}-${month}-${day}`;
}

function shiftDays(days: number): string {
  const date = new Date();
  date.setDate(date.getDate() + days);
  return localDateKey(date);
}

function rowKey(row: HistoryMovement): string {
  return `${row.database}:${row.gastoId}`;
}

function isSelectable(row: HistoryMovement): boolean {
  return row.estatus === "CONCLUIDO" || row.estatus === "SINAFECTAR";
}

/**
 * Historial de pruebas: muestra los gastos generados por la app y permite
 * seleccionar cuáles cancelar (CONCLUIDO) o eliminar (SINAFECTAR).
 */
export function HistoryDialog({ open, onClose }: HistoryDialogProps) {
  const [rows, setRows] = useState<HistoryMovement[]>([]);
  const [loadErrors, setLoadErrors] = useState<string[]>([]);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);

  const [preset, setPreset] = useState<DatePreset>("hoy");
  const [rangeStart, setRangeStart] = useState("");
  const [rangeEnd, setRangeEnd] = useState("");
  const [baseFilter, setBaseFilter] = useState("todas");
  const [verCancelados, setVerCancelados] = useState(false);

  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [confirming, setConfirming] = useState(false);
  const [running, setRunning] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);
  const [result, setResult] = useState<HistoryCleanupResult | null>(null);

  const load = useCallback(async () => {
    if (!isTauri) return;
    setLoading(true);
    setLoadError(null);
    try {
      const data = await getHistorialPruebas();
      setRows(data.movimientos);
      setLoadErrors(data.errores);
    } catch (err) {
      setRows([]);
      setLoadErrors([]);
      setLoadError(err instanceof Error ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    if (!open) return;
    setPreset("hoy");
    setRangeStart("");
    setRangeEnd("");
    setBaseFilter("todas");
    setVerCancelados(false);
    setSelected(new Set());
    setConfirming(false);
    setActionError(null);
    setResult(null);
    void load();
  }, [open, load]);

  useEffect(() => {
    if (!open) return;
    const handler = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !running) onClose();
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, [open, onClose, running]);

  const today = localDateKey(new Date());
  const yesterday = shiftDays(-1);
  const weekStart = shiftDays(-6);

  const bases = useMemo(
    () => Array.from(new Set(rows.map((row) => row.database))).sort(),
    [rows],
  );

  const visible = useMemo(() => {
    return rows.filter((row) => {
      if (baseFilter !== "todas" && row.database !== baseFilter) return false;
      if (!verCancelados && row.estatus === "CANCELADO") return false;
      const date = row.fechaProceso.slice(0, 10);
      if (preset === "hoy" && date !== today) return false;
      if (preset === "ayer" && date !== yesterday) return false;
      if (preset === "7d" && (date < weekStart || date > today)) return false;
      if (preset === "rango") {
        if (rangeStart && date < rangeStart) return false;
        if (rangeEnd && date > rangeEnd) return false;
      }
      return true;
    });
  }, [
    rows,
    baseFilter,
    verCancelados,
    preset,
    today,
    yesterday,
    weekStart,
    rangeStart,
    rangeEnd,
  ]);

  const selectableVisible = useMemo(
    () => visible.filter(isSelectable),
    [visible],
  );

  useEffect(() => {
    setConfirming(false);
    setSelected((previous) => {
      if (previous.size === 0) return previous;
      const allowed = new Set(selectableVisible.map(rowKey));
      const next = new Set<string>();
      previous.forEach((key) => {
        if (allowed.has(key)) next.add(key);
      });
      return next.size === previous.size ? previous : next;
    });
  }, [selectableVisible]);

  const selectedRows = useMemo(
    () => rows.filter((row) => selected.has(rowKey(row)) && isSelectable(row)),
    [rows, selected],
  );
  const selectedConcluidos = selectedRows.filter(
    (row) => row.estatus === "CONCLUIDO",
  ).length;
  const selectedSinafectar = selectedRows.filter(
    (row) => row.estatus === "SINAFECTAR",
  ).length;
  const allVisibleSelected =
    selectableVisible.length > 0 &&
    selectableVisible.every((row) => selected.has(rowKey(row)));

  if (!open) return null;

  const toggleRow = (row: HistoryMovement) => {
    if (!isSelectable(row)) return;
    setConfirming(false);
    setActionError(null);
    setSelected((previous) => {
      const next = new Set(previous);
      const key = rowKey(row);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  };

  const toggleAll = () => {
    setConfirming(false);
    setActionError(null);
    setSelected((previous) => {
      const next = new Set(previous);
      if (allVisibleSelected) {
        selectableVisible.forEach((row) => next.delete(rowKey(row)));
      } else {
        selectableVisible.forEach((row) => next.add(rowKey(row)));
      }
      return next;
    });
  };

  const handleClean = async () => {
    if (selectedRows.length === 0 || running) return;
    setRunning(true);
    setActionError(null);
    setResult(null);
    try {
      const response = await limpiarHistorial(
        selectedRows.map((row) => ({
          database: row.database,
          gastoId: row.gastoId,
        })),
      );
      setResult(response);
      setSelected(new Set());
      setConfirming(false);
      await load();
    } catch (err) {
      setActionError(err instanceof Error ? err.message : String(err));
    } finally {
      setRunning(false);
    }
  };

  return (
    <div className="fixed inset-0 z-[60] flex items-center justify-center p-4">
      <div
        className="animate-fade-in absolute inset-0 bg-black/50 backdrop-blur-sm"
        onClick={() => {
          if (!running) onClose();
        }}
      />
      <div className="animate-slide-in relative flex max-h-[92vh] w-full max-w-5xl flex-col overflow-hidden rounded-xl border border-border bg-surface shadow-2xl">
        <div className="flex items-start justify-between gap-3 border-b border-border p-5">
          <div>
            <h2 className="flex items-center gap-2 text-lg font-semibold">
              <History className="size-5 text-primary" />
              Historial
            </h2>
            <p className="mt-0.5 text-xs text-muted-foreground">
              Gastos generados por la app. Selecciona cuáles cancelar
              (CONCLUIDO) o eliminar (SINAFECTAR).
            </p>
          </div>
          <Button
            variant="ghost"
            size="icon"
            onClick={onClose}
            disabled={running}
            title="Cerrar"
          >
            <X className="size-5" />
          </Button>
        </div>

        <div className="flex flex-wrap items-end gap-3 border-b border-border p-4">
          <label className="flex flex-col gap-1 text-[11px] text-muted-foreground">
            Fecha
            <select
              className={SELECT_CLASS}
              value={preset}
              onChange={(event) => setPreset(event.target.value as DatePreset)}
            >
              <option value="hoy">Hoy</option>
              <option value="ayer">Ayer</option>
              <option value="7d">Últimos 7 días</option>
              <option value="todos">Todos</option>
              <option value="rango">Rango…</option>
            </select>
          </label>

          {preset === "rango" && (
            <>
              <label className="flex flex-col gap-1 text-[11px] text-muted-foreground">
                Desde
                <Input
                  type="date"
                  className="h-9 w-40"
                  value={rangeStart}
                  onChange={(event) => setRangeStart(event.target.value)}
                />
              </label>
              <label className="flex flex-col gap-1 text-[11px] text-muted-foreground">
                Hasta
                <Input
                  type="date"
                  className="h-9 w-40"
                  value={rangeEnd}
                  onChange={(event) => setRangeEnd(event.target.value)}
                />
              </label>
            </>
          )}

          <label className="flex flex-col gap-1 text-[11px] text-muted-foreground">
            Base
            <select
              className={SELECT_CLASS}
              value={baseFilter}
              onChange={(event) => setBaseFilter(event.target.value)}
            >
              <option value="todas">Todas</option>
              {bases.map((base) => (
                <option key={base} value={base}>
                  {base}
                </option>
              ))}
            </select>
          </label>

          <label className="ml-auto flex items-center gap-2 pb-2 text-xs">
            <Switch
              checked={verCancelados}
              onCheckedChange={setVerCancelados}
              aria-label="Ver cancelados"
            />
            Ver cancelados
          </label>
        </div>

        <div className="flex-1 overflow-auto p-4">
          {loading ? (
            <p className="flex items-center gap-2 py-10 text-sm text-muted-foreground">
              <Loader2 className="size-4 animate-spin" />
              Cargando historial…
            </p>
          ) : loadError ? (
            <p className="whitespace-pre-line py-10 text-sm text-destructive">
              {formatearMensajeError(loadError)}
            </p>
          ) : visible.length === 0 ? (
            <p className="py-10 text-center text-sm text-muted-foreground">
              No hay gastos de la app para el filtro seleccionado.
            </p>
          ) : (
            <table className="w-full border-collapse text-xs">
              <thead>
                <tr className="border-b border-border text-left text-muted-foreground">
                  <th className="w-8 px-2 py-2">
                    <input
                      type="checkbox"
                      className="size-4 accent-primary"
                      checked={allVisibleSelected}
                      disabled={selectableVisible.length === 0}
                      onChange={toggleAll}
                      aria-label="Seleccionar todos los visibles"
                    />
                  </th>
                  <th className="px-2 py-2 font-medium">Fecha proceso</th>
                  <th className="px-2 py-2 font-medium">Base</th>
                  <th className="px-2 py-2 font-medium">Proveedor</th>
                  <th className="px-2 py-2 font-medium">Gasto</th>
                  <th className="px-2 py-2 font-medium">Proyecto</th>
                  <th className="px-2 py-2 text-right font-medium">Importe</th>
                  <th className="px-2 py-2 font-medium">Movimiento</th>
                  <th className="px-2 py-2 font-medium">Estatus</th>
                </tr>
              </thead>
              <tbody>
                {visible.map((row) => {
                  const key = rowKey(row);
                  const cancelado = row.estatus === "CANCELADO";
                  return (
                    <tr
                      key={key}
                      className={cn(
                        "border-b border-border/60",
                        cancelado && "text-muted-foreground",
                      )}
                    >
                      <td className="px-2 py-1.5">
                        <input
                          type="checkbox"
                          className="size-4 accent-primary"
                          checked={selected.has(key)}
                          disabled={!isSelectable(row)}
                          onChange={() => toggleRow(row)}
                          aria-label={`Seleccionar gasto ${row.gastoId}`}
                        />
                      </td>
                      <td className="whitespace-nowrap px-2 py-1.5">
                        {row.fechaProceso.slice(0, 16)}
                      </td>
                      <td className="px-2 py-1.5">{row.database}</td>
                      <td className="px-2 py-1.5">{row.proveedor || "—"}</td>
                      <td className="px-2 py-1.5 font-medium">{row.gastoId}</td>
                      <td className="px-2 py-1.5">{row.proyecto || "—"}</td>
                      <td className="whitespace-nowrap px-2 py-1.5 text-right">
                        {formatCurrency(row.importe)}
                      </td>
                      <td className="whitespace-nowrap px-2 py-1.5">
                        {`${row.mov} ${row.movId}`.trim() || "—"}
                      </td>
                      <td
                        className={cn(
                          "px-2 py-1.5 font-medium",
                          row.estatus === "CONCLUIDO" && "text-primary",
                          row.estatus === "SINAFECTAR" &&
                            "text-warning-foreground",
                        )}
                      >
                        {row.estatus}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          )}
        </div>

        <div className="border-t border-border p-4">
          {loadErrors.length > 0 && (
            <p className="mb-2 text-[11px] text-destructive">
              {loadErrors.join(" · ")}
            </p>
          )}
          {actionError && (
            <p className="mb-2 whitespace-pre-line text-xs text-destructive">
              {formatearMensajeError(actionError)}
            </p>
          )}
          {result && (
            <div className="mb-3 space-y-1 rounded-lg border border-primary/20 bg-primary/5 p-3 text-xs">
              <p className="flex items-center gap-1.5 font-medium text-primary">
                <CheckCircle2 className="size-3.5" />
                Limpieza terminada
              </p>
              {result.bases.map((base) => (
                <p key={base.database} className="text-muted-foreground">
                  <span className="font-medium text-foreground">
                    {base.database}
                  </span>
                  : cancelados {base.cancelados}, eliminados {base.eliminados},
                  control {base.controlLimpiado}
                  {base.errores.length > 0 && (
                    <span className="text-destructive">
                      {" "}
                      · {base.errores.join("; ")}
                    </span>
                  )}
                </p>
              ))}
            </div>
          )}

          {confirming ? (
            <div className="rounded-md border border-destructive/30 bg-destructive/5 p-3">
              <p className="text-xs font-medium">
                Se cancelarán {selectedConcluidos} gasto(s) CONCLUIDO y se
                eliminarán {selectedSinafectar} SINAFECTAR. ¿Continuar?
              </p>
              <div className="mt-2 flex gap-2">
                <Button
                  variant="destructive"
                  size="sm"
                  onClick={() => void handleClean()}
                  disabled={running}
                >
                  {running ? (
                    <Loader2 className="size-4 animate-spin" />
                  ) : (
                    <Trash2 className="size-4" />
                  )}
                  {running ? "Limpiando…" : "Sí, limpiar"}
                </Button>
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={() => setConfirming(false)}
                  disabled={running}
                >
                  Cancelar
                </Button>
              </div>
            </div>
          ) : (
            <div className="flex flex-wrap items-center justify-between gap-3">
              <p className="text-xs text-muted-foreground">
                {selectedRows.length} seleccionado(s): {selectedConcluidos}{" "}
                CONCLUIDO, {selectedSinafectar} SINAFECTAR
              </p>
              <Button
                variant="destructive"
                size="sm"
                onClick={() => {
                  setConfirming(true);
                  setResult(null);
                  setActionError(null);
                }}
                disabled={selectedRows.length === 0 || running}
              >
                <Trash2 className="size-4" />
                Limpiar seleccionados
              </Button>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
