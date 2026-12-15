import { useState } from "react";
import { History } from "lucide-react";

import { HistoryDialog } from "@/components/HistoryDialog";
import { Button } from "@/components/ui/button";
import { isTauri } from "@/lib/tauri";

/**
 * Acceso al historial de pruebas: el modal permite filtrar y seleccionar qué
 * cancelar (CONCLUIDO) o eliminar (SINAFECTAR).
 */
export function HistorySettings() {
  const [open, setOpen] = useState(false);

  return (
    <section>
      <h3 className="mb-3 text-xs font-semibold uppercase tracking-wide text-muted-foreground">
        Historial
      </h3>
      <div className="rounded-lg border border-border p-4">
        <p className="text-sm font-medium">Limpiar historial</p>
        <p className="mt-0.5 text-xs text-muted-foreground">
          Consulta los gastos generados por la app, filtra por fecha y
          selecciona cuáles cancelar (CONCLUIDO) o eliminar (SINAFECTAR). El
          control del XML se quita solo si ya no le quedan gastos pendientes.
        </p>
        <Button
          variant="outline"
          size="sm"
          className="mt-3"
          onClick={() => setOpen(true)}
          disabled={!isTauri}
        >
          <History className="size-4" />
          Limpiar historial
        </Button>
      </div>
      <HistoryDialog open={open} onClose={() => setOpen(false)} />
    </section>
  );
}
