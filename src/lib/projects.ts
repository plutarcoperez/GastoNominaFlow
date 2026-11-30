import type { ProcessedNomina } from "@/types";

/** Normaliza un RFC (mayúsculas y sin espacios/símbolos). */
export function normalizeRfc(rfc: string): string {
  return rfc.trim().toUpperCase().replace(/[\s-]/g, "");
}

/** Valida el formato básico de un RFC mexicano. */
export function isValidRfc(rfc: string): boolean {
  const value = normalizeRfc(rfc);
  return /^[A-ZÑ&]{3,4}\d{6}[A-Z0-9]{3}$/.test(value);
}

/** Clave estable de un CFDI de nómina (UUID o ruta del XML). */
export function nominaKey(item: ProcessedNomina): string {
  return item.nomina.uuid || item.nomina.rutaXml;
}
