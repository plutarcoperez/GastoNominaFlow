import { useState } from "react";
import { CheckCircle2, Loader2, Trash2 } from "lucide-react";

import { Button } from "@/components/ui/button";
import { isTauri, limpiarHistorial } from "@/lib/tauri";
import { formatearMensajeError } from "@/lib/utils";
import type { HistoryCleanupResult } from "@/types";

/**
 * Limpieza del historial de pruebas: cancela los gastos CONCLUIDO generados
 * por la app, elimina los SINAFECTAR y limpia el control GastoNominaXML.
 */
export function HistorySettings() {
  const [confirming, setConfirming] = useState(false);
  const [running, setRunning] = useState(false);
  const [result, setResult] = useState<HistoryCleanupResult | null>(null);
  const [error, setError] = useState<string | null>(null);

  const handleClean = async () => {
    if (!isTauri || running) return;
    setRunning(true);
    setError(null);
    setResult(null);
    try {
      const response = await limpiarHistorial();
      setResult(response);
      setConfirming(false);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setRunning(false);
    }
  };

  return (
    <section>
      <h3 className="mb-3 text-xs font-semibold uppercase tracking-wide text-muted-foreground">
        Historial de pruebas
      </h3>
      <div className="rounded-lg border border-border p-4">
        <p className="text-sm font-medium">Limpiar historial</p>
        <p className="mt-0.5 text-xs text-muted-foreground">
          Revisa los XML procesados <strong>hoy</strong> en todas las bases
          configuradas y, con su ID de Intelisis, cancela los gastos CONCLUIDO,
          elimina los SINAFECTAR y limpia los registros de control de hoy. Los
          de días anteriores no se tocan; los cancelados quedan como historial.
        </p>

        {!confirming ? (
          <Button
            variant="outline"
            size="sm"
            className="mt-3"
            onClick={() => {
              setConfirming(true);
              setError(null);
              setResult(null);
            }}
            disabled={!isTauri || running}
          >
            <Trash2 className="size-4" />
            Limpiar historial
          </Button>
        ) : (
          <div className="mt-3 rounded-md border border-destructive/30 bg-destructive/5 p-3">
            <p className="text-xs font-medium">
              ¿Confirmas la limpieza del historial de hoy en todas las bases
              configuradas?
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
        )}

        {error && (
          <p className="mt-2 whitespace-pre-line text-xs text-destructive">
            {formatearMensajeError(error)}
          </p>
        )}

        {result && (
          <div className="mt-3 space-y-1 text-xs">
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
      </div>
    </section>
  );
}
