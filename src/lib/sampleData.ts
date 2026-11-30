import type {
  Deduccion,
  NominaCfdi,
  OverallStatus,
  Percepcion,
  ProcessedNomina,
  SatStatus,
  SatValidation,
} from "@/types";

interface SampleSpec {
  uuid: string;
  empleado: string;
  rfcEmpleado: string;
  curp: string;
  numEmpleado: string;
  departamento: string;
  puesto: string;
  tipoNomina: "O" | "E";
  fechaPago: string;
  fechaInicial: string;
  fechaFinal: string;
  dias: number;
  percepciones: Percepcion[];
  deducciones: Deduccion[];
  sat: SatStatus;
  overall: OverallStatus;
  warnings?: string[];
  /** Total manual para demostrar una inconsistencia (avisos). */
  totalOverride?: number;
}

const satMessages: Record<SatStatus, string> = {
  vigente: "Comprobante vigente (simulado)",
  cancelado: "Comprobante cancelado (simulado)",
  no_encontrado: "Comprobante no encontrado (simulado)",
  error: "Servicio no disponible (simulado)",
  pendiente: "Validando con el SAT…",
};

function percepcion(
  tipoPercepcion: string,
  clave: string,
  concepto: string,
  gravado: number,
  exento = 0,
): Percepcion {
  return {
    tipoPercepcion,
    clave,
    concepto,
    importeGravado: gravado,
    importeExento: exento,
    importeTotal: gravado + exento,
  };
}

function deduccion(
  tipoDeduccion: string,
  clave: string,
  concepto: string,
  importe: number,
): Deduccion {
  return { tipoDeduccion, clave, concepto, importe };
}

function buildSample(spec: SampleSpec): ProcessedNomina {
  const totalPercepciones = spec.percepciones.reduce(
    (sum, p) => sum + p.importeTotal,
    0,
  );
  const totalDeducciones = spec.deducciones.reduce(
    (sum, d) => sum + d.importe,
    0,
  );
  const totalGravado = spec.percepciones.reduce(
    (sum, p) => sum + p.importeGravado,
    0,
  );
  const totalExento = spec.percepciones.reduce(
    (sum, p) => sum + p.importeExento,
    0,
  );
  const total = spec.totalOverride ?? totalPercepciones - totalDeducciones;

  const nomina: NominaCfdi = {
    version: "4.0",
    uuid: spec.uuid,
    tipoComprobante: "N",
    serie: "NOM",
    folio: spec.numEmpleado,
    metodoPago: "PUE",
    formaPago: "03",
    moneda: "MXN",
    subtotal: totalPercepciones,
    descuento: totalDeducciones,
    total,
    totalRaw: total.toFixed(2),
    fechaEmision: `${spec.fechaPago}T09:00:00`,
    fechaTimbrado: `${spec.fechaPago}T09:01:00`,
    lugarExpedicion: "06600",
    emisor: {
      rfc: "ATK010101ABC",
      nombre: "ATK Servicios SA de CV",
      regimenFiscal: "601",
    },
    receptor: {
      rfc: spec.rfcEmpleado,
      nombre: spec.empleado,
      regimenFiscal: "605",
      usoCfdi: "CN01",
      domicilioFiscal: "06600",
    },
    conceptos: [
      {
        claveProdServ: "84111506",
        cantidad: 1,
        claveUnidad: "ACT",
        descripcion: "Pago de nómina",
        valorUnitario: totalPercepciones,
        importe: totalPercepciones,
      },
    ],
    datos: {
      version: "1.2",
      tipoNomina: spec.tipoNomina,
      fechaPago: spec.fechaPago,
      fechaInicialPago: spec.fechaInicial,
      fechaFinalPago: spec.fechaFinal,
      numDiasPagados: spec.dias,
      totalPercepciones,
      totalDeducciones,
      totalOtrosPagos: 0,
      totalGravado,
      totalExento,
      registroPatronal: "A1234567890",
      rfcPatronOrigen: "ATK010101ABC",
      receptor: {
        curp: spec.curp,
        numSeguridadSocial: "12345678901",
        fechaInicioRelLaboral: "2020-01-01",
        antiguedad: "P72W",
        tipoContrato: "01",
        sindicalizado: "No",
        tipoJornada: "01",
        tipoRegimen: "02",
        numEmpleado: spec.numEmpleado,
        departamento: spec.departamento,
        puesto: spec.puesto,
        riesgoPuesto: "1",
        periodicidadPago: spec.tipoNomina === "E" ? "99" : "04",
        banco: "012",
        cuentaBancaria: "123456789012345678",
        salarioBaseCotApor: 500,
        salarioDiarioIntegrado: 500,
        claveEntFed: "DIF",
      },
      percepciones: spec.percepciones,
      deducciones: spec.deducciones,
      otrosPagos: [],
      incapacidades: [],
    },
    nombreArchivo: `${spec.uuid}.xml`,
    rutaXml: `C:\\Nomina\\${spec.uuid}.xml`,
  };

  const sat: SatValidation = {
    status: spec.sat,
    message: satMessages[spec.sat],
    isMock: true,
    checkedAt: new Date().toISOString(),
    esCancelable: null,
  };

  return {
    nomina,
    sat,
    overall: spec.overall,
    warnings: spec.warnings ?? [],
  };
}

export const sampleData: ProcessedNomina[] = [
  buildSample({
    uuid: "A1B2C3D4-1111-2222-3333-444455556666",
    empleado: "Juan Pérez López",
    rfcEmpleado: "PELJ850101HDF",
    curp: "PELJ850101HDFRPN01",
    numEmpleado: "EMP-001",
    departamento: "Sistemas",
    puesto: "Desarrollador Sr.",
    tipoNomina: "O",
    fechaPago: "2026-01-15",
    fechaInicial: "2026-01-01",
    fechaFinal: "2026-01-15",
    dias: 15,
    percepciones: [
      percepcion("001", "P001", "Sueldo", 14000),
      percepcion("029", "P002", "Vales de despensa", 0, 1000),
    ],
    deducciones: [
      deduccion("002", "D001", "ISR", 2000),
      deduccion("001", "D002", "IMSS", 550),
    ],
    sat: "vigente",
    overall: "valido",
  }),
  buildSample({
    uuid: "B2C3D4E5-2222-3333-4444-555566667777",
    empleado: "María López García",
    rfcEmpleado: "LOGM900202MDF",
    curp: "LOGM900202MDFRPR02",
    numEmpleado: "EMP-002",
    departamento: "Contabilidad",
    puesto: "Contadora",
    tipoNomina: "E",
    fechaPago: "2026-01-20",
    fechaInicial: "2026-01-01",
    fechaFinal: "2026-01-20",
    dias: 20,
    percepciones: [percepcion("002", "P010", "Aguinaldo", 20000)],
    deducciones: [deduccion("002", "D010", "ISR", 3000)],
    sat: "vigente",
    overall: "valido",
  }),
  buildSample({
    uuid: "C3D4E5F6-3333-4444-5555-666677778888",
    empleado: "Carlos Ramírez Soto",
    rfcEmpleado: "RASC880303HDF",
    curp: "RASC880303HDFRMS03",
    numEmpleado: "EMP-003",
    departamento: "Almacén",
    puesto: "Auxiliar de almacén",
    tipoNomina: "O",
    fechaPago: "2026-01-31",
    fechaInicial: "2026-01-16",
    fechaFinal: "2026-01-31",
    dias: 15,
    percepciones: [percepcion("001", "P001", "Sueldo", 8500)],
    deducciones: [deduccion("002", "D001", "ISR", 1200)],
    sat: "cancelado",
    overall: "invalido",
  }),
  buildSample({
    uuid: "D4E5F6A7-4444-5555-6666-777788889999",
    empleado: "Ana Torres Medina",
    rfcEmpleado: "TOMA920404MDF",
    curp: "TOMA920404MDFTRN04",
    numEmpleado: "EMP-004",
    departamento: "Recursos Humanos",
    puesto: "Generalista de RH",
    tipoNomina: "O",
    fechaPago: "2026-02-15",
    fechaInicial: "2026-02-01",
    fechaFinal: "2026-02-15",
    dias: 15,
    percepciones: [percepcion("001", "P001", "Sueldo", 12000)],
    deducciones: [deduccion("002", "D001", "ISR", 1000)],
    sat: "vigente",
    overall: "advertencia",
    totalOverride: 10500,
    warnings: [
      "El total del CFDI no coincide con percepciones - deducciones + otros pagos (diferencia de $500.00).",
    ],
  }),
];
