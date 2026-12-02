import { useEffect, useState } from "react";
import {
  FileSpreadsheet,
  FolderCheck,
  FolderOpen,
  Loader2,
  UploadCloud,
} from "lucide-react";

import { Button } from "@/components/ui/button";
import { isTauri, onDragDropEvent } from "@/lib/tauri";
import { cn } from "@/lib/utils";

interface DropZoneProps {
  onProcess: (folder: string) => void;
  onSelectFolder: () => void;
  onLoadSample: () => void;
  processing: boolean;
  progressLabel?: string;
  progressPercent?: number;
  /** Resumen recursivo de la carpeta (XMLs y subcarpetas). */
  previewLabel?: string;
  /** Carpeta sugerida para ejecutar de nuevo sin buscarla. */
  defaultFolder?: string | null;
}

export function DropZone({
  onProcess,
  onSelectFolder,
  onLoadSample,
  processing,
  progressLabel,
  progressPercent = 0,
  previewLabel,
  defaultFolder,
}: DropZoneProps) {
  const [dragging, setDragging] = useState(false);

  useEffect(() => {
    if (!isTauri) return;
    let unlisten: (() => void) | undefined;
    onDragDropEvent((info) => {
      if (info.type === "enter" || info.type === "over") {
        setDragging(true);
      } else if (info.type === "leave") {
        setDragging(false);
      } else if (info.type === "drop") {
        setDragging(false);
        const folder = info.paths[0];
        if (folder) onProcess(folder);
      }
    }).then((fn) => {
      unlisten = fn;
    });
    return () => unlisten?.();
  }, [onProcess]);

  return (
    <div
      className={cn(
        "relative flex flex-col items-center justify-center rounded-2xl border-2 border-dashed px-6 py-12 text-center transition-all duration-300",
        dragging
          ? "scale-[1.01] border-primary bg-primary/5"
          : "border-border bg-surface/50 hover:border-primary/50",
      )}
    >
      <div
        className={cn(
          "mb-4 flex size-16 items-center justify-center rounded-2xl transition-colors duration-300",
          dragging ? "bg-primary/15 text-primary" : "bg-muted text-muted-foreground",
        )}
      >
        {processing ? (
          <Loader2 className="size-8 animate-spin" />
        ) : dragging ? (
          <FolderOpen className="size-8" />
        ) : (
          <UploadCloud className="size-8" />
        )}
      </div>

      {processing ? (
        <>
          <h2 className="text-lg font-semibold">Escaneando carpeta…</h2>
          <p className="mt-1 max-w-md text-sm text-muted-foreground">
            {progressLabel ?? "Leyendo XML de nómina"}
          </p>
          <div className="mt-5 h-2 w-full max-w-md overflow-hidden rounded-full bg-muted">
            <div
              className="h-full rounded-full bg-primary transition-all duration-300"
              style={{ width: `${Math.max(progressPercent, 4)}%` }}
            />
          </div>
          <p className="mt-2 text-xs text-muted-foreground">
            {Math.round(progressPercent)}%
          </p>
          {previewLabel && (
            <p className="mt-4 max-w-md rounded-md border border-border bg-muted/60 px-3 py-2 text-sm font-medium text-foreground">
              {previewLabel}
            </p>
          )}
        </>
      ) : (
        <>
          <h2 className="text-lg font-semibold">
            Arrastra una carpeta con XML de nómina aquí
          </h2>
          <p className="mt-1 max-w-lg text-sm text-muted-foreground">
            Se leerán los archivos <span className="font-medium text-foreground">.xml</span>{" "}
            (CFDI 4.0 con complemento{" "}
            <span className="font-medium text-foreground">Nómina 1.2</span>) de la
            carpeta y <span className="font-medium text-foreground">todas sus subcarpetas</span>.
          </p>

          <div className="mt-6 flex flex-wrap items-center justify-center gap-3">
            <Button onClick={onSelectFolder}>
              <FolderOpen className="size-4" />
              Seleccionar carpeta
            </Button>
            <Button variant="outline" onClick={onLoadSample}>
              <FileSpreadsheet className="size-4" />
              Ver datos de ejemplo
            </Button>
          </div>

          {defaultFolder && (
            <div className="mt-5 flex max-w-lg flex-col items-center gap-2">
              <Button
                variant="secondary"
                size="sm"
                onClick={() => onProcess(defaultFolder)}
                title={defaultFolder}
              >
                <FolderCheck className="size-4" />
                Analizar carpeta por defecto
              </Button>
              <p className="max-w-md truncate text-xs text-muted-foreground">
                {defaultFolder}
              </p>
            </div>
          )}

          {!isTauri && (
            <p className="mt-4 max-w-md text-xs text-warning-foreground dark:text-warning">
              Estás ejecutando la interfaz en el navegador. La lectura real de
              carpetas solo funciona en la app de escritorio.
            </p>
          )}
        </>
      )}

      {/* Marca de agua discreta de ATK (propietario del desarrollo). */}
      <img
        src="/atk-logo.png"
        alt=""
        aria-hidden="true"
        className="pointer-events-none absolute bottom-4 right-6 h-8 w-auto select-none opacity-[0.05] invert dark:opacity-[0.08] dark:invert-0"
      />
    </div>
  );
}
