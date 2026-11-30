use serde::{Deserialize, Serialize};

use super::nomina::Nomina;

/// Estado de vigencia reportado por el SAT.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SatStatus {
    Vigente,
    Cancelado,
    NoEncontrado,
    Error,
    /// Consulta en curso: se resolverá con el evento `nomina-validation-update`.
    Pendiente,
}

impl SatStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            SatStatus::Vigente => "vigente",
            SatStatus::Cancelado => "cancelado",
            SatStatus::NoEncontrado => "no_encontrado",
            SatStatus::Error => "error",
            SatStatus::Pendiente => "pendiente",
        }
    }
}

/// Resultado de la validación de vigencia de un CFDI.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SatValidation {
    pub status: SatStatus,
    pub message: Option<String>,
    /// `true` cuando se generó en modo simulación (mock).
    pub is_mock: bool,
    /// Marca ISO-8601 (UTC) del momento en que se validó.
    pub checked_at: String,
    /// `S`/`N` cancelable reportado por el SAT (modo real).
    pub es_cancelable: Option<String>,
}

impl SatValidation {
    pub fn pending() -> Self {
        Self {
            status: SatStatus::Pendiente,
            message: Some("Validando con el SAT…".to_string()),
            is_mock: false,
            checked_at: chrono::Utc::now().to_rfc3339(),
            es_cancelable: None,
        }
    }

    pub fn local_error(message: &str) -> Self {
        Self {
            status: SatStatus::Error,
            message: Some(message.to_string()),
            is_mock: false,
            checked_at: chrono::Utc::now().to_rfc3339(),
            es_cancelable: None,
        }
    }
}

/// Semáforo general mostrado en la tabla.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OverallStatus {
    Valido,
    Advertencia,
    Invalido,
}

/// Un CFDI de nómina procesado: datos + validación SAT + avisos.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessedNomina {
    pub nomina: Nomina,
    pub sat: SatValidation,
    pub overall: OverallStatus,
    /// Avisos de estructura/inconsistencia detectados localmente.
    pub warnings: Vec<String>,
}

/// Error de parseo de un archivo individual.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParseError {
    pub file: String,
    pub message: String,
}

/// Resultado completo del procesamiento de una carpeta.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
    pub folder: String,
    pub total_xml: u32,
    pub items: Vec<ProcessedNomina>,
    pub errors: Vec<ParseError>,
    pub duration_ms: u64,
    pub sat_mode: String,
}

/// Vista previa de una carpeta antes de procesarla.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderPreview {
    pub folder: String,
    pub xml_count: u32,
    /// Subcarpetas incluidas en el recorrido recursivo (la raíz no se cuenta).
    pub subfolder_count: u32,
    pub xml_files: Vec<String>,
}
