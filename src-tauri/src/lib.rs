//! GastoNominaFlow - Backend (Tauri 2 + Rust).
//!
//! Expone los comandos que el frontend React invoca para leer carpetas con
//! CFDI de nómina, parsear el complemento Nómina 1.2 y validar su vigencia
//! contra el SAT.

mod commands;
mod models;
mod utils;

use std::path::PathBuf;
use std::sync::{Arc, OnceLock, RwLock};

use commands::db_config::DbConfigStore;
use commands::sat_validator::SatCache;
use tauri_plugin_log::{Target, TargetKind};
use utils::helpers::ScanCache;

/// Ruta del `.env` de mayor prioridad que se cargó al iniciar.
static ENV_SOURCE: OnceLock<Option<PathBuf>> = OnceLock::new();

/// Estado global compartido de la aplicación.
pub struct AppState {
    /// Caché persistente de resultados de validación SAT (por UUID).
    pub sat_cache: Arc<SatCache>,
    /// Último escaneo de carpeta, para no recorrer el disco dos veces.
    pub scan_cache: ScanCache,
    /// Configuración de bases de datos (RFC emisor ↔ base Intelisis).
    pub db_config: Arc<RwLock<DbConfigStore>>,
}

impl AppState {
    fn new() -> Self {
        Self {
            sat_cache: Arc::new(SatCache::new()),
            scan_cache: ScanCache::new(),
            db_config: Arc::new(RwLock::new(DbConfigStore::load())),
        }
    }
}

/// Busca `.env` en la carpeta actual y sus padres (modo desarrollo).
fn find_env_in_cwd() -> Option<PathBuf> {
    let mut dir = std::env::current_dir().ok()?;
    loop {
        let candidate = dir.join(".env");
        if candidate.is_file() {
            return Some(candidate);
        }
        if !dir.pop() {
            return None;
        }
    }
}

/// Carga variables de entorno desde los `.env` conocidos.
///
/// Prioridad (el primer archivo define cada variable; `dotenvy` no sobrescribe):
/// 1. `.env` junto al ejecutable.
/// 2. `%APPDATA%\GastoNominaFlow\.env`.
/// 3. `.env` en la carpeta actual o sus padres (desarrollo).
fn load_env() {
    let exe_env = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(".env")));
    let appdata_env = std::env::var_os("APPDATA").map(|dir| {
        PathBuf::from(dir)
            .join("GastoNominaFlow")
            .join(".env")
    });
    let cwd_env = find_env_in_cwd();

    let mut source = None;
    for path in [exe_env, appdata_env, cwd_env].into_iter().flatten() {
        if !path.is_file() {
            continue;
        }
        if source.is_none() {
            source = Some(path.clone());
        }
        let _ = dotenvy::from_path(&path);
    }
    let _ = ENV_SOURCE.set(source);
}

/// Ruta del `.env` de mayor prioridad cargado al iniciar (para mostrarla en la UI).
pub fn env_source() -> Option<PathBuf> {
    ENV_SOURCE.get().cloned().flatten()
}

/// Punto de entrada invocado desde `main.rs`.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    load_env();

    let sat_mode = commands::sat_validator::SatConfig::from_env().mode;
    println!("Modo de validación SAT: {}", sat_mode.as_str());

    tauri::Builder::default()
        .plugin(
            tauri_plugin_log::Builder::new()
                .targets([
                    Target::new(TargetKind::Stdout),
                    Target::new(TargetKind::LogDir {
                        file_name: Some("gastonominaflow".into()),
                    }),
                ])
                .level(log::LevelFilter::Info)
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppState::new())
        .setup(|app| {
            use tauri::Manager;

            let db_source = app
                .state::<AppState>()
                .db_config
                .read()
                .ok()
                .and_then(|store| store.catalog().source_path);
            let config = commands::provider_lookup::SqlConfig::from_env();
            log::info!(
                "Configuración: .env={} | db_config={} | SQL={}:{} | usuario={}",
                crate::env_source()
                    .map(|path| path.to_string_lossy().to_string())
                    .unwrap_or_else(|| "no encontrado".to_string()),
                db_source.unwrap_or_else(|| "no encontrado".to_string()),
                config.server.trim(),
                config.port,
                config.user.trim()
            );
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_config,
            commands::get_folder_preview,
            commands::process_folder,
            commands::open_file,
            commands::db_config::get_db_config,
            commands::db_config::save_db_config,
            commands::db_config::reload_db_config,
            commands::provider_lookup::get_db_connection_info,
            commands::provider_lookup::lookup_providers,
            commands::movements::preview_movements,
            commands::movements::generate_movements,
            commands::movements::get_historial_pruebas,
            commands::movements::limpiar_historial,
            commands::sat_validator::validate_nomina_with_sat,
        ])
        .run(tauri::generate_context!())
        .expect("error al ejecutar GastoNominaFlow");
}
