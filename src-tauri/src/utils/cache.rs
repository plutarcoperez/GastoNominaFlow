use std::path::PathBuf;

/// Directorio de datos de la aplicación donde se guardan cachés y configuración.
pub fn data_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata).join("GastoNominaFlow");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".local/share/gastonominaflow");
    }
    std::env::temp_dir().join("gastonominaflow")
}

/// Ruta del archivo JSON con el caché persistente de validaciones SAT.
pub fn sat_cache_file() -> PathBuf {
    data_dir().join("sat_cache.json")
}
