import { create } from "zustand";

import { sampleData } from "@/lib/sampleData";
import type {
  FolderPreview,
  NominaValidationUpdate,
  ParseError,
  ProcessedNomina,
  ProgressPayload,
  ProviderLookupResult,
  SatMode,
  ScanResult,
} from "@/types";

export type ProcessingStatus = "idle" | "processing" | "done" | "error";

interface NominaState {
  items: ProcessedNomina[];
  errors: ParseError[];
  folder: string | null;
  status: ProcessingStatus;
  progress: ProgressPayload;
  durationMs: number | null;
  satMode: SatMode;
  errorMessage: string | null;
  isSample: boolean;
  /** Resumen de la carpeta (recursivo) mostrado al empezar a procesar. */
  preview: FolderPreview | null;

  setProcessing: (folder: string, satMode: SatMode) => void;
  setPreview: (preview: FolderPreview | null) => void;
  setProgress: (payload: ProgressPayload) => void;
  setResult: (result: ScanResult) => void;
  updateSat: (payload: NominaValidationUpdate) => void;
  /** Actualiza el estado de Prov de los XML ya cargados. */
  setProviderLookups: (lookups: ProviderLookupResult[]) => void;
  /** Marca como procesados los UUID insertados en Intelisis. */
  markProcessed: (uuids: string[]) => void;
  setError: (message: string) => void;
  loadSample: () => void;
  reset: () => void;
}

const initialProgress: ProgressPayload = { current: 0, total: 0, file: "" };

export const useNominaStore = create<NominaState>((set) => ({
  items: [],
  errors: [],
  folder: null,
  status: "idle",
  progress: initialProgress,
  durationMs: null,
  satMode: "mock",
  errorMessage: null,
  isSample: false,
  preview: null,

  setProcessing: (folder, satMode) =>
    set({
      status: "processing",
      folder,
      satMode,
      items: [],
      errors: [],
      progress: initialProgress,
      durationMs: null,
      errorMessage: null,
      isSample: false,
      preview: null,
    }),

  setPreview: (preview) => set({ preview }),

  setProgress: (payload) => set({ progress: payload }),

  setResult: (result) =>
    set({
      items: result.items,
      errors: result.errors,
      folder: result.folder,
      durationMs: result.durationMs,
      satMode: (result.satMode as SatMode) ?? "mock",
      status: "done",
      errorMessage: null,
      isSample: false,
    }),

  updateSat: ({ uuid, rutaXml, sat, overall, warnings }) =>
    set((state) => ({
      items: state.items.map((item) =>
        (uuid !== "" && item.nomina.uuid === uuid) ||
        item.nomina.rutaXml === rutaXml
          ? { ...item, sat, overall, warnings }
          : item,
      ),
    })),

  setProviderLookups: (lookups) =>
    set((state) => {
      if (lookups.length === 0 || state.items.length === 0) return state;

      const byKey = new Map<string, ProviderLookupResult>();
      for (const lookup of lookups) {
        byKey.set(lookup.uuid || lookup.rutaXml, lookup);
      }

      return {
        items: state.items.map((item) => {
          const key = item.nomina.uuid || item.nomina.rutaXml;
          const lookup = byKey.get(key);
          return lookup ? { ...item, providerLookup: lookup } : item;
        }),
      };
    }),

  markProcessed: (uuids) =>
    set((state) => {
      if (uuids.length === 0 || state.items.length === 0) return state;
      const destino = new Set(uuids.map((uuid) => uuid.trim().toUpperCase()));
      return {
        items: state.items.map((item) =>
          destino.has(item.nomina.uuid.trim().toUpperCase())
            ? {
                ...item,
                providerLookup: item.providerLookup
                  ? { ...item.providerLookup, procesado: true }
                  : item.providerLookup,
              }
            : item,
        ),
      };
    }),

  setError: (message) =>
    set({
      status: "error",
      errorMessage: message,
      items: [],
      errors: [],
    }),

  loadSample: () =>
    set({
      items: sampleData,
      errors: [],
      folder: null,
      status: "done",
      durationMs: 1234,
      satMode: "mock",
      errorMessage: null,
      isSample: true,
      preview: null,
    }),

  reset: () =>
    set({
      items: [],
      errors: [],
      folder: null,
      status: "idle",
      progress: initialProgress,
      durationMs: null,
      errorMessage: null,
      isSample: false,
      preview: null,
    }),
}));
