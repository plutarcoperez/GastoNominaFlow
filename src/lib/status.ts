import type { OverallStatus, ProcessedNomina } from "@/types";

/**
 * Estado principal de una nómina, mutuamente excluyente. Es la única fuente de
 * verdad para el conteo del Dashboard y para los filtros.
 */
export type MainStatus = "valido" | "advertencia" | "invalido";

export function mainStatus(overall: OverallStatus): MainStatus {
  if (overall === "valido") return "valido";
  if (overall === "advertencia") return "advertencia";
  return "invalido";
}

export interface DashboardStats {
  total: number;
  validos: number;
  advertencias: number;
  invalidos: number;
  /** Suma del neto de las nóminas válidas. */
  netoValido: number;
  /** Suma de percepciones de las nóminas válidas. */
  percepcionesValidas: number;
}

/**
 * Cuenta las nóminas por estado principal.
 *
 * Invariante garantizada: `total === validos + advertencias + invalidos`.
 */
export function computeStats(items: ProcessedNomina[]): DashboardStats {
  const stats: DashboardStats = {
    total: items.length,
    validos: 0,
    advertencias: 0,
    invalidos: 0,
    netoValido: 0,
    percepcionesValidas: 0,
  };

  for (const item of items) {
    switch (mainStatus(item.overall)) {
      case "valido":
        stats.validos += 1;
        stats.netoValido += item.nomina.total;
        stats.percepcionesValidas += item.nomina.datos.totalPercepciones;
        break;
      case "advertencia":
        stats.advertencias += 1;
        break;
      case "invalido":
        stats.invalidos += 1;
        break;
    }
  }

  return stats;
}
