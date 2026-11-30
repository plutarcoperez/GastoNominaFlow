/** Utilidades de formato (moneda, fechas, porcentajes). */

export function formatCurrency(value: number, currency = "MXN"): string {
  try {
    return new Intl.NumberFormat("es-MX", {
      style: "currency",
      currency,
      minimumFractionDigits: 2,
      maximumFractionDigits: 2,
    }).format(value);
  } catch {
    return `$${value.toFixed(2)}`;
  }
}

export function formatNumber(value: number, decimals = 2): string {
  return new Intl.NumberFormat("es-MX", {
    minimumFractionDigits: decimals,
    maximumFractionDigits: decimals,
  }).format(value);
}

export function formatDate(value: string | null): string {
  if (!value) return "—";
  const date = new Date(value.length === 10 ? `${value}T12:00:00` : value);
  if (Number.isNaN(date.getTime())) return value;
  return new Intl.DateTimeFormat("es-MX", {
    day: "2-digit",
    month: "short",
    year: "numeric",
  }).format(date);
}

export function formatDateTime(value: string | null): string {
  if (!value) return "—";
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return value;
  return new Intl.DateTimeFormat("es-MX", {
    day: "2-digit",
    month: "short",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  }).format(date);
}

export function abbreviate(text: string, max = 28): string {
  const trimmed = text.trim();
  if (trimmed.length <= max) return trimmed;
  return `${trimmed.slice(0, max - 1)}…`;
}

export function formatDuration(ms: number): string {
  if (ms < 1000) return `${ms} ms`;
  const seconds = ms / 1000;
  if (seconds < 60) return `${seconds.toFixed(1)} s`;
  const minutes = Math.floor(seconds / 60);
  const rest = Math.round(seconds % 60);
  return `${minutes} min ${rest} s`;
}

export const tipoNominaLabel: Record<string, string> = {
  O: "Ordinaria",
  E: "Extraordinaria",
};

export const tipoPercepcionLabel: Record<string, string> = {
  "001": "Sueldos, salarios, rayas y jornales",
  "002": "Gratificación anual (aguinaldo)",
  "003": "Participación de los trabajadores en las utilidades",
  "004": "Prima vacacional",
  "005": "Prima dominical",
  "006": "Horas extra",
  "009": "Fondo de ahorro",
  "010": "Viáticos",
  "011": "Premios",
  "012": "Prima de antigüedad",
  "013": "Pagos por separación",
  "014": "Ingresos por acciones",
  "017": "Aguinaldo",
  "019": "Horas extra",
  "020": "Comisiones",
  "022": "Aportaciones al plan de pensiones",
  "025": "Otros",
  "029": "Vales de despensa",
  "030": "Vales de restaurante",
  "031": "Vales de gasolina",
  "032": "Vales de ropa",
  "035": "Fondo de ahorro",
  "038": "Aportación a plan de retiro",
  "039": "Aportación a plan de vida",
  "040": "Aportación a plan de ahorro",
  "044": "Aportación a plan de vivienda",
  "045": "Aportación a plan de transporte",
  "046": "Aportación a plan de alimentación",
};

export const tipoDeduccionLabel: Record<string, string> = {
  "001": "Seguridad social",
  "002": "ISR",
  "003": "Aportaciones a retiro, cesantía y vejez",
  "004": "Otros",
  "005": "Aportaciones a SAR",
  "006": "Aportaciones a INFONAVIT",
  "007": "Aportaciones a FOVISSSTE",
  "008": "Aportaciones a planes de pensiones",
  "009": "Cuotas sindicales",
  "010": "Ausencias",
  "011": "Cuotas obrero patronales",
  "012": "Ajustes",
  "013": "Pensión alimenticia",
  "014": "Préstamos",
  "015": "Descuentos por faltas",
  "016": "Descuentos por retardos",
  "017": "Descuentos por daños",
  "018": "Descuentos por servicios",
  "019": "Descuentos por otros",
  "020": "Devolución de préstamos",
  "021": "Cuotas de ahorro",
  "022": "Cuotas de solidaridad",
  "023": "Cuotas de seguro",
  "024": "Cuotas de fondo",
  "025": "Otras deducciones",
};

export const tipoOtroPagoLabel: Record<string, string> = {
  "001": "Reintegro de ISR pagado en exceso",
  "002": "Subsidio al empleo",
  "003": "Reembolso de gastos",
  "004": "Pago por separación",
  "005": "Reembolso de gastos médicos",
  "006": "Reembolso de gastos de viaje",
  "017": "Subsidio al empleo causado",
};

export const periodicidadLabel: Record<string, string> = {
  "01": "Diario",
  "02": "Semanal",
  "03": "Catorcenal",
  "04": "Quincenal",
  "05": "Mensual",
  "06": "Bimestral",
  "07": "Unidad de obra",
  "08": "Comisión",
  "09": "Precio alzado",
  "10": "Decenal",
  "99": "Otra",
};

export const tipoContratoLabel: Record<string, string> = {
  "01": "Contrato de trabajo por tiempo indeterminado",
  "02": "Contrato de trabajo para obra determinada",
  "03": "Contrato de trabajo por tiempo determinado",
  "04": "Contrato de trabajo por temporada",
  "05": "Contrato de trabajo sujeto a prueba",
  "06": "Contrato de trabajo con capacitación inicial",
  "07": "Modalidad de contratación por pago de hora laborada",
  "08": "Modalidad de trabajo por comisión laboral",
  "09": "Modalidades de contratación donde no existe relación de trabajo",
  "10": "Jubilación, pensión, retiro",
  "99": "Otro contrato",
};

export const tipoJornadaLabel: Record<string, string> = {
  "01": "Diurna",
  "02": "Nocturna",
  "03": "Mixta",
  "04": "Por hora",
  "05": "Reducida",
  "06": "Continuada",
  "07": "Partida",
  "08": "Intermitente",
  "99": "Otra",
};

export const tipoRegimenLabel: Record<string, string> = {
  "02": "Sueldos y salarios e ingresos asimilados a salarios",
  "03": "Jubilados",
  "04": "Pensionados",
  "05": "Asimilados a miembros de sociedades cooperativas",
  "06": "Asimilados a personas morales",
  "07": "Asimilados a miembros de sociedades cooperativas de producción",
  "08": "Asimilados a personas morales",
  "09": "Asimilados a miembros de sociedades cooperativas de consumo",
  "10": "Asimilados a personas morales",
  "11": "Asimilados a miembros de sociedades cooperativas de ahorro y préstamo",
  "12": "Asimilados a personas morales",
  "13": "Asimilados a miembros de sociedades cooperativas de servicios",
  "14": "Asimilados a personas morales",
  "99": "Otro régimen",
};

export function lookupLabel(
  map: Record<string, string>,
  code: string | null,
  empty = "—",
): string {
  if (!code) return empty;
  const label = map[code];
  return label ? `${code} · ${label}` : code;
}
