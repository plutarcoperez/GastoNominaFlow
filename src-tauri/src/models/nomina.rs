use serde::{Deserialize, Serialize};

/// Emisor del comprobante (patrón que emite el CFDI de nómina).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Emisor {
    pub rfc: String,
    pub nombre: String,
    pub regimen_fiscal: Option<String>,
}

/// Receptor del comprobante (empleado).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Receptor {
    pub rfc: String,
    pub nombre: String,
    pub regimen_fiscal: Option<String>,
    pub uso_cfdi: Option<String>,
    pub domicilio_fiscal: Option<String>,
}

/// Concepto del comprobante (normalmente "Pago de nómina").
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Concepto {
    pub clave_prod_serv: String,
    pub cantidad: f64,
    pub clave_unidad: String,
    pub descripcion: String,
    pub valor_unitario: f64,
    pub importe: f64,
}

/// Percepción de nómina (`nomina12:Percepcion`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Percepcion {
    pub tipo_percepcion: String,
    pub clave: String,
    pub concepto: String,
    pub importe_gravado: f64,
    pub importe_exento: f64,
    /// Suma de gravado + exento tal como viene en el XML (0 si no se indicó).
    pub importe_total: f64,
}

/// Deducción de nómina (`nomina12:Deduccion`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Deduccion {
    pub tipo_deduccion: String,
    pub clave: String,
    pub concepto: String,
    pub importe: f64,
}

/// Otro pago de nómina (`nomina12:OtroPago`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OtroPago {
    pub tipo_otro_pago: String,
    pub clave: String,
    pub concepto: String,
    pub importe: f64,
    /// Importe del subsidio al empleo, si el otro pago lo detalla.
    pub subsidio_causado: Option<f64>,
}

/// Incapacidad reportada en la nómina (`nomina12:Incapacidad`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Incapacidad {
    pub dias_incapacidad: u32,
    pub tipo_incapacidad: String,
    pub importe_monetario: Option<f64>,
}

/// Datos laborales del empleado (`nomina12:Receptor`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct NominaReceptor {
    pub curp: Option<String>,
    pub num_seguridad_social: Option<String>,
    pub fecha_inicio_rel_laboral: Option<String>,
    pub antiguedad: Option<String>,
    pub tipo_contrato: Option<String>,
    pub sindicalizado: Option<String>,
    pub tipo_jornada: Option<String>,
    pub tipo_regimen: Option<String>,
    pub num_empleado: Option<String>,
    pub departamento: Option<String>,
    pub puesto: Option<String>,
    pub riesgo_puesto: Option<String>,
    pub periodicidad_pago: Option<String>,
    pub banco: Option<String>,
    pub cuenta_bancaria: Option<String>,
    pub salario_base_cot_apor: Option<f64>,
    pub salario_diario_integrado: Option<f64>,
    pub clave_ent_fed: Option<String>,
}

/// Complemento `nomina12:Nomina` completo.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct NominaDatos {
    pub version: String,
    /// `O` = ordinaria, `E` = extraordinaria.
    pub tipo_nomina: String,
    pub fecha_pago: String,
    pub fecha_inicial_pago: Option<String>,
    pub fecha_final_pago: Option<String>,
    pub num_dias_pagados: f64,
    pub total_percepciones: f64,
    pub total_deducciones: f64,
    pub total_otros_pagos: f64,
    pub total_gravado: f64,
    pub total_exento: f64,
    pub registro_patronal: Option<String>,
    pub rfc_patron_origen: Option<String>,
    pub receptor: NominaReceptor,
    pub percepciones: Vec<Percepcion>,
    pub deducciones: Vec<Deduccion>,
    pub otros_pagos: Vec<OtroPago>,
    pub incapacidades: Vec<Incapacidad>,
}

/// CFDI de nómina (Comprobante 3.3/4.0 + complemento Nómina 1.2).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Nomina {
    pub version: String,
    pub uuid: String,
    pub tipo_comprobante: String,
    pub serie: Option<String>,
    pub folio: Option<String>,
    pub metodo_pago: Option<String>,
    pub forma_pago: Option<String>,
    pub moneda: String,
    pub subtotal: f64,
    pub descuento: f64,
    pub total: f64,
    /// Total tal cual viene en el XML (string crudo) para la expresión impresa
    /// que se envía al SAT.
    pub total_raw: String,
    pub fecha_emision: String,
    pub fecha_timbrado: Option<String>,
    pub lugar_expedicion: Option<String>,

    pub emisor: Emisor,
    pub receptor: Receptor,
    pub conceptos: Vec<Concepto>,
    pub datos: NominaDatos,

    // --- Metadatos de archivos ---
    pub nombre_archivo: String,
    pub ruta_xml: String,
}

impl Nomina {
    /// Neto calculado a partir del complemento: percepciones - deducciones +
    /// otros pagos. Sirve para detectar inconsistencias contra `Total`.
    pub fn neto_calculado(&self) -> f64 {
        self.datos.total_percepciones - self.datos.total_deducciones
            + self.datos.total_otros_pagos
    }
}
