import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";

/** Combina clases de Tailwind resolviendo conflictos. */
export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}

/**
 * Convierte las etiquetas HTML de salto de línea (`<BR>`, `<BR/>`, `<br>`)
 * en saltos de línea reales para mostrarlos como texto plano.
 */
export function formatearMensajeError(mensaje: string): string {
  if (!mensaje) return mensaje;
  return mensaje.replace(/<br\s*\/?>/gi, "\n").trim();
}
