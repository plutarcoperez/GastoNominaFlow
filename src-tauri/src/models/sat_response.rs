use serde::{Deserialize, Serialize};

use super::validation::{SatStatus, SatValidation};

/// Resultado crudo de una consulta de vigencia al WebService del SAT
/// (`ConsultaCFDIService`). Es el DTO que produce el parser SOAP y que luego
/// se normaliza a [`SatValidation`] para la interfaz.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SatValidationResult {
    pub uuid: String,
    pub status: SatStatus,
    /// Código/estatus interno del SAT.
    pub estado_sat: String,
    /// `S`/`N` cancelabilidad reportada por el SAT.
    pub es_cancelable: Option<String>,
    /// `true` cuando el resultado proviene del modo simulación (mock).
    pub is_mock: bool,
    /// Marca ISO-8601 (UTC) del momento de la consulta.
    pub checked_at: String,
}

impl SatValidationResult {
    /// Convierte el resultado crudo en la validación que consume la interfaz.
    pub fn into_validation(self) -> SatValidation {
        SatValidation {
            status: self.status,
            message: if self.estado_sat.trim().is_empty() {
                None
            } else {
                Some(self.estado_sat)
            },
            is_mock: self.is_mock,
            checked_at: self.checked_at,
            es_cancelable: self.es_cancelable,
        }
    }
}
