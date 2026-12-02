//! Comandos expuestos al frontend y orquestación del procesamiento.

pub mod db_config;
pub mod movements;
pub mod nomina_parser;
pub mod provider_lookup;
pub mod sat_validator;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tokio::sync::Semaphore;

use crate::models::nomina::Nomina;
use crate::models::validation::{
    FolderPreview, OverallStatus, ParseError, ProcessedNomina, SatStatus, SatValidation,
    ScanResult,
};
use crate::utils::helpers;
use crate::AppState;

use self::sat_validator::{SatCache, SatConfig, SatMode};

/// Evento de progreso emitido durante el procesamiento de una carpeta.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProgressPayload {
    current: u32,
    total: u32,
    file: String,
}

/// Evento emitido cuando termina la validación SAT de un CFDI concreto.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct NominaValidationUpdate {
    uuid: String,
    ruta_xml: String,
    sat: SatValidation,
    overall: OverallStatus,
    warnings: Vec<String>,
}

/// Configuración general expuesta al frontend al iniciar.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub default_folder: Option<String>,
    pub sat_mode: String,
}

/// Datos mínimos de un CFDI pendiente de validación SAT en segundo plano.
struct PendingValidation {
    uuid: String,
    ruta_xml: String,
    rfc_emisor: String,
    rfc_receptor: String,
    total: String,
    warnings: Vec<String>,
}

/// Devuelve la configuración base (carpeta por defecto y modo SAT).
#[tauri::command]
pub fn get_app_config() -> AppConfig {
    let default_folder = std::env::var("GASTONOMINAFLOW_DEFAULT_FOLDER")
        .ok()
        .filter(|v| !v.trim().is_empty());
    AppConfig {
        default_folder,
        sat_mode: SatConfig::from_env().mode.as_str().to_string(),
    }
}

/// Analiza una carpeta **y sus subcarpetas** y devuelve un resumen de su
/// contenido (sin procesar). El escaneo se cachea para reutilizarlo en
/// `process_folder` y no recorrer el disco dos veces.
#[tauri::command]
pub fn get_folder_preview(
    state: State<'_, AppState>,
    path: String,
) -> Result<FolderPreview, String> {
    let dir = PathBuf::from(&path);
    if !dir.is_dir() {
        return Err(format!("La ruta no es una carpeta válida: {path}"));
    }

    let scan = helpers::scan_folder(&dir);
    let folder = dir.to_string_lossy().to_string();

    let preview = FolderPreview {
        folder: folder.clone(),
        xml_count: scan.xml_files.len() as u32,
        subfolder_count: scan.subfolders as u32,
        xml_files: scan
            .xml_files
            .iter()
            .map(|p| helpers::file_name(p))
            .collect(),
    };

    state.scan_cache.store(folder, scan);
    Ok(preview)
}

/// Abre un archivo (p. ej. el XML) con la aplicación predeterminada del sistema.
#[tauri::command]
pub fn open_file(path: String) -> Result<(), String> {
    let file = PathBuf::from(&path);
    if !file.is_file() {
        return Err(format!("El archivo no existe: {path}"));
    }
    open::that(&file).map_err(|e| format!("No se pudo abrir el archivo: {e}"))
}

/// Procesa todos los XML de una carpeta: parsea el complemento de nómina,
/// detecta inconsistencias y valida la vigencia contra el SAT en segundo plano.
#[tauri::command]
pub async fn process_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
    sat_mode: Option<String>,
) -> Result<ScanResult, String> {
    let started = Instant::now();
    let dir = PathBuf::from(&path);
    if !dir.is_dir() {
        return Err(format!("La ruta no es una carpeta válida: {path}"));
    }

    let folder_key = dir.to_string_lossy().to_string();
    let scan = state
        .scan_cache
        .take(&folder_key)
        .unwrap_or_else(|| helpers::scan_folder(&dir));

    let xml_files = scan.xml_files;
    let total = xml_files.len() as u32;

    let mut config = SatConfig::from_env();
    if let Some(mode) = sat_mode {
        config.mode = SatMode::from_str(&mode);
    }

    let mut items: Vec<ProcessedNomina> = Vec::new();
    let mut errors: Vec<ParseError> = Vec::new();
    let mut pending: Vec<PendingValidation> = Vec::new();

    for (index, xml_path) in xml_files.iter().enumerate() {
        let file_name = helpers::file_name(xml_path);

        let nomina = match nomina_parser::parse_nomina(xml_path) {
            Ok(n) => n,
            Err(e) => {
                log::warn!("Error parseando {}: {e}", file_name);
                errors.push(ParseError {
                    file: file_name.clone(),
                    message: e.to_string(),
                });
                let _ = app.emit(
                    "process-progress",
                    ProgressPayload {
                        current: index as u32 + 1,
                        total,
                        file: file_name,
                    },
                );
                continue;
            }
        };

        let warnings = structural_warnings(&nomina);
        let sat = if nomina.uuid.is_empty() {
            SatValidation::local_error("El CFDI no tiene UUID; no se puede validar.")
        } else if let Some(cached) = state.sat_cache.get(&config.mode.cache_key(&nomina.uuid)) {
            cached
        } else {
            pending.push(PendingValidation {
                uuid: nomina.uuid.clone(),
                ruta_xml: nomina.ruta_xml.clone(),
                rfc_emisor: nomina.emisor.rfc.clone(),
                rfc_receptor: nomina.receptor.rfc.clone(),
                total: nomina.total_raw.clone(),
                warnings: warnings.clone(),
            });
            SatValidation::pending()
        };

        let overall = compute_overall(sat.status, &warnings);

        items.push(ProcessedNomina {
            nomina,
            sat,
            overall,
            warnings,
        });

        let _ = app.emit(
            "process-progress",
            ProgressPayload {
                current: index as u32 + 1,
                total,
                file: file_name,
            },
        );
    }

    // Validaciones SAT en segundo plano, con concurrencia acotada. El frontend
    // actualiza únicamente la fila correspondiente al recibir el evento.
    if !pending.is_empty() {
        let semaphore = Arc::new(Semaphore::new(config.max_concurrency.max(1)));
        for p in pending {
            let sem = semaphore.clone();
            let cfg = config.clone();
            let cache: Arc<SatCache> = state.sat_cache.clone();
            let app = app.clone();

            tauri::async_runtime::spawn(async move {
                let _permit = sem.acquire_owned().await;
                let result = sat_validator::validate_with_config(
                    &p.rfc_emisor,
                    &p.rfc_receptor,
                    &p.total,
                    &p.uuid,
                    &cfg,
                )
                .await;

                let validation = result.into_validation();
                if validation.status != SatStatus::Error {
                    cache.put(
                        &cfg.mode.cache_key(&p.uuid),
                        validation.clone(),
                        cfg.ttl_for(validation.status),
                    );
                }

                let overall = compute_overall(validation.status, &p.warnings);
                let _ = app.emit(
                    "nomina-validation-update",
                    NominaValidationUpdate {
                        uuid: p.uuid,
                        ruta_xml: p.ruta_xml,
                        sat: validation,
                        overall,
                        warnings: p.warnings,
                    },
                );
            });
        }
    }

    let duration_ms = started.elapsed().as_millis() as u64;

    Ok(ScanResult {
        folder: folder_key,
        total_xml: total,
        items,
        errors,
        duration_ms,
        sat_mode: config.mode.as_str().to_string(),
    })
}

/// Avisos de estructura o inconsistencias detectadas localmente.
fn structural_warnings(nomina: &Nomina) -> Vec<String> {
    let mut warnings = Vec::new();

    if nomina.uuid.trim().is_empty() {
        warnings.push("El CFDI no tiene UUID.".to_string());
    }
    if nomina.datos.fecha_pago.trim().is_empty() {
        warnings.push("Falta la fecha de pago de la nómina.".to_string());
    }
    if nomina.datos.tipo_nomina.trim().is_empty() {
        warnings.push("Falta el tipo de nómina (ordinaria/extraordinaria).".to_string());
    }
    if nomina.datos.num_dias_pagados <= 0.0 {
        warnings.push("Los días pagados son cero.".to_string());
    }
    if nomina.datos.receptor.curp.as_deref().unwrap_or("").trim().is_empty() {
        warnings.push("Falta la CURP del empleado.".to_string());
    }
    if nomina
        .datos
        .receptor
        .num_empleado
        .as_deref()
        .unwrap_or("")
        .trim()
        .is_empty()
    {
        warnings.push("Falta el número de empleado.".to_string());
    }
    if nomina.datos.percepciones.is_empty() && nomina.datos.total_percepciones == 0.0 {
        warnings.push("La nómina no tiene percepciones registradas.".to_string());
    }

    let diferencia = (nomina.neto_calculado() - nomina.total).abs();
    if diferencia > 0.05 {
        warnings.push(format!(
            "El total del CFDI no coincide con percepciones - deducciones + otros pagos (diferencia de ${diferencia:.2})."
        ));
    }

    warnings
}

/// Estado general a partir del SAT y los avisos locales.
fn compute_overall(status: SatStatus, warnings: &[String]) -> OverallStatus {
    match status {
        SatStatus::Cancelado | SatStatus::NoEncontrado | SatStatus::Error => {
            OverallStatus::Invalido
        }
        SatStatus::Vigente if warnings.is_empty() => OverallStatus::Valido,
        _ => OverallStatus::Advertencia,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valido_solo_sin_avisos_y_vigente() {
        assert_eq!(
            compute_overall(SatStatus::Vigente, &[]),
            OverallStatus::Valido
        );
        assert_eq!(
            compute_overall(SatStatus::Vigente, &["aviso".into()]),
            OverallStatus::Advertencia
        );
        assert_eq!(
            compute_overall(SatStatus::Pendiente, &[]),
            OverallStatus::Advertencia
        );
    }

    #[test]
    fn cancelado_es_invalido_aunque_no_haya_avisos() {
        assert_eq!(
            compute_overall(SatStatus::Cancelado, &[]),
            OverallStatus::Invalido
        );
    }

    fn ejemplo(archivo: &str) -> Nomina {
        let path = std::path::Path::new("../ejemplos").join(format!("{archivo}.xml"));
        nomina_parser::parse_nomina(&path).expect("el ejemplo debe parsear")
    }

    #[test]
    fn el_ejemplo_valido_no_genera_avisos() {
        let nomina = ejemplo("nomina-ordinaria");
        assert!(
            structural_warnings(&nomina).is_empty(),
            "{:?}",
            structural_warnings(&nomina)
        );
    }

    #[test]
    fn detecta_curp_faltante_en_el_ejemplo_con_avisos() {
        let nomina = ejemplo("nomina-con-avisos");
        let warnings = structural_warnings(&nomina);
        assert!(warnings.iter().any(|w| w.contains("CURP")), "{warnings:?}");
    }

    #[test]
    fn detecta_total_inconsistente() {
        let mut nomina = ejemplo("nomina-ordinaria");
        nomina.total = 12000.0;
        let warnings = structural_warnings(&nomina);
        assert!(
            warnings.iter().any(|w| w.contains("no coincide")),
            "{warnings:?}"
        );
    }
}
