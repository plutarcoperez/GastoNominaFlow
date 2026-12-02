import { useEffect, useState } from "react";
import { AlertTriangle, FilePlus2, FolderOpen, RefreshCcw } from "lucide-react";

import { AboutDialog } from "@/components/AboutDialog";
import { Dashboard } from "@/components/Dashboard";
import { DropZone } from "@/components/DropZone";
import { ErrorBoundary } from "@/components/ErrorBoundary";
import { FilterBar } from "@/components/FilterBar";
import { Header } from "@/components/Header";
import { MovementsPreview } from "@/components/MovementsPreview";
import { NominaDetailModal } from "@/components/NominaDetailModal";
import { ResultsTable } from "@/components/ResultsTable";
import { Settings } from "@/components/Settings";
import { UpdateBanner } from "@/components/UpdateBanner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { useFilters } from "@/hooks/useFilters";
import { useNominaProcessing } from "@/hooks/useNominaProcessing";
import { useTheme } from "@/hooks/useTheme";
import { formatDuration } from "@/lib/format";
import { getAppConfig, isTauri, openFile, revealPath } from "@/lib/tauri";
import { formatearMensajeError } from "@/lib/utils";
import { useNominaStore } from "@/stores/nominaStore";
import { SAT_MODE_KEY, useSettingsStore } from "@/stores/settingsStore";
import type { FolderPreview, ProcessedNomina } from "@/types";

function plural(count: number, singular: string, pluralForm: string): string {
  return count === 1 ? `${count} ${singular}` : `${count} ${pluralForm}`;
}

/** Resumen legible del contenido de una carpeta (recursivo). */
function buildPreviewLabel(preview: FolderPreview): string {
  const xml = plural(preview.xmlCount, "XML", "XMLs");
  const carpetas = plural(preview.subfolderCount, "subcarpeta", "subcarpetas");
  return `Se encontraron ${xml} en ${carpetas}.`;
}

export function App() {
  useTheme();

  const [settingsOpen, setSettingsOpen] = useState(false);
  const [aboutOpen, setAboutOpen] = useState(false);
  const [previewOpen, setPreviewOpen] = useState(false);
  const [selected, setSelected] = useState<ProcessedNomina | null>(null);

  const status = useNominaStore((s) => s.status);
  const items = useNominaStore((s) => s.items);
  const errors = useNominaStore((s) => s.errors);
  const progress = useNominaStore((s) => s.progress);
  const durationMs = useNominaStore((s) => s.durationMs);
  const folder = useNominaStore((s) => s.folder);
  const isSample = useNominaStore((s) => s.isSample);
  const errorMessage = useNominaStore((s) => s.errorMessage);
  const preview = useNominaStore((s) => s.preview);
  const reset = useNominaStore((s) => s.reset);

  const { process, selectAndProcess, loadSample } = useNominaProcessing();
  const filters = useFilters(items);

  const setSatMode = useSettingsStore((s) => s.setSatMode);
  const setDefaultFolder = useSettingsStore((s) => s.setDefaultFolder);
  const defaultFolder = useSettingsStore((s) => s.defaultFolder);

  // Siembra la configuración inicial desde el backend (.env) al iniciar.
  useEffect(() => {
    if (!isTauri) return;
    getAppConfig()
      .then((config) => {
        // El .env solo siembra el modo la primera vez. Si el usuario ya eligió
        // un modo, se respeta lo guardado en localStorage.
        if (config.satMode && !localStorage.getItem(SAT_MODE_KEY)) {
          setSatMode(config.satMode);
        }
        if (
          !localStorage.getItem("gastomina-default-folder") &&
          config.defaultFolder
        ) {
          setDefaultFolder(config.defaultFolder);
        }
      })
      .catch(() => {
        /* el backend puede no estar disponible en modo web */
      });
  }, [setSatMode, setDefaultFolder]);

  const handleReveal = (path: string) => {
    if (isTauri) void revealPath(path);
  };

  const handleOpenFile = (path: string) => {
    if (isTauri) void openFile(path);
  };

  const progressPercent =
    progress.total > 0 ? (progress.current / progress.total) * 100 : 0;

  const previewLabel = preview ? buildPreviewLabel(preview) : undefined;

  const showResults = status === "done" && items.length > 0;
  const pendientesSat = items.filter((item) => item.sat.status === "pendiente").length;
  const procesados = items.filter((item) => item.providerLookup?.procesado).length;

  return (
    <div className="flex h-full flex-col">
      <Header
        onOpenSettings={() => setSettingsOpen(true)}
        onOpenAbout={() => setAboutOpen(true)}
      />

      <main className="flex-1 overflow-y-auto">
        <div className="mx-auto flex max-w-[1600px] flex-col gap-6 p-6">
          {status === "idle" || status === "processing" ? (
            <DropZone
              onProcess={process}
              onSelectFolder={selectAndProcess}
              onLoadSample={loadSample}
              processing={status === "processing"}
              progressLabel={progress.file}
              progressPercent={progressPercent}
              previewLabel={previewLabel}
              defaultFolder={defaultFolder}
            />
          ) : (
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex items-center gap-3">
                <div className="flex size-9 items-center justify-center rounded-lg bg-primary/10 text-primary">
                  <FolderOpen className="size-5" />
                </div>
                <div className="min-w-0">
                  <p className="truncate text-sm font-medium">
                    {isSample ? "Datos de ejemplo" : folder}
                  </p>
                  <p className="text-xs text-muted-foreground">
                    {items.length} nóminas procesadas
                    {durationMs != null && ` · ${formatDuration(durationMs)}`}
                    {procesados > 0 && ` · ${procesados} en Intelisis`}
                    {pendientesSat > 0 && ` · ${pendientesSat} validando SAT…`}
                  </p>
                </div>
              </div>
              <div className="flex items-center gap-2">
                <Button
                  variant="default"
                  onClick={() => setPreviewOpen(true)}
                  title="Calcula los movimientos sin insertarlos en Intelisis"
                >
                  <FilePlus2 className="size-4" />
                  Simular movimientos
                  <Badge variant="muted" className="ml-0.5">
                    Sin insertar
                  </Badge>
                </Button>
                <Button variant="outline" onClick={reset}>
                  <RefreshCcw className="size-4" />
                  Nuevo análisis
                </Button>
              </div>
            </div>
          )}

          {status === "error" && errorMessage && (
            <div className="flex items-start gap-3 rounded-xl border border-destructive/30 bg-destructive/10 p-4 text-sm text-destructive">
              <AlertTriangle className="mt-0.5 size-4 shrink-0" />
              <div>
                <p className="font-medium">No se pudo procesar la carpeta</p>
                <p className="mt-0.5 whitespace-pre-line opacity-90">
                  {formatearMensajeError(errorMessage)}
                </p>
              </div>
            </div>
          )}

          {showResults && (
            <>
              <Dashboard items={items} />

              <div className="rounded-xl border border-primary/20 bg-primary/5 px-4 py-3 text-xs text-muted-foreground">
                La lectura y validación de nómina están listas. Puedes{" "}
                <strong>simular los movimientos</strong> de Gasto Nómina para
                revisar proveedor, personal, proyectos e importes; todavía no se
                inserta nada en Intelisis.
              </div>

              <div className="flex flex-col gap-4">
                <div className="min-w-[280px]">
                  <FilterBar
                    search={filters.search}
                    onSearch={filters.setSearch}
                    statuses={filters.statuses}
                    onToggleStatus={filters.toggleStatus}
                    satFilter={filters.satFilter}
                    onSatFilter={filters.setSatFilter}
                    tipoNomina={filters.tipoNomina}
                    onTipoNomina={filters.setTipoNomina}
                    onClear={filters.clearFilters}
                    resultCount={filters.filtered.length}
                  />
                </div>
                <ResultsTable
                  items={filters.filtered}
                  sortKey={filters.sortKey}
                  sortDir={filters.sortDir}
                  onSort={filters.toggleSort}
                  onSelect={setSelected}
                  onReveal={handleReveal}
                  onOpenFile={handleOpenFile}
                  isSample={isSample}
                />
              </div>
            </>
          )}

          {status === "done" && errors.length > 0 && (
            <div className="rounded-xl border border-warning/30 bg-warning/10 p-4">
              <div className="flex items-center gap-2 text-sm font-medium text-warning-foreground dark:text-warning">
                <AlertTriangle className="size-4" />
                {errors.length} archivo(s) no pudieron leerse
              </div>
              <ul className="mt-3 space-y-1">
                {errors.map((err) => (
                  <li key={err.file} className="flex items-center gap-2 text-xs">
                    <Badge variant="muted">{err.file}</Badge>
                    <span className="whitespace-pre-line text-muted-foreground">
                      {formatearMensajeError(err.message)}
                    </span>
                  </li>
                ))}
              </ul>
            </div>
          )}

          {status === "done" && items.length === 0 && errors.length === 0 && (
            <div className="rounded-xl border border-border bg-surface p-8 text-center text-sm text-muted-foreground">
              No se encontraron archivos XML en la carpeta seleccionada.
            </div>
          )}
        </div>
      </main>

      <NominaDetailModal
        item={selected}
        onClose={() => setSelected(null)}
        isSample={isSample}
      />
      <MovementsPreview
        open={previewOpen}
        onClose={() => setPreviewOpen(false)}
        items={items}
        isSample={isSample}
      />
      <AboutDialog open={aboutOpen} onClose={() => setAboutOpen(false)} />
      <Settings open={settingsOpen} onClose={() => setSettingsOpen(false)} />
      <UpdateBanner />
    </div>
  );
}

/** Envuelve la app con el ErrorBoundary. */
export function AppRoot() {
  return (
    <ErrorBoundary>
      <App />
    </ErrorBoundary>
  );
}
