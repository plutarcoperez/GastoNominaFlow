use std::path::{Path, PathBuf};
use std::sync::Mutex;

use regex::Regex;
use std::sync::OnceLock;

/// Convierte un atributo opcional a `f64`, devolviendo `0.0` si falta o no
/// puede interpretarse.
pub fn num(value: Option<&str>) -> f64 {
    value
        .and_then(|v| v.trim().parse::<f64>().ok())
        .unwrap_or(0.0)
}

/// Igual que [`num`] pero conserva el `Option` (útil para campos opcionales).
pub fn opt_num(value: Option<&str>) -> Option<f64> {
    value.and_then(|v| v.trim().parse::<f64>().ok())
}

/// Comprueba el formato básico de un RFC mexicano (persona física o moral).
pub fn is_valid_rfc(rfc: &str) -> bool {
    let rfc = rfc.trim().to_uppercase();
    if rfc.len() != 12 && rfc.len() != 13 {
        return false;
    }
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"^[A-ZÑ&]{3,4}\d{6}[A-Z0-9]{3}$").expect("regex RFC inválida")
    });
    re.is_match(&rfc)
}

/// Nombre de archivo completo (con extensión) o cadena vacía.
pub fn file_name(path: &Path) -> String {
    path.file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_string()
}

/// Resultado de recorrer recursivamente un árbol de carpetas.
pub struct FolderScan {
    /// Archivos `.xml` encontrados (orden determinista).
    pub xml_files: Vec<PathBuf>,
    /// Número de subcarpetas dentro de la raíz (la raíz no se cuenta).
    pub subfolders: usize,
}

/// Caché del último escaneo de carpeta.
///
/// El frontend llama a `get_folder_preview` justo antes de `process_folder`
/// sobre la misma ruta; guardar aquí el resultado evita recorrer el disco dos
/// veces. Es una caché de un solo elemento porque el flujo es secuencial.
#[derive(Default)]
pub struct ScanCache {
    last: Mutex<Option<(String, FolderScan)>>,
}

impl ScanCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Guarda el resultado del escaneo de `folder`.
    pub fn store(&self, folder: String, scan: FolderScan) {
        if let Ok(mut guard) = self.last.lock() {
            *guard = Some((folder, scan));
        }
    }

    /// Recupera (y consume) el escaneo de `folder` si coincide con el último.
    pub fn take(&self, folder: &str) -> Option<FolderScan> {
        let mut guard = self.last.lock().ok()?;
        match guard.as_ref() {
            Some((cached, _)) if cached == folder => guard.take().map(|(_, scan)| scan),
            _ => None,
        }
    }
}

/// Recorre **recursivamente** `dir` en busca de archivos `.xml`.
///
/// No sigue enlaces simbólicos (evita ciclos) y omite entradas ocultas y
/// carpetas de sistema de Windows.
pub fn scan_folder(dir: &Path) -> FolderScan {
    let mut xml_files: Vec<PathBuf> = Vec::new();
    let mut subfolders: usize = 0;

    let walker = walkdir::WalkDir::new(dir)
        .follow_links(false)
        .into_iter()
        .filter_entry(|entry| !is_ignored(entry));

    for entry in walker.filter_map(Result::ok) {
        if entry.depth() == 0 {
            continue; // la raíz no cuenta como subcarpeta
        }
        let file_type = entry.file_type();
        if file_type.is_dir() {
            subfolders += 1;
            continue;
        }
        if !file_type.is_file() {
            continue;
        }
        if extension_lower(entry.path()).as_deref() == Some("xml") {
            xml_files.push(entry.path().to_path_buf());
        }
    }

    xml_files.sort();
    FolderScan {
        xml_files,
        subfolders,
    }
}

fn extension_lower(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
}

/// Ignora entradas ocultas (`.`/`$`) y carpetas de sistema. La raíz nunca se
/// ignora, aunque su nombre empiece con punto.
fn is_ignored(entry: &walkdir::DirEntry) -> bool {
    if entry.depth() == 0 {
        return false;
    }
    let name = entry.file_name().to_string_lossy();
    if name.starts_with('.') || name.starts_with('$') {
        return true;
    }
    entry.file_type().is_dir() && name.eq_ignore_ascii_case("System Volume Information")
}

/// Normaliza el `Total` de un CFDI para la "expresión impresa" que se envía al
/// SAT: elimina separadores de miles, símbolos de moneda y espacios, y limita a
/// 6 decimales (máximo aceptado por el SAT).
pub fn sanitize_total(value: &str) -> String {
    let cleaned: String = value
        .trim()
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    if cleaned.is_empty() {
        return String::new();
    }
    match cleaned.split_once('.') {
        Some((int, dec)) if dec.len() > 6 => format!("{int}.{}", &dec[..6]),
        _ => cleaned,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valida_rfc() {
        assert!(is_valid_rfc("GAFO850101HDF"));
        assert!(is_valid_rfc("XAXX010101000"));
        assert!(!is_valid_rfc("ABC"));
        assert!(!is_valid_rfc(""));
    }

    #[test]
    fn parsea_numeros_seguro() {
        assert_eq!(num(Some(" 16.50 ")), 16.5);
        assert_eq!(num(None), 0.0);
        assert_eq!(num(Some("abc")), 0.0);
        assert_eq!(opt_num(Some("2.5")), Some(2.5));
        assert_eq!(opt_num(Some("x")), None);
    }

    #[test]
    fn conserva_el_total_crudo() {
        assert_eq!(sanitize_total("11600.00"), "11600.00");
        assert_eq!(sanitize_total(" 1,234.50 "), "1234.50");
        assert_eq!(sanitize_total("$1,000.00"), "1000.00");
    }

    #[test]
    fn limita_el_total_a_seis_decimales() {
        assert_eq!(sanitize_total("10.123456789"), "10.123456");
        assert_eq!(sanitize_total(""), "");
    }

    #[test]
    fn escanea_carpetas_recursivamente() {
        let base = std::env::temp_dir().join(format!("gastomina_scan_{}", std::process::id()));
        std::fs::remove_dir_all(&base).ok();
        let sub = base.join("enero");
        let hidden = base.join(".cache");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::create_dir_all(&hidden).unwrap();

        std::fs::write(base.join("a.xml"), "<x/>").unwrap();
        std::fs::write(base.join("nota.txt"), "x").unwrap();
        std::fs::write(sub.join("b.xml"), "<x/>").unwrap();
        std::fs::write(hidden.join("c.xml"), "<x/>").unwrap();

        let scan = scan_folder(&base);
        assert_eq!(scan.xml_files.len(), 2, "debe ignorar la carpeta oculta");
        assert_eq!(scan.subfolders, 1, "solo `enero` cuenta como subcarpeta");

        std::fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn cache_reutiliza_el_escaneo_de_la_misma_carpeta() {
        let cache = ScanCache::new();
        let scan = FolderScan {
            xml_files: vec![PathBuf::from("a.xml")],
            subfolders: 2,
        };
        cache.store("C:/x".into(), scan);

        assert!(cache.take("C:/otra").is_none());
        let taken = cache.take("C:/x").expect("misma carpeta reutiliza");
        assert_eq!(taken.subfolders, 2);
        assert!(cache.take("C:/x").is_none(), "el escaneo se consume");
    }
}
