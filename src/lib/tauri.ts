import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { revealItemInDir } from "@tauri-apps/plugin-opener";

import type {
  AppConfig,
  DbConfig,
  DbConnectionInfo,
  DbMapping,
  FolderPreview,
  HistoryCleanupResult,
  HistoryListResult,
  HistorySelection,
  MovementInsertResult,
  MovementPlan,
  NominaValidationUpdate,
  ProgressPayload,
  ProviderLookupQuery,
  ProviderLookupResult,
  SatMode,
  ScanResult,
} from "@/types";

/** ¿La app corre dentro del runtime de Tauri (no en un navegador)? */
export const isTauri =
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export function getAppConfig(): Promise<AppConfig> {
  return invoke<AppConfig>("get_app_config");
}

export function getFolderPreview(path: string): Promise<FolderPreview> {
  return invoke<FolderPreview>("get_folder_preview", { path });
}

export function processFolder(
  path: string,
  satMode?: SatMode,
): Promise<ScanResult> {
  return invoke<ScanResult>("process_folder", { path, satMode });
}

/** Abre un archivo (p. ej. el XML) con la aplicación predeterminada. */
export function openFile(path: string): Promise<void> {
  return invoke("open_file", { path });
}

/** Verifica en dbo.Prov cada RFC receptor de los XML. */
export function lookupProviders(
  queries: ProviderLookupQuery[],
): Promise<ProviderLookupResult[]> {
  return invoke<ProviderLookupResult[]>("lookup_providers", { queries });
}

/**
 * Calcula el plan de movimientos de Gasto Nómina sin insertar nada.
 * Sirve para revisar proveedor, personal, proyectos e importes.
 */
export function previewMovements(
  queries: { uuid: string; rutaXml: string }[],
): Promise<MovementPlan[]> {
  return invoke<MovementPlan[]>("preview_movements", { queries });
}

/**
 * Inserta los movimientos en Intelisis. Con `commit = false` ejecuta todo
 * dentro de una transacción y la revierte (prueba sin guardar).
 */
export function generateMovements(
  queries: { uuid: string; rutaXml: string }[],
  commit: boolean,
): Promise<MovementInsertResult[]> {
  return invoke<MovementInsertResult[]>("generate_movements", { queries, commit });
}

/** Configuración de bases de datos (RFC receptor ↔ nombre de la base). */
export function getDbConfig(): Promise<DbConfig> {
  return invoke<DbConfig>("get_db_config");
}

/** Guarda el mapeo RFC receptor ↔ base de datos en `db_config.json`. */
export function saveDbConfig(entries: DbMapping[]): Promise<DbConfig> {
  return invoke<DbConfig>("save_db_config", { entries });
}

/** Recarga `db_config.json` desde disco (descarta cambios sin guardar). */
export function reloadDbConfig(): Promise<DbConfig> {
  return invoke<DbConfig>("reload_db_config");
}

/** Servidor SQL y archivos de configuración que usa la app (sin contraseña). */
export function getDbConnectionInfo(): Promise<DbConnectionInfo> {
  return invoke<DbConnectionInfo>("get_db_connection_info");
}

/** Lista los gastos generados por la app (control + patrón) en las bases configuradas. */
export function getHistorialPruebas(): Promise<HistoryListResult> {
  return invoke<HistoryListResult>("get_historial_pruebas");
}

/** Cancela CONCLUIDO y elimina SINAFECTAR solo de los gastos seleccionados. */
export function limpiarHistorial(
  seleccion: HistorySelection[],
): Promise<HistoryCleanupResult> {
  return invoke<HistoryCleanupResult>("limpiar_historial", { seleccion });
}

/** Abre el diálogo nativo para seleccionar una carpeta. */
export async function pickFolder(): Promise<string | null> {
  const result = await open({
    directory: true,
    multiple: false,
    title: "Selecciona una carpeta con XML de nómina",
  });
  return typeof result === "string" ? result : null;
}

export type DragDropType = "enter" | "over" | "leave" | "drop";

export interface DragDropInfo {
  type: DragDropType;
  /** Archivos arrastrados (solo en `enter` y `drop`). */
  paths: string[];
  /** Posición física en píxeles, relativa al extremo superior izquierdo del webview. */
  physical: { x: number; y: number } | null;
  /** Posición en CSS px, lista para `elementFromPoint` / `getBoundingClientRect`. */
  css: { x: number; y: number } | null;
}

/** Escucha los eventos nativos de drag & drop de la ventana (con posición). */
export function onDragDropEvent(
  handler: (info: DragDropInfo) => void,
): Promise<UnlistenFn> {
  return getCurrentWebview().onDragDropEvent((event) => {
    const { payload } = event;
    const paths =
      payload.type === "enter" || payload.type === "drop" ? payload.paths : [];
    const position = payload.type === "leave" ? null : payload.position;
    const dpr = window.devicePixelRatio || 1;

    handler({
      type: payload.type,
      paths,
      physical: position ? { x: position.x, y: position.y } : null,
      css: position ? { x: position.x / dpr, y: position.y / dpr } : null,
    });
  });
}

/** Escucha solo los eventos de soltado (drop). */
export function onDragDrop(
  handler: (info: DragDropInfo) => void,
): Promise<UnlistenFn> {
  return onDragDropEvent((info) => {
    if (info.type === "drop") handler(info);
  });
}

/** Escucha el progreso del procesamiento emitido por el backend. */
export function onProcessProgress(
  handler: (payload: ProgressPayload) => void,
): Promise<UnlistenFn> {
  return listen<ProgressPayload>("process-progress", (event) =>
    handler(event.payload),
  );
}

/** Escucha la actualización de vigencia SAT de una nómina concreta. */
export function onNominaValidationUpdate(
  handler: (payload: NominaValidationUpdate) => void,
): Promise<UnlistenFn> {
  return listen<NominaValidationUpdate>("nomina-validation-update", (event) =>
    handler(event.payload),
  );
}

/** Muestra un archivo o carpeta en el explorador de Windows. */
export async function revealPath(path: string): Promise<void> {
  await revealItemInDir(path);
}
