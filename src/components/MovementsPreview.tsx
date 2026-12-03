import { useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Database,
  FolderX,
  Loader2,
  RefreshCcw,
  ShieldAlert,
  UserX,
  X,
} from "lucide-react";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { formatCurrency, formatNumber } from "@/lib/format";
import { generateMovements, previewMovements } from "@/lib/tauri";
import { cn } from "@/lib/utils";
import { useNominaStore } from "@/stores/nominaStore";
import { useSettingsStore } from "@/stores/settingsStore";
import type {
  MovementInsertResult,
  MovementPlan,
  MovementStatus,
  ProcessedNomina,
} from "@/types";

interface MovementsPreviewProps {
  open: boolean;
  onClose: () => void;
  items: ProcessedNomina[];
  isSample?: boolean;
}

const statusConfig: Record<
  MovementStatus,
  {
    label: string;
    variant: "success" | "warning" | "danger" | "muted" | "info";
    icon: typeof CheckCircle2;
  }
> = {
  listo: { label: "Listo", variant: "success", icon: CheckCircle2 },
  sin_proveedor: { label: "Sin proveedor", variant: "warning", icon: UserX },
  concepto_faltante: {
    label: "Falta concepto",
    variant: "danger",
    icon: AlertTriangle,
  },
  revisar: { label: "Revisar", variant: "warning", icon: ShieldAlert },
  sin_proyecto: { label: "Sin proyecto", variant: "warning", icon: FolderX },
  sin_configuracion: { label: "Sin config.", variant: "muted", icon: Database },
  ya_procesado: { label: "Ya procesado", variant: "muted", icon: CheckCircle2 },
  error: { label: "Error", variant: "danger", icon: AlertTriangle },
};

function MovementStatusBadge({ estado }: { estado: MovementStatus }) {
  const config = statusConfig[estado];
  const Icon = config.icon;
  return (
    <Badge variant={config.variant} className="gap-1">
      <Icon className="size-3" />
      {config.label}
    </Badge>
  );
}

export function MovementsPreview({
  open,
  onClose,
  items,
  isSample,
}: MovementsPreviewProps) {
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [plans, setPlans] = useState<MovementPlan[]>([]);
  const [selectedUuid, setSelectedUuid] = useState<string | null>(null);
  const [confirming, setConfirming] = useState(false);
  const [inserting, setInserting] = useState(false);
  const [insertResults, setInsertResults] = useState<MovementInsertResult[] | null>(null);
  const [insertError, setInsertError] = useState<string | null>(null);
  const [todoProcesado, setTodoProcesado] = useState(false);
  const generacionMode = useSettingsStore((s) => s.generacionMode);
  const markProcessed = useNominaStore((s) => s.markProcessed);

  // Solo se recalcula al abrir; las validaciones SAT en segundo plano no deben
  // disparar otra simulación.
  useEffect(() => {
    if (!open) return;

    // Los XML ya procesados en Intelisis no entran a la simulación.
    const pendientes = items.filter((item) => !item.providerLookup?.procesado);

    if (isSample || pendientes.length === 0) {
      setPlans([]);
      setError(null);
      setLoading(false);
      setTodoProcesado(!isSample && items.length > 0);
      return;
    }

    let cancelled = false;
    setLoading(true);
    setError(null);
    setSelectedUuid(null);
    setConfirming(false);
    setInserting(false);
    setInsertResults(null);
    setInsertError(null);
    setTodoProcesado(false);

    previewMovements(
      pendientes.map((item) => ({
        uuid: item.nomina.uuid,
        rutaXml: item.nomina.rutaXml,
      })),
    )
      .then((result) => {
        if (!cancelled) {
          // Refuerzo: si el backend devuelve alguno ya procesado, no se muestra.
          setPlans(result.filter((plan) => plan.estado !== "ya_procesado"));
        }
      })
      .catch((err) => {
        if (!cancelled) {
          setError(err instanceof Error ? err.message : String(err));
        }
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });

    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const handler = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, [open, onClose]);

  const counts = useMemo(() => {
    return plans.reduce(
      (acc, plan) => {
        acc[plan.estado] += 1;
        return acc;
      },
      {
        listo: 0,
        sin_proveedor: 0,
        concepto_faltante: 0,
        revisar: 0,
        sin_proyecto: 0,
        sin_configuracion: 0,
        ya_procesado: 0,
        error: 0,
      } as Record<MovementStatus, number>,
    );
  }, [plans]);

  const selected = plans.find((plan) => plan.uuid === selectedUuid) ?? null;
  const listos = plans.filter((plan) => plan.estado === "listo");
  const totalMovimientos = listos.reduce(
    (sum, plan) => sum + plan.movimientos.length,
    0,
  );

  const runInsert = async (commit: boolean) => {
    setInserting(true);
    setInsertError(null);
    setInsertResults(null);

    try {
      const result = await generateMovements(
        listos.map((plan) => ({ uuid: plan.uuid, rutaXml: plan.rutaXml })),
        commit,
      );
      setInsertResults(result);
      setConfirming(false);

      if (commit) {
        const insertados = result
          .filter((row) => row.estado === "insertado")
          .map((row) => row.uuid);
        if (insertados.length > 0) {
          markProcessed(insertados);
          setPlans((prev) =>
            prev.filter((plan) => !insertados.includes(plan.uuid)),
          );
          setSelectedUuid((actual) =>
            actual && insertados.includes(actual) ? null : actual,
          );
        }
      }
    } catch (err) {
      setInsertError(err instanceof Error ? err.message : String(err));
    } finally {
      setInserting(false);
    }
  };

  if (!open) return null;

  return (
    <div className="fixed inset-0 z-[60] flex items-center justify-center p-4">
      <div
        className="animate-fade-in absolute inset-0 bg-black/50 backdrop-blur-sm"
        onClick={onClose}
      />
      <div className="animate-slide-in relative flex h-[90vh] w-full max-w-7xl flex-col overflow-hidden rounded-xl border border-border bg-surface shadow-2xl">
        <div className="flex items-start justify-between gap-4 border-b border-border p-5">
          <div>
            <p className="text-sm font-semibold">Simulación de movimientos</p>
            <p className="mt-0.5 text-xs text-muted-foreground">
              Cálculo de lo que se insertaría en Intelisis. No se escribe nada en
              la base de datos.
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-md p-1 text-muted-foreground transition-colors hover:bg-accent"
            aria-label="Cerrar"
          >
            <X className="size-5" />
          </button>
        </div>

        <div className="min-h-0 flex-1 overflow-y-auto p-5">
          {isSample ? (
            <div className="rounded-lg border border-border bg-muted/30 p-6 text-center text-sm text-muted-foreground">
              Los datos de ejemplo no se conectan a SQL Server. Procesa una carpeta
              real para simular los movimientos.
            </div>
          ) : loading ? (
            <div className="flex items-center justify-center gap-2 py-16 text-sm text-muted-foreground">
              <Loader2 className="size-4 animate-spin" />
              Calculando proveedores, proyectos e importes…
            </div>
          ) : error ? (
            <div className="flex items-start gap-3 rounded-lg border border-destructive/30 bg-destructive/10 p-4 text-sm text-destructive">
              <AlertTriangle className="mt-0.5 size-4 shrink-0" />
              <div>
                <p className="font-medium">No se pudo simular</p>
                <p className="mt-0.5 whitespace-pre-line">{error}</p>
              </div>
            </div>
          ) : todoProcesado ? (
            <div className="rounded-lg border border-border bg-muted/30 p-6 text-center text-sm text-muted-foreground">
              Todas las nóminas de esta carpeta ya están procesadas en Intelisis.
              No hay nada pendiente por simular.
            </div>
          ) : plans.length === 0 ? (
            <div className="rounded-lg border border-border bg-muted/30 p-6 text-center text-sm text-muted-foreground">
              No hay nóminas pendientes por simular.
            </div>
          ) : (
            <div className="flex flex-col gap-5">
              <div className="flex flex-wrap items-center gap-2 text-xs">
                <Badge variant="success">{counts.listo} listos</Badge>
                {counts.sin_proveedor > 0 && (
                  <Badge variant="warning">
                    {counts.sin_proveedor} sin proveedor
                  </Badge>
                )}
                {counts.concepto_faltante > 0 && (
                  <Badge variant="danger">
                    {counts.concepto_faltante} con concepto faltante
                  </Badge>
                )}
                {counts.revisar > 0 && (
                  <Badge variant="warning">{counts.revisar} por revisar</Badge>
                )}
                {counts.sin_proyecto > 0 && (
                  <Badge variant="warning">
                    {counts.sin_proyecto} sin proyecto
                  </Badge>
                )}
                {counts.ya_procesado > 0 && (
                  <Badge variant="muted">
                    {counts.ya_procesado} ya procesados
                  </Badge>
                )}
                {counts.sin_configuracion > 0 && (
                  <Badge variant="muted">
                    {counts.sin_configuracion} sin configuración
                  </Badge>
                )}
                {counts.error > 0 && (
                  <Badge variant="danger">{counts.error} con error</Badge>
                )}
              </div>

              <div className="overflow-x-auto rounded-lg border border-border">
                <table className="w-full text-left text-xs">
                  <thead className="bg-muted/40 text-muted-foreground">
                    <tr>
                      <th className="px-3 py-2 font-medium">Empleado</th>
                      <th className="px-3 py-2 font-medium">RFC</th>
                      <th className="px-3 py-2 font-medium">Base</th>
                      <th className="px-3 py-2 font-medium">Estado</th>
                      <th className="px-3 py-2 font-medium">Proveedor</th>
                      <th className="px-3 py-2 font-medium">Personal</th>
                      <th className="px-3 py-2 font-medium">Proyecto(s)</th>
                      <th className="px-3 py-2 text-right font-medium">Importe</th>
                    </tr>
                  </thead>
                  <tbody>
                    {plans.map((plan) => {
                      const importe = plan.movimientos.reduce(
                        (sum, mov) => sum + mov.importe,
                        0,
                      );
                      return (
                        <tr
                          key={`${plan.uuid}-${plan.rfc}`}
                          onClick={() => setSelectedUuid(plan.uuid)}
                          className={cn(
                            "cursor-pointer border-t border-border/60 transition-colors hover:bg-accent/50",
                            selectedUuid === plan.uuid && "bg-accent/60",
                          )}
                        >
                          <td className="px-3 py-2">
                            <p className="font-medium">{plan.empleado || "—"}</p>
                            <p className="text-[11px] text-muted-foreground">
                              {plan.archivo}
                            </p>
                          </td>
                          <td className="px-3 py-2 font-mono">{plan.rfc || "—"}</td>
                          <td className="px-3 py-2">{plan.databaseName ?? "—"}</td>
                          <td className="px-3 py-2">
                            <MovementStatusBadge estado={plan.estado} />
                          </td>
                          <td className="px-3 py-2">
                            {plan.proveedor ? (
                              <span className="font-mono">
                                {plan.proveedor.clave}
                                {plan.proveedor.nuevo && (
                                  <Badge variant="info" className="ml-1">
                                    nueva
                                  </Badge>
                                )}
                              </span>
                            ) : (
                              "—"
                            )}
                          </td>
                          <td className="px-3 py-2">
                            {plan.personal ? (
                              plan.personal.nuevo ? (
                                <Badge variant="info">se agrega</Badge>
                              ) : (
                                <Badge variant="muted">ya existe</Badge>
                              )
                            ) : (
                              "—"
                            )}
                          </td>
                          <td className="px-3 py-2">
                            {plan.movimientos.length === 0
                              ? "—"
                              : plan.movimientos
                                  .map(
                                    (mov) =>
                                      `${mov.proyecto} (${formatNumber(mov.porcentaje)}%)`,
                                  )
                                  .join(", ")}
                          </td>
                          <td className="px-3 py-2 text-right font-mono">
                            {plan.movimientos.length > 0
                              ? formatCurrency(importe)
                              : "—"}
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>

              {selected && <MovementDetail plan={selected} />}
            </div>
          )}
        </div>

        {insertResults && (
          <div className="max-h-48 overflow-y-auto border-t border-border bg-muted/20 p-4">
            <p className="text-sm font-medium">Resultado de la inserción</p>
            <ul className="mt-2 space-y-1.5 text-xs">
              {insertResults.map((result) => (
                <li
                  key={result.uuid}
                  className="flex flex-wrap items-center gap-2"
                >
                  <Badge
                    variant={
                      result.estado === "insertado"
                        ? "success"
                        : result.estado === "simulado"
                          ? "info"
                          : result.estado === "error"
                            ? "danger"
                            : "muted"
                    }
                  >
                    {result.estado}
                  </Badge>
                  <span className="font-medium">{result.empleado || "—"}</span>
                  <span className="font-mono text-muted-foreground">
                    {result.rfc}
                  </span>
                  {result.gastoIds.length > 0 && (
                    <span>Gasto: {result.gastoIds.join(", ")}</span>
                  )}
                  {result.personalCreado && <span>· Personal creado</span>}
                  {result.conceptosCreados.length > 0 && (
                    <span>· Conceptos: {result.conceptosCreados.join(", ")}</span>
                  )}
                  {result.estado === "insertado" && (
                    <span>
                      {result.afectado ? "· Afectado" : "· Sin afectar"}
                    </span>
                  )}
                  {result.mensaje && (
                    <span className="text-muted-foreground">{result.mensaje}</span>
                  )}
                </li>
              ))}
            </ul>
          </div>
        )}

        <div className="border-t border-border p-4">
          {confirming && (
            <div className="mb-3 rounded-lg border border-warning/40 bg-warning/10 p-3 text-xs">
              <p className="font-medium text-warning-foreground dark:text-warning">
                Se insertarán {totalMovimientos} movimiento(s) de {listos.length} XML
                en Intelisis.
              </p>
              <p className="mt-1 text-muted-foreground">
                Esta acción escribe en la base de datos. Solo se procesan los XML
                listos (proveedor en Prov y con proyecto).
              </p>
              <div className="mt-2 flex flex-wrap gap-2">
                <Button
                  size="sm"
                  onClick={() => void runInsert(true)}
                  disabled={inserting}
                >
                  {inserting ? (
                    <Loader2 className="size-4 animate-spin" />
                  ) : (
                    <CheckCircle2 className="size-4" />
                  )}
                  Confirmar inserción
                </Button>
                <Button
                  size="sm"
                  variant="outline"
                  onClick={() => setConfirming(false)}
                  disabled={inserting}
                >
                  Cancelar
                </Button>
              </div>
            </div>
          )}

          {insertError && (
            <p className="mb-2 text-xs text-destructive">{insertError}</p>
          )}

          <div className="flex flex-wrap items-center justify-between gap-3">
            <p className="text-[11px] text-muted-foreground">
              {generacionMode === "real"
                ? "Modo real: revisa el plan antes de insertar. Solo se procesan los XML listos."
                : "Modo simulación: no se escribe en Intelisis. Actívalo en Configuración."}
            </p>
            <div className="flex flex-wrap items-center gap-2">
              {generacionMode === "real" && !confirming && (
                <>
                  <Button
                    variant="outline"
                    size="sm"
                    onClick={() => void runInsert(false)}
                    disabled={inserting || totalMovimientos === 0}
                  >
                    {inserting ? (
                      <Loader2 className="size-4 animate-spin" />
                    ) : (
                      <ShieldAlert className="size-4" />
                    )}
                    Probar sin guardar
                  </Button>
                  <Button
                    size="sm"
                    onClick={() => setConfirming(true)}
                    disabled={inserting || totalMovimientos === 0}
                  >
                    <CheckCircle2 className="size-4" />
                    Insertar en Intelisis
                  </Button>
                </>
              )}
              <Button variant="outline" onClick={onClose} disabled={inserting}>
                <RefreshCcw className="size-4" />
                Cerrar
              </Button>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}

function MovementDetail({ plan }: { plan: MovementPlan }) {
  return (
    <div className="flex flex-col gap-4 rounded-lg border border-border p-4">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <p className="text-sm font-semibold">{plan.empleado}</p>
          <p className="text-xs text-muted-foreground">
            {plan.rfc} · {plan.databaseName ?? "sin base"} · {plan.archivo}
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <MovementStatusBadge estado={plan.estado} />
          {plan.esFiniquito && <Badge variant="warning">Finiquito</Badge>}
        </div>
      </div>

      {plan.mensaje && (
        <p className="text-xs text-muted-foreground">{plan.mensaje}</p>
      )}
      {plan.avisos.length > 0 && (
        <ul className="space-y-1">
          {plan.avisos.map((aviso) => (
            <li key={aviso} className="text-xs text-warning-foreground dark:text-warning">
              • {aviso}
            </li>
          ))}
        </ul>
      )}

      {plan.conceptosFaltantes.length > 0 && (
        <div className="rounded-md border border-destructive/30 bg-destructive/10 p-3 text-xs text-destructive">
          <p className="font-medium">
            Faltan conceptos en Concepto (Modulo='GAS'):
          </p>
          <ul className="mt-1 list-inside list-disc">
            {plan.conceptosFaltantes.map((concepto) => (
              <li key={concepto}>{concepto}</li>
            ))}
          </ul>
        </div>
      )}

      <div className="grid gap-4 lg:grid-cols-2">
        {plan.proveedor && (
          <div className="rounded-md border border-border/70 p-3">
            <p className="mb-2 text-xs font-semibold uppercase tracking-wide text-muted-foreground">
              Proveedor {plan.proveedor.nuevo ? "(nuevo)" : "(existente)"}
            </p>
            <dl className="grid grid-cols-2 gap-x-3 gap-y-1 text-xs">
              <Field label="Clave" value={plan.proveedor.clave} mono />
              <Field label="Nombre" value={plan.proveedor.nombre} />
              <Field label="Nombre corto" value={plan.proveedor.nombreCorto} />
              <Field label="RFC" value={plan.proveedor.rfc} mono />
              <Field label="CURP" value={plan.proveedor.curp} mono />
              <Field label="Tipo actual" value={plan.proveedor.tipoActual} />
              <Field label="Proyecto" value={plan.proveedor.proyecto} />
            </dl>
          </div>
        )}

        {plan.personal && (
          <div className="rounded-md border border-border/70 p-3">
            <p className="mb-2 text-xs font-semibold uppercase tracking-wide text-muted-foreground">
              Personal {plan.personal.nuevo ? "(nuevo)" : "(existente)"}
            </p>
            <dl className="grid grid-cols-2 gap-x-3 gap-y-1 text-xs">
              <Field label="Clave" value={plan.personal.clave} mono />
              <Field label="Nombre" value={plan.personal.nombre} />
              <Field label="Paterno" value={plan.personal.apellidoPaterno} />
              <Field label="Materno" value={plan.personal.apellidoMaterno} />
              <Field label="CURP" value={plan.personal.registro} mono />
              <Field label="RFC" value={plan.personal.registro2} mono />
              <Field label="NSS" value={plan.personal.registro3} mono />
              <Field label="Nacimiento" value={plan.personal.fechaNacimiento} />
              <Field label="Lugar" value={plan.personal.lugarNacimiento} />
              <Field label="Sexo" value={plan.personal.sexo} />
              <Field label="C.P." value={plan.personal.codigoPostal} />
              <Field label="SDI" value={
                plan.personal.sdi != null
                  ? formatCurrency(plan.personal.sdi)
                  : null
              } />
            </dl>
          </div>
        )}
      </div>

      {plan.movimientos.map((mov) => (
        <div key={mov.proyecto} className="rounded-md border border-border/70 p-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <p className="text-xs font-semibold uppercase tracking-wide text-muted-foreground">
              Movimiento · {mov.proyecto}
            </p>
            <p className="text-xs">
              {formatNumber(mov.porcentaje)}% ·{" "}
              <span className="font-mono">{formatCurrency(mov.importe)}</span>
            </p>
          </div>
          <dl className="mt-2 grid grid-cols-2 gap-x-3 gap-y-1 text-xs lg:grid-cols-4">
            <Field label="Empresa" value={mov.empresa} />
            <Field label="Mov" value={mov.mov} />
            <Field label="Usuario" value={mov.usuario} />
            <Field label="Estatus" value={mov.estatus} />
            <Field label="Acreedor" value={mov.acreedor} mono />
            <Field label="ContUso" value={mov.contUso} mono />
            <Field label="Clase" value={mov.clase} />
            <Field label="Subclase" value={mov.subclase} />
          </dl>
          <p className="mt-2 text-xs">
            <span className="text-muted-foreground">Observaciones: </span>
            {mov.observaciones}
          </p>

          <div className="mt-3 overflow-x-auto rounded border border-border/60">
            <table className="w-full text-left text-[11px]">
              <thead className="bg-muted/40 text-muted-foreground">
                <tr>
                  <th className="px-2 py-1 font-medium">Renglón</th>
                  <th className="px-2 py-1 font-medium">Concepto</th>
                  <th className="px-2 py-1 font-medium">Tipo</th>
                  <th className="px-2 py-1 font-medium">Origen</th>
                  <th className="px-2 py-1 font-medium">En Concepto</th>
                  <th className="px-2 py-1 text-right font-medium">Precio</th>
                </tr>
              </thead>
              <tbody>
                {mov.renglones.map((renglon) => (
                  <tr key={renglon.renglon} className="border-t border-border/50">
                    <td className="px-2 py-1 font-mono">{renglon.renglon}</td>
                    <td className="px-2 py-1">{renglon.concepto}</td>
                    <td className="px-2 py-1">{renglon.tipo}</td>
                    <td className="px-2 py-1">{renglon.origen}</td>
                    <td className="px-2 py-1">
                      {renglon.conceptoExiste ? (
                        <Badge variant="muted">sí</Badge>
                      ) : (
                        <Badge variant="info">se agrega</Badge>
                      )}
                    </td>
                    <td className="px-2 py-1 text-right font-mono">
                      {formatCurrency(renglon.precio)}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      ))}
    </div>
  );
}

function Field({
  label,
  value,
  mono,
}: {
  label: string;
  value: string | null | undefined;
  mono?: boolean;
}) {
  return (
    <div className="min-w-0">
      <dt className="text-[10px] uppercase tracking-wide text-muted-foreground">
        {label}
      </dt>
      <dd className={cn("truncate", mono && "font-mono")}>{value || "—"}</dd>
    </div>
  );
}
