// Tipos compartidos con el backend Rust (serialización camelCase).

export type SatStatus =
  | "vigente"
  | "cancelado"
  | "no_encontrado"
  | "error"
  | "pendiente";

export type SatMode = "mock" | "real";

export type OverallStatus = "valido" | "advertencia" | "invalido";

export interface Emisor {
  rfc: string;
  nombre: string;
  regimenFiscal: string | null;
}

export interface Receptor {
  rfc: string;
  nombre: string;
  regimenFiscal: string | null;
  usoCfdi: string | null;
  domicilioFiscal: string | null;
}

export interface Concepto {
  claveProdServ: string;
  cantidad: number;
  claveUnidad: string;
  descripcion: string;
  valorUnitario: number;
  importe: number;
}

export interface Percepcion {
  tipoPercepcion: string;
  clave: string;
  concepto: string;
  importeGravado: number;
  importeExento: number;
  importeTotal: number;
}

export interface Deduccion {
  tipoDeduccion: string;
  clave: string;
  concepto: string;
  importe: number;
}

export interface OtroPago {
  tipoOtroPago: string;
  clave: string;
  concepto: string;
  importe: number;
  subsidioCausado: number | null;
}

export interface Incapacidad {
  diasIncapacidad: number;
  tipoIncapacidad: string;
  importeMonetario: number | null;
}

/** Datos laborales del empleado (`nomina12:Receptor`). */
export interface NominaReceptor {
  curp: string | null;
  numSeguridadSocial: string | null;
  fechaInicioRelLaboral: string | null;
  antiguedad: string | null;
  tipoContrato: string | null;
  sindicalizado: string | null;
  tipoJornada: string | null;
  tipoRegimen: string | null;
  numEmpleado: string | null;
  departamento: string | null;
  puesto: string | null;
  riesgoPuesto: string | null;
  periodicidadPago: string | null;
  banco: string | null;
  cuentaBancaria: string | null;
  salarioBaseCotApor: number | null;
  salarioDiarioIntegrado: number | null;
  claveEntFed: string | null;
}

/** Complemento `nomina12:Nomina`. */
export interface NominaDatos {
  version: string;
  /** `O` = ordinaria, `E` = extraordinaria. */
  tipoNomina: string;
  fechaPago: string;
  fechaInicialPago: string | null;
  fechaFinalPago: string | null;
  numDiasPagados: number;
  totalPercepciones: number;
  totalDeducciones: number;
  totalOtrosPagos: number;
  totalGravado: number;
  totalExento: number;
  registroPatronal: string | null;
  rfcPatronOrigen: string | null;
  receptor: NominaReceptor;
  percepciones: Percepcion[];
  deducciones: Deduccion[];
  otrosPagos: OtroPago[];
  incapacidades: Incapacidad[];
}

/** CFDI de nómina (Comprobante 3.3/4.0 + Nómina 1.2). */
export interface NominaCfdi {
  version: string;
  uuid: string;
  tipoComprobante: string;
  serie: string | null;
  folio: string | null;
  metodoPago: string | null;
  formaPago: string | null;
  moneda: string;
  subtotal: number;
  descuento: number;
  total: number;
  totalRaw: string;
  fechaEmision: string;
  fechaTimbrado: string | null;
  lugarExpedicion: string | null;
  emisor: Emisor;
  receptor: Receptor;
  conceptos: Concepto[];
  datos: NominaDatos;
  nombreArchivo: string;
  rutaXml: string;
}

export interface SatValidation {
  status: SatStatus;
  message: string | null;
  isMock: boolean;
  checkedAt: string;
  esCancelable: string | null;
}

/** Estado de un receptor frente a dbo.Prov y dbo.Personal. */
export type ProviderLookupStatus =
  | "por_agregar"
  | "ya_existe"
  | "sin_proveedor"
  | "sin_configuracion"
  | "error";

export interface ProviderLookupQuery {
  uuid: string;
  rutaXml: string;
  rfcEmisor: string;
  rfcReceptor: string;
}

export interface ProviderLookupResult {
  uuid: string;
  rutaXml: string;
  estado: ProviderLookupStatus;
  proveedor: string | null;
  rfcProveedor: string | null;
  nombreProveedor: string | null;
  personalExiste: boolean | null;
  databaseName: string | null;
  mensaje: string | null;
}

/** Un CFDI de nómina procesado. */
export interface ProcessedNomina {
  nomina: NominaCfdi;
  sat: SatValidation;
  overall: OverallStatus;
  warnings: string[];
  /** Verificación en dbo.Prov / dbo.Personal (se llena después del parseo). */
  providerLookup?: ProviderLookupResult | null;
}

export interface ParseError {
  file: string;
  message: string;
}

export interface ScanResult {
  folder: string;
  totalXml: number;
  items: ProcessedNomina[];
  errors: ParseError[];
  durationMs: number;
  satMode: string;
}

export interface FolderPreview {
  folder: string;
  xmlCount: number;
  subfolderCount: number;
  xmlFiles: string[];
}

export interface AppConfig {
  defaultFolder: string | null;
  satMode: SatMode;
}

export interface DbMapping {
  rfc_receptor: string;
  name: string;
}

export interface DbConfig {
  entries: DbMapping[];
  sourcePath: string | null;
  loaded: boolean;
}

export interface ProgressPayload {
  current: number;
  total: number;
  file: string;
}

/** Evento `nomina-validation-update` emitido por el backend por cada CFDI. */
export interface NominaValidationUpdate {
  uuid: string;
  rutaXml: string;
  sat: SatValidation;
  overall: OverallStatus;
  warnings: string[];
}
