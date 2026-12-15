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

/** Estado de un receptor frente a dbo.Prov. */
export type ProviderLookupStatus =
  | "por_agregar"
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
  proyecto: string | null;
  sinProyecto: boolean;
  procesado: boolean;
  conceptosFaltantes: string[];
  databaseName: string | null;
  mensaje: string | null;
}

/** Un CFDI de nómina procesado. */
export interface ProcessedNomina {
  nomina: NominaCfdi;
  sat: SatValidation;
  overall: OverallStatus;
  warnings: string[];
  /** Verificación en dbo.Prov (se llena después del parseo). */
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

export interface DbConnectionInfo {
  configured: boolean;
  server: string;
  port: number;
  user: string;
  hasPassword: boolean;
  passwordEncrypted: boolean;
  passwordError: string | null;
  encryption: string;
  trustServerCertificate: boolean;
  envSource: string | null;
  dbConfigSource: string | null;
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

// --- Simulación de movimientos de Gasto Nómina ---

export type MovementStatus =
  | "listo"
  | "sin_proveedor"
  | "concepto_faltante"
  | "revisar"
  | "sin_proyecto"
  | "sin_configuracion"
  | "ya_procesado"
  | "error";

export interface MovementProviderPlan {
  clave: string;
  nuevo: boolean;
  nombre: string;
  nombreCorto: string;
  rfc: string;
  curp: string | null;
  tipoActual: string | null;
  proyecto: string | null;
  condicion: string;
  estatus: string;
  formaPago: string;
  defMoneda: string;
  checarLimite: string;
  contactoTipo: string;
  mfatTipoOperacion: string;
}

export interface MovementPersonalPlan {
  clave: string;
  nuevo: boolean;
  apellidoPaterno: string;
  apellidoMaterno: string;
  nombre: string;
  tipo: string;
  pais: string;
  codigoPostal: string | null;
  zonaEconomica: string;
  registro: string | null;
  registro2: string | null;
  registro3: string | null;
  fechaNacimiento: string | null;
  lugarNacimiento: string | null;
  nacionalidad: string;
  sexo: string | null;
  departamento: string | null;
  puesto: string | null;
  moneda: string;
  diasPeriodo: string;
  sdi: number | null;
  empresa: string;
  contactoTipo: string;
  estatus: string;
}

export interface MovementGastoDPlan {
  renglon: number;
  concepto: string;
  tipo: "percepcion" | "deduccion";
  precio: number;
  importe: number;
  origen: string;
  conceptoExiste: boolean;
  contUso: string | null;
  proyecto: string;
  porcentajeDeducible: number;
}

export interface MovementGastoPlan {
  proyecto: string;
  porcentaje: number;
  contUso: string | null;
  empresa: string;
  mov: string;
  usuario: string;
  observaciones: string;
  referencia: string;
  fechaEmision: string;
  estatus: string;
  acreedor: string;
  clase: string;
  subclase: string;
  formaPago: string;
  condicion: string;
  importe: number;
  renglones: MovementGastoDPlan[];
}

export interface MovementPlan {
  uuid: string;
  rutaXml: string;
  archivo: string;
  databaseName: string | null;
  empleado: string;
  rfc: string;
  estado: MovementStatus;
  mensaje: string | null;
  esFiniquito: boolean;
  avisos: string[];
  proveedor: MovementProviderPlan | null;
  personal: MovementPersonalPlan | null;
  movimientos: MovementGastoPlan[];
  conceptosFaltantes: string[];
}

export interface MovementInsertResult {
  uuid: string;
  rfc: string;
  empleado: string;
  estado: "insertado" | "simulado" | "omitido" | "error";
  mensaje: string | null;
  gastoIds: number[];
  personalCreado: boolean;
  conceptosCreados: string[];
  afectado: boolean;
}

export interface HistoryCleanupBase {
  database: string;
  cancelados: number;
  eliminados: number;
  controlLimpiado: number;
  errores: string[];
}

export interface HistoryCleanupResult {
  bases: HistoryCleanupBase[];
}

export interface HistoryMovement {
  database: string;
  gastoId: number;
  fechaProceso: string;
  proveedor: string;
  proyecto: string;
  importe: number;
  mov: string;
  movId: string;
  estatus: string;
  observaciones: string;
  enControl: boolean;
}

export interface HistoryListResult {
  movimientos: HistoryMovement[];
  errores: string[];
}

export interface HistorySelection {
  database: string;
  gastoId: number;
}
