//! GastoNominaFlow - Backend (Tauri 2 + Rust).
//!
//! Expone los comandos que el frontend React invoca para leer carpetas con
//! CFDI de nómina, parsear el complemento Nómina 1.2 y validar su vigencia
//! contra el SAT.

mod commands;
mod models;
mod utils;

use std::sync::{Arc, RwLock};

use commands::db_config::DbConfigStore;
use commands::sat_validator::SatCache;
use tauri_plugin_log::{Target, TargetKind};
use utils::helpers::ScanCache;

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

/// Carga variables de entorno desde los `.env` conocidos.
///
/// En desarrollo se usa el `.env` del proyecto. En la app instalada el archivo
/// puede estar en `%APPDATA%\GastoNominaFlow\.env` o junto al ejecutable.
/// `dotenvy` no sobrescribe variables ya definidas, por lo que el primer
/// archivo encontrado tiene prioridad.
fn load_env() {
    let _ = dotenvy::dotenv();

    let appdata_env = std::env::var_os("APPDATA").map(|dir| {
        std::path::PathBuf::from(dir)
            .join("GastoNominaFlow")
            .join(".env")
    });
    let exe_env = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(".env")));

    for path in [appdata_env, exe_env].into_iter().flatten() {
        if path.is_file() {
            let _ = dotenvy::from_path(&path);
        }
    }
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
        .invoke_handler(tauri::generate_handler![
            commands::get_app_config,
            commands::get_folder_preview,
            commands::process_folder,
            commands::open_file,
            commands::db_config::get_db_config,
            commands::db_config::save_db_config,
            commands::db_config::reload_db_config,
            commands::provider_lookup::lookup_providers,
            commands::movements::preview_movements,
            commands::movements::generate_movements,
            commands::sat_validator::validate_nomina_with_sat,
        ])
        .run(tauri::generate_context!())
        .expect("error al ejecutar GastoNominaFlow");
}
