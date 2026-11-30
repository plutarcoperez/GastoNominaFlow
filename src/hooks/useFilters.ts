import { useCallback, useMemo, useState } from "react";

import { mainStatus, type MainStatus } from "@/lib/status";
import type { ProcessedNomina, SatStatus } from "@/types";

export type SortKey =
  | "overall"
  | "uuid"
  | "empleado"
  | "empresa"
  | "fechaPago"
  | "percepciones"
  | "deducciones"
  | "total"
  | "sat";

export type SortDir = "asc" | "desc";

export type SatFilter = "all" | SatStatus;

export type TipoNominaFilter = "all" | "O" | "E";

const overallRank: Record<MainStatus, number> = {
  valido: 0,
  advertencia: 1,
  invalido: 2,
};

const satRank: Record<SatStatus, number> = {
  vigente: 0,
  pendiente: 1,
  cancelado: 2,
  no_encontrado: 3,
  error: 4,
};

function compare(a: ProcessedNomina, b: ProcessedNomina, key: SortKey): number {
  const collator = new Intl.Collator("es", { numeric: true, sensitivity: "base" });
  switch (key) {
    case "overall":
      return overallRank[mainStatus(a.overall)] - overallRank[mainStatus(b.overall)];
    case "uuid":
      return collator.compare(a.nomina.uuid, b.nomina.uuid);
    case "empleado":
      return collator.compare(a.nomina.receptor.nombre, b.nomina.receptor.nombre);
    case "empresa":
      return collator.compare(a.nomina.emisor.nombre, b.nomina.emisor.nombre);
    case "fechaPago":
      return collator.compare(a.nomina.datos.fechaPago, b.nomina.datos.fechaPago);
    case "percepciones":
      return a.nomina.datos.totalPercepciones - b.nomina.datos.totalPercepciones;
    case "deducciones":
      return a.nomina.datos.totalDeducciones - b.nomina.datos.totalDeducciones;
    case "total":
      return a.nomina.total - b.nomina.total;
    case "sat":
      return satRank[a.sat.status] - satRank[b.sat.status];
  }
}

export function useFilters(items: ProcessedNomina[]) {
  const [search, setSearch] = useState("");
  const [statuses, setStatuses] = useState<MainStatus[]>([]);
  const [satFilter, setSatFilter] = useState<SatFilter>("all");
  const [tipoNomina, setTipoNomina] = useState<TipoNominaFilter>("all");
  const [sortKey, setSortKey] = useState<SortKey>("fechaPago");
  const [sortDir, setSortDir] = useState<SortDir>("desc");

  const toggleStatus = useCallback((status: MainStatus) => {
    setStatuses((prev) =>
      prev.includes(status)
        ? prev.filter((s) => s !== status)
        : [...prev, status],
    );
  }, []);

  const clearFilters = useCallback(() => {
    setSearch("");
    setStatuses([]);
    setSatFilter("all");
    setTipoNomina("all");
  }, []);

  const toggleSort = useCallback((key: SortKey) => {
    setSortKey((current) => {
      if (current === key) {
        setSortDir((dir) => (dir === "asc" ? "desc" : "asc"));
        return current;
      }
      setSortDir("asc");
      return key;
    });
  }, []);

  const filtered = useMemo(() => {
    const query = search.trim().toLowerCase();

    const result = items.filter((item) => {
      const { nomina } = item;

      if (statuses.length > 0 && !statuses.includes(mainStatus(item.overall))) {
        return false;
      }
      if (satFilter !== "all" && item.sat.status !== satFilter) {
        return false;
      }
      if (tipoNomina !== "all" && nomina.datos.tipoNomina !== tipoNomina) {
        return false;
      }
      if (query === "") return true;

      const haystack = [
        nomina.receptor.nombre,
        nomina.receptor.rfc,
        nomina.emisor.nombre,
        nomina.emisor.rfc,
        nomina.uuid,
        nomina.nombreArchivo,
        nomina.datos.receptor.numEmpleado ?? "",
        nomina.datos.receptor.curp ?? "",
        nomina.datos.receptor.departamento ?? "",
        nomina.datos.receptor.puesto ?? "",
      ]
        .join(" ")
        .toLowerCase();

      return haystack.includes(query);
    });

    result.sort((a, b) => {
      const value = compare(a, b, sortKey);
      return sortDir === "asc" ? value : -value;
    });

    return result;
  }, [items, search, statuses, satFilter, tipoNomina, sortKey, sortDir]);

  return {
    search,
    setSearch,
    statuses,
    toggleStatus,
    satFilter,
    setSatFilter,
    tipoNomina,
    setTipoNomina,
    sortKey,
    sortDir,
    toggleSort,
    clearFilters,
    filtered,
  };
}
