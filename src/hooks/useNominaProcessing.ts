import { useCallback, useEffect } from "react";

import {
  getFolderPreview,
  isTauri,
  lookupProviders,
  onNominaValidationUpdate,
  onProcessProgress,
  pickFolder,
  processFolder,
} from "@/lib/tauri";
import { useNominaStore } from "@/stores/nominaStore";
import { useSettingsStore } from "@/stores/settingsStore";
import type { ProviderLookupResult } from "@/types";

/** Orquesta el flujo drag & drop -> parseo -> tabla. */
export function useNominaProcessing() {
  const satMode = useSettingsStore((s) => s.satMode);
  const setProcessing = useNominaStore((s) => s.setProcessing);
  const setPreview = useNominaStore((s) => s.setPreview);
  const setProgress = useNominaStore((s) => s.setProgress);
  const setResult = useNominaStore((s) => s.setResult);
  const updateSat = useNominaStore((s) => s.updateSat);
  const setProviderLookups = useNominaStore((s) => s.setProviderLookups);
  const setError = useNominaStore((s) => s.setError);
  const loadSample = useNominaStore((s) => s.loadSample);

  useEffect(() => {
    if (!isTauri) return;
    let unlisten: (() => void) | undefined;
    onProcessProgress(setProgress).then((fn) => {
      unlisten = fn;
    });
    return () => unlisten?.();
  }, [setProgress]);

  useEffect(() => {
    if (!isTauri) return;
    let unlisten: (() => void) | undefined;
    onNominaValidationUpdate(updateSat).then((fn) => {
      unlisten = fn;
    });
    return () => unlisten?.();
  }, [updateSat]);

  const process = useCallback(
    async (folder: string) => {
      if (!isTauri) {
        setError(
          "La lectura de carpetas requiere la aplicación de escritorio. Usa «Ver datos de ejemplo» para explorar la interfaz.",
        );
        return;
      }
      setProcessing(folder, satMode);
      try {
        // Resumen recursivo mostrado mientras se procesa.
        const preview = await getFolderPreview(folder).catch(() => null);
        if (preview) setPreview(preview);
        const result = await processFolder(folder, satMode);
        setResult(result);

        // La verificación en Prov se hace después de mostrar la tabla, para
        // no retrasar la lectura de los XML.
        const queries = result.items.map((item) => ({
          uuid: item.nomina.uuid,
          rutaXml: item.nomina.rutaXml,
          rfcEmisor: item.nomina.emisor.rfc,
          rfcReceptor: item.nomina.receptor.rfc,
        }));

        if (queries.length > 0) {
          try {
            const lookups = await lookupProviders(queries);
            setProviderLookups(lookups);
          } catch (error) {
            const mensaje =
              error instanceof Error ? error.message : String(error);
            const errores: ProviderLookupResult[] = queries.map((query) => ({
              uuid: query.uuid,
              rutaXml: query.rutaXml,
              estado: "error",
              proveedor: null,
              rfcProveedor: null,
              nombreProveedor: null,
              proyecto: null,
              sinProyecto: false,
              procesado: false,
              conceptosFaltantes: [],
              databaseName: null,
              mensaje,
            }));
            setProviderLookups(errores);
          }
        }
      } catch (error) {
        setError(error instanceof Error ? error.message : String(error));
      }
    },
    [
      satMode,
      setProcessing,
      setPreview,
      setResult,
      setProviderLookups,
      setError,
    ],
  );

  const selectAndProcess = useCallback(async () => {
    if (!isTauri) {
      loadSample();
      return;
    }
    const folder = await pickFolder();
    if (folder) await process(folder);
  }, [process, loadSample]);

  return { process, selectAndProcess, loadSample };
}
