import type { NominaCfdi } from "@/types";

/** Neto calculado: percepciones - deducciones + otros pagos. */
export function netoCalculado(nomina: NominaCfdi): number {
  return (
    nomina.datos.totalPercepciones -
    nomina.datos.totalDeducciones +
    nomina.datos.totalOtrosPagos
  );
}

/** Nombre del empleado con su número de empleado, si existe. */
export function empleadoEtiqueta(nomina: NominaCfdi): string {
  const nombre = nomina.receptor.nombre.trim() || "Sin nombre";
  const numero = nomina.datos.receptor.numEmpleado?.trim();
  return numero ? `${nombre} (${numero})` : nombre;
}
