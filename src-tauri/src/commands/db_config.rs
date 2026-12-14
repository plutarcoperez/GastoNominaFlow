//! Mapeo de bases de datos de Intelisis.
//!
//! La configuración se guarda en `db_config.json` como un mapa plano que
//! asocia el **RFC receptor** con el **nombre de la base de datos**:
//!
//! ```json
//! {
//!   "AAD131128U36": "ADATENTIK",
//!   "ADE140108QI9": "INATELINK"
//! }
//! ```
//!
//! RFC y nombre se normalizan a mayúsculas al guardar y comparar.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::utils::{cache, helpers};
use crate::AppState;

/// Un par RFC receptor ↔ base de datos.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DbMapping {
    pub rfc_receptor: String,
    pub name: String,
}

/// Configuración de bases de datos expuesta a la interfaz.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DbConfig {
    pub entries: Vec<DbMapping>,
    /// Ruta del `db_config.json` en uso (`null` si aún no existe).
    pub source_path: Option<String>,
    /// `true` cuando hay un archivo de configuración cargado en disco.
    pub loaded: bool,
}

/// Mapa RFC ↔ base de datos en memoria (recargable y editable).
#[derive(Debug, Clone)]
pub struct DbConfigStore {
    map: BTreeMap<String, String>,
    source_path: Option<PathBuf>,
}

impl Default for DbConfigStore {
    fn default() -> Self {
        Self::load()
    }
}

impl DbConfigStore {
    /// Carga `db_config.json` buscando, en orden:
    /// 1. La ruta forzada por `GASTONOMINAFLOW_DB_CONFIG_FILE`.
    /// 2. Junto al ejecutable.
    /// 3. `%APPDATA%\GastoNominaFlow\db_config.json`.
    /// 4. La carpeta actual (desarrollo).
    pub fn load() -> Self {
        let mut candidates = Vec::new();
        if let Some(path) = env_config_path() {
            candidates.push(path);
        }
        if let Some(path) = exe_dir_config_path() {
            candidates.push(path);
        }
        candidates.push(cache::data_dir().join("db_config.json"));
        candidates.push(PathBuf::from("db_config.json"));
        Self::load_from(&candidates)
    }

    fn load_from(candidates: &[PathBuf]) -> Self {
        for path in candidates {
            if !path.is_file() {
                continue;
            }
            if let Some(entries) = read_file(path) {
                return Self {
                    map: normalize_entries(entries),
                    source_path: Some(path.clone()),
                };
            }
        }
        Self {
            map: BTreeMap::new(),
            source_path: None,
        }
    }

    /// Nombre de la base de datos asociada a un RFC emisor.
    pub fn database_name_for_rfc(&self, rfc: &str) -> Option<String> {
        self.map.get(&rfc.trim().to_uppercase()).cloned()
    }

    /// Construye la vista que consume el frontend.
    pub fn catalog(&self) -> DbConfig {
        DbConfig {
            entries: self
                .map
                .iter()
                .map(|(rfc_receptor, name)| DbMapping {
                    rfc_receptor: rfc_receptor.clone(),
                    name: name.clone(),
                })
                .collect(),
            source_path: self
                .source_path
                .as_ref()
                .map(|p| p.to_string_lossy().to_string()),
            loaded: self.source_path.as_ref().map(|p| p.is_file()).unwrap_or(false),
        }
    }

    /// Persiste la configuración en disco y la deja activa en memoria.
    pub fn save(&mut self, entries: Vec<DbMapping>) -> Result<DbConfig, String> {
        let normalized = validate_entries(entries)?;
        let map = normalize_entries(normalized);
        let path = self.source_path.clone().unwrap_or_else(target_path);
        write_file(&path, &map)
            .map_err(|e| format!("No se pudo guardar db_config.json: {e}"))?;
        self.map = map;
        self.source_path = Some(path);
        Ok(self.catalog())
    }
}

/// Devuelve la configuración de bases de datos (RFC → base de datos).
#[tauri::command]
pub fn get_db_config(state: State<'_, AppState>) -> Result<DbConfig, String> {
    let store = state.db_config.read().map_err(|_| lock_error())?;
    Ok(store.catalog())
}

/// Guarda la configuración de bases de datos en `db_config.json`.
#[tauri::command]
pub fn save_db_config(
    state: State<'_, AppState>,
    entries: Vec<DbMapping>,
) -> Result<DbConfig, String> {
    let mut store = state.db_config.write().map_err(|_| lock_error())?;
    store.save(entries)
}

/// Recarga `db_config.json` desde disco (descarta cambios sin guardar).
#[tauri::command]
pub fn reload_db_config(state: State<'_, AppState>) -> Result<DbConfig, String> {
    let mut store = state.db_config.write().map_err(|_| lock_error())?;
    *store = DbConfigStore::load();
    Ok(store.catalog())
}

fn lock_error() -> String {
    "No se pudo acceder a la configuración de bases de datos.".to_string()
}

/// Ruta de escritura cuando aún no hay archivo cargado:
/// variable de entorno, junto al ejecutable (producción) o `%APPDATA%`.
fn target_path() -> PathBuf {
    if let Some(path) = env_config_path() {
        return path;
    }
    if !cfg!(debug_assertions) {
        if let Some(path) = exe_dir_config_path() {
            return path;
        }
    }
    cache::data_dir().join("db_config.json")
}

/// Ruta de `db_config.json` junto al ejecutable.
fn exe_dir_config_path() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("db_config.json")))
}

/// Ruta forzada por `GASTONOMINAFLOW_DB_CONFIG_FILE`.
fn env_config_path() -> Option<PathBuf> {
    std::env::var("GASTONOMINAFLOW_DB_CONFIG_FILE")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

/// Lee y deserializa `db_config.json`; `None` si falta o es inválido.
fn read_file(path: &Path) -> Option<Vec<DbMapping>> {
    let data = std::fs::read_to_string(path).ok()?;
    if let Ok(map) = serde_json::from_str::<BTreeMap<String, String>>(&data) {
        return Some(
            map.into_iter()
                .map(|(rfc_receptor, name)| DbMapping { rfc_receptor, name })
                .collect(),
        );
    }
    // También se acepta el formato {"entries": [...]}.
    #[derive(Deserialize)]
    struct Wrapper {
        entries: Vec<DbMapping>,
    }
    serde_json::from_str::<Wrapper>(&data)
        .ok()
        .map(|w| w.entries)
}

/// Escribe el mapa plano ordenado por RFC.
fn write_file(path: &Path, map: &BTreeMap<String, String>) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(map)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    std::fs::write(path, json)
}

/// Normaliza RFC y nombre a mayúsculas y elimina espacios.
fn normalize_entries(entries: Vec<DbMapping>) -> BTreeMap<String, String> {
    entries
        .into_iter()
        .map(|entry| {
            (
                entry.rfc_receptor.trim().to_uppercase(),
                entry.name.trim().to_uppercase(),
            )
        })
        .collect()
}

/// Valida el borrador completo antes de guardarlo.
fn validate_entries(entries: Vec<DbMapping>) -> Result<Vec<DbMapping>, String> {
    let mut seen = std::collections::HashSet::new();
    let mut normalized = Vec::with_capacity(entries.len());

    for (index, entry) in entries.into_iter().enumerate() {
        let name = entry.name.trim().to_uppercase();
        let rfc = entry.rfc_receptor.trim().to_uppercase();

        if name.is_empty() {
            return Err(format!(
                "La fila {} no tiene nombre de base de datos.",
                index + 1
            ));
        }
        if rfc.is_empty() {
            return Err(format!("La fila {} ({name}) no tiene RFC receptor.", index + 1));
        }
        if !helpers::is_valid_rfc(&rfc) {
            return Err(format!(
                "El RFC de {name} no es válido (12 o 13 caracteres, sin símbolos)."
            ));
        }
        if !seen.insert(rfc.clone()) {
            return Err(format!("El RFC {rfc} está repetido."));
        }

        normalized.push(DbMapping {
            rfc_receptor: rfc,
            name,
        });
    }

    Ok(normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(rfc: &str, name: &str) -> DbMapping {
        DbMapping {
            rfc_receptor: rfc.into(),
            name: name.into(),
        }
    }

    #[test]
    fn normaliza_y_ordena_entradas() {
        let map = normalize_entries(vec![
            entry("ade140108qi9", " inatelink "),
            entry("AAD131128U36", "adatentik"),
        ]);
        assert_eq!(map.get("ADE140108QI9").map(String::as_str), Some("INATELINK"));
        assert_eq!(map.get("AAD131128U36").map(String::as_str), Some("ADATENTIK"));
        assert_eq!(map.keys().next().map(String::as_str), Some("AAD131128U36"));
    }

    #[test]
    fn resuelve_base_de_datos_por_rfc_emisor() {
        let store = DbConfigStore {
            map: normalize_entries(vec![entry("aad131128u36", "adatentik")]),
            source_path: None,
        };
        assert_eq!(
            store.database_name_for_rfc(" AAD131128U36 ").as_deref(),
            Some("ADATENTIK")
        );
        assert!(store.database_name_for_rfc("OTRO").is_none());
    }

    #[test]
    fn rechaza_rfc_invalido_y_duplicados() {
        assert!(validate_entries(vec![entry("", "BD")]).is_err());
        assert!(validate_entries(vec![entry("ABC", "BD")]).is_err());
        assert!(validate_entries(vec![
            entry("XAXX010101000", "BD1"),
            entry("xaxx010101000", "BD2")
        ])
        .is_err());
    }

    #[test]
    fn carga_y_relee_configuracion() {
        let dir = std::env::temp_dir().join(format!(
            "gastomina_dbconfig_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = dir.join("db_config.json");

        let mut store = DbConfigStore {
            map: BTreeMap::new(),
            source_path: Some(path.clone()),
        };
        let saved = store
            .save(vec![entry("XAXX010101000", "ALT"), entry("ADE140108QI9", "INATELINK")])
            .expect("debe guardar");
        assert_eq!(saved.entries.len(), 2);
        assert!(path.is_file());

        let reloaded = read_file(&path).expect("debe releer");
        assert_eq!(reloaded.len(), 2);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prioriza_el_db_config_junto_al_ejecutable() {
        let dir = std::env::temp_dir().join(format!(
            "gastomina_dbconfig_orden_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let exe_path = dir.join("exe_db_config.json");
        let appdata_path = dir.join("appdata_db_config.json");
        write_file(
            &exe_path,
            &normalize_entries(vec![entry("AAD131128U36", "ADATENTIK")]),
        )
        .unwrap();
        write_file(
            &appdata_path,
            &normalize_entries(vec![entry("ADE140108QI9", "DESA")]),
        )
        .unwrap();

        let store = DbConfigStore::load_from(&[exe_path.clone(), appdata_path.clone()]);
        assert_eq!(
            store.database_name_for_rfc("AAD131128U36").as_deref(),
            Some("ADATENTIK")
        );
        assert!(store.database_name_for_rfc("ADE140108QI9").is_none());

        let fallback = DbConfigStore::load_from(&[dir.join("no_existe.json"), appdata_path]);
        assert_eq!(
            fallback.database_name_for_rfc("ADE140108QI9").as_deref(),
            Some("DESA")
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
