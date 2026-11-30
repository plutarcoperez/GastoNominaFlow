use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use chrono::{DateTime, Duration as ChronoDuration, Utc};
use rand::Rng;
use roxmltree::Document;
use serde::{Deserialize, Serialize};

use crate::models::sat_response::SatValidationResult;
use crate::models::validation::{SatStatus, SatValidation};
use crate::utils::cache;
use crate::utils::helpers;

/// Modo de validación de vigencia.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SatMode {
    Mock,
    Real,
}

impl SatMode {
    pub fn from_str(value: &str) -> Self {
        match value.trim().to_lowercase().as_str() {
            "real" => SatMode::Real,
            _ => SatMode::Mock,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            SatMode::Mock => "mock",
            SatMode::Real => "real",
        }
    }

    /// Clave de caché que separa los resultados por modo (mock/real).
    pub fn cache_key(&self, uuid: &str) -> String {
        format!("{}:{}", self.as_str(), uuid)
    }
}

/// Configuración del validador SAT, cargada desde variables de entorno.
#[derive(Debug, Clone)]
pub struct SatConfig {
    pub mode: SatMode,
    pub service_url: String,
    pub timeout_ms: u64,
    pub max_retries: u32,
    pub max_concurrency: usize,
    pub ttl_default_hours: i64,
    pub ttl_canceled_hours: i64,
    pub ttl_error_hours: i64,
}

impl Default for SatConfig {
    fn default() -> Self {
        Self {
            mode: SatMode::Mock,
            service_url:
                "https://consultaqr.facturaelectronica.sat.gob.mx/ConsultaCFDIService.svc"
                    .to_string(),
            timeout_ms: 15_000,
            max_retries: 3,
            max_concurrency: 8,
            ttl_default_hours: 24,
            ttl_canceled_hours: 168,
            ttl_error_hours: 1,
        }
    }
}

impl SatConfig {
    pub fn from_env() -> Self {
        let mut cfg = SatConfig::default();
        if let Ok(mode) = std::env::var("SAT_VALIDATION_MODE") {
            cfg.mode = SatMode::from_str(&mode);
        }
        if let Ok(url) = std::env::var("SAT_SERVICE_URL") {
            if !url.trim().is_empty() {
                cfg.service_url = url.trim().to_string();
            }
        }
        if let Ok(v) = std::env::var("SAT_API_TIMEOUT") {
            if let Ok(n) = v.parse() {
                cfg.timeout_ms = n;
            }
        }
        if let Ok(v) = std::env::var("SAT_API_MAX_RETRIES") {
            if let Ok(n) = v.parse() {
                cfg.max_retries = n;
            }
        }
        if let Ok(v) = std::env::var("SAT_MAX_CONCURRENCY") {
            if let Ok(n) = v.parse::<usize>() {
                cfg.max_concurrency = n.clamp(1, 32);
            }
        }
        if let Ok(v) = std::env::var("SAT_CACHE_HOURS") {
            if let Ok(n) = v.parse() {
                cfg.ttl_default_hours = n;
            }
        }
        if let Ok(v) = std::env::var("SAT_CACHE_CANCELED_HOURS") {
            if let Ok(n) = v.parse() {
                cfg.ttl_canceled_hours = n;
            }
        }
        if let Ok(v) = std::env::var("SAT_CACHE_ERROR_HOURS") {
            if let Ok(n) = v.parse() {
                cfg.ttl_error_hours = n;
            }
        }
        cfg
    }

    /// TTL correspondiente al estado del resultado.
    pub fn ttl_for(&self, status: SatStatus) -> i64 {
        match status {
            SatStatus::Cancelado => self.ttl_canceled_hours,
            SatStatus::Error => self.ttl_error_hours,
            _ => self.ttl_default_hours,
        }
        .max(1)
    }
}

/// Entrada del caché persistente: validación + momento de guardado + TTL.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct CacheEntry {
    validation: SatValidation,
    stored_at: DateTime<Utc>,
    ttl_hours: i64,
}

/// Caché de resultados de validación por UUID, persistido en disco como JSON.
pub struct SatCache {
    inner: Mutex<HashMap<String, CacheEntry>>,
    path: PathBuf,
}

impl SatCache {
    pub fn new() -> Self {
        Self::with_path(cache::sat_cache_file())
    }

    pub fn with_path(path: PathBuf) -> Self {
        let mut inner: HashMap<String, CacheEntry> = HashMap::new();
        if let Ok(data) = std::fs::read_to_string(&path) {
            if let Ok(map) = serde_json::from_str::<HashMap<String, CacheEntry>>(&data) {
                let now = Utc::now();
                for (key, entry) in map {
                    if now - entry.stored_at < ChronoDuration::hours(entry.ttl_hours.max(1)) {
                        inner.insert(key, entry);
                    }
                }
            }
        }
        Self {
            inner: Mutex::new(inner),
            path,
        }
    }

    pub fn get(&self, key: &str) -> Option<SatValidation> {
        let guard = self.inner.lock().ok()?;
        let entry = guard.get(key)?;
        if Utc::now() - entry.stored_at < ChronoDuration::hours(entry.ttl_hours.max(1)) {
            Some(entry.validation.clone())
        } else {
            None
        }
    }

    pub fn put(&self, key: &str, validation: SatValidation, ttl_hours: i64) {
        let mut guard = match self.inner.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        guard.insert(
            key.to_string(),
            CacheEntry {
                validation,
                stored_at: Utc::now(),
                ttl_hours: ttl_hours.max(1),
            },
        );

        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match serde_json::to_string_pretty(&*guard) {
            Ok(json) => {
                if let Err(e) = std::fs::write(&self.path, json) {
                    log::warn!("No se pudo escribir el caché SAT en disco: {e}");
                }
            }
            Err(e) => log::warn!("No se pudo serializar el caché SAT: {e}"),
        }
    }
}

impl Default for SatCache {
    fn default() -> Self {
        Self::new()
    }
}

/// Núcleo compartido por el procesamiento de carpetas y la validación manual:
/// decide mock/real según la configuración.
pub async fn validate_with_config(
    rfc_emisor: &str,
    rfc_receptor: &str,
    total: &str,
    uuid: &str,
    config: &SatConfig,
) -> SatValidationResult {
    match config.mode {
        SatMode::Mock => mock_validation(uuid).await,
        SatMode::Real => real_validation(rfc_emisor, rfc_receptor, total, uuid, config).await,
    }
}

/// Valida la vigencia de un CFDI contra el WebService del SAT.
#[tauri::command]
pub async fn validate_nomina_with_sat(
    rfc_emisor: String,
    rfc_receptor: String,
    total: String,
    uuid: String,
) -> Result<SatValidationResult, String> {
    let config = SatConfig::from_env();
    Ok(validate_with_config(&rfc_emisor, &rfc_receptor, &total, &uuid, &config).await)
}

/// Genera un resultado simulado con latencia realista (200-800 ms) y una
/// distribución ponderada para probar todos los estados de la interfaz.
async fn mock_validation(uuid: &str) -> SatValidationResult {
    let delay = rand::thread_rng().gen_range(200..=800);
    tokio::time::sleep(Duration::from_millis(delay)).await;

    let roll = rand::thread_rng().gen_range(0..100);
    let (status, message) = match roll {
        0..=69 => (SatStatus::Vigente, "Comprobante vigente (simulado)"),
        70..=89 => (SatStatus::Cancelado, "Comprobante cancelado (simulado)"),
        90..=94 => (SatStatus::Error, "Servicio no disponible (simulado)"),
        _ => (SatStatus::NoEncontrado, "Comprobante no encontrado (simulado)"),
    };
    log::info!("SAT(mock) {} -> {}", uuid, status.as_str());

    SatValidationResult {
        uuid: uuid.to_string(),
        status,
        estado_sat: message.to_string(),
        es_cancelable: None,
        is_mock: true,
        checked_at: Utc::now().to_rfc3339(),
    }
}

/// Consulta real al servicio SOAP del SAT (ConsultaCFDIService).
async fn real_validation(
    rfc_emisor: &str,
    rfc_receptor: &str,
    total: &str,
    uuid: &str,
    config: &SatConfig,
) -> SatValidationResult {
    let total = helpers::sanitize_total(total);
    let expresion = format!("?re={rfc_emisor}&rr={rfc_receptor}&tt={total}&id={uuid}");
    let envelope = build_envelope(&expresion);

    let client = match reqwest::Client::builder()
        .timeout(Duration::from_millis(config.timeout_ms))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            return error_result(
                uuid.to_string(),
                &format!("Error SAT: no se pudo crear el cliente HTTP: {e}"),
            )
        }
    };

    let action = "http://tempuri.org/IConsultaCFDIService/Consulta";
    let mut attempt = 0;
    let mut last_error = String::new();

    log::debug!(
        "SAT(real) consultando {} para {} -> {}",
        config.service_url,
        uuid,
        expresion
    );

    while attempt < config.max_retries.max(1) {
        attempt += 1;
        let response = client
            .post(&config.service_url)
            // El SAT es un servicio SOAP 1.1 (basicHttpBinding).
            .header("Content-Type", "text/xml; charset=utf-8")
            .header("SOAPAction", format!("\"{action}\""))
            .body(envelope.clone())
            .send()
            .await;

        match response {
            Ok(resp) => {
                let status = resp.status();
                match resp.text().await {
                    Ok(body) => {
                        if !status.is_success() {
                            return error_result(
                                uuid.to_string(),
                                &format!(
                                    "Error SAT (HTTP {}): {}",
                                    status.as_u16(),
                                    snippet(&body)
                                ),
                            );
                        }
                        return parse_soap_response(uuid, &body);
                    }
                    Err(e) => last_error = format!("Error SAT: error leyendo la respuesta: {e}"),
                }
            }
            Err(e) => last_error = format!("Error de conexión con el SAT: {e}"),
        }

        // Backoff exponencial: 500ms, 1000ms, 2000ms...
        let backoff = 500u64 * 2u64.pow(attempt.saturating_sub(1));
        log::warn!(
            "SAT(real) intento {} falló para {}: {}. Reintentando en {}ms",
            attempt,
            uuid,
            last_error,
            backoff
        );
        tokio::time::sleep(Duration::from_millis(backoff)).await;
    }

    error_result(
        uuid.to_string(),
        &format!("Error de conexión con el SAT (reintentos agotados): {last_error}"),
    )
}

fn snippet(body: &str) -> String {
    let trimmed = body.trim();
    let mut out: String = trimmed.chars().take(200).collect();
    if trimmed.chars().count() > 200 {
        out.push('…');
    }
    out
}

fn error_result(uuid: String, message: &str) -> SatValidationResult {
    SatValidationResult {
        uuid,
        status: SatStatus::Error,
        estado_sat: message.to_string(),
        es_cancelable: None,
        is_mock: false,
        checked_at: Utc::now().to_rfc3339(),
    }
}

fn build_envelope(expresion: &str) -> String {
    let escaped = expresion
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<soap:Envelope xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:xsd="http://www.w3.org/2001/XMLSchema" xmlns:soap="http://schemas.xmlsoap.org/soap/envelope/">
  <soap:Body>
    <Consulta xmlns="http://tempuri.org/">
      <expresionImpresa>{escaped}</expresionImpresa>
    </Consulta>
  </soap:Body>
</soap:Envelope>"#
    )
}

/// Interpreta la respuesta SOAP del SAT y extrae estado y cancelabilidad.
fn parse_soap_response(uuid: &str, body: &str) -> SatValidationResult {
    log::debug!("SAT respuesta cruda ({} bytes): {}", body.len(), snippet(body));

    if body.trim().is_empty() {
        return error_result(
            uuid.to_string(),
            "Error SAT: el servicio respondió con un cuerpo vacío (posible proxy, redirección o servicio caído)",
        );
    }

    let doc = match Document::parse(body) {
        Ok(d) => d,
        Err(e) => {
            return error_result(
                uuid.to_string(),
                &format!(
                    "Error SAT: respuesta no reconocida ({e}): {}",
                    snippet(body)
                ),
            )
        }
    };

    let get = |name: &str| -> Option<String> {
        doc.descendants()
            .find(|n| n.is_element() && n.tag_name().name() == name)
            .and_then(|n| n.text())
            .map(|t| t.trim().to_string())
    };

    if let Some(fault) = get("faultstring") {
        return error_result(uuid.to_string(), &format!("Error SAT: {fault}"));
    }

    let estado = get("Estado").unwrap_or_default();
    let codigo = get("CodigoEstatus");
    let es_cancelable = get("EsCancelable");

    let status = match estado.to_lowercase().as_str() {
        "vigente" => SatStatus::Vigente,
        "cancelado" => SatStatus::Cancelado,
        _ => SatStatus::NoEncontrado,
    };

    SatValidationResult {
        uuid: uuid.to_string(),
        status,
        estado_sat: describe_status(codigo.as_deref(), &estado),
        es_cancelable,
        is_mock: false,
        checked_at: Utc::now().to_rfc3339(),
    }
}

/// Traduce el `CodigoEstatus` del SAT a un mensaje legible para el usuario.
fn describe_status(codigo: Option<&str>, estado: &str) -> String {
    let Some(codigo) = codigo else {
        return estado.to_string();
    };
    if codigo.trim().is_empty() {
        return estado.to_string();
    }
    let lower = codigo.to_lowercase();
    if lower.contains("601") {
        return "Formato de expresión impresa inválido".to_string();
    }
    if lower.contains("602")
        || lower.contains("603")
        || lower.contains("604")
        || lower.contains("no encontrado")
    {
        return "Comprobante no encontrado".to_string();
    }
    codigo.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_result(status: SatStatus) -> SatValidation {
        SatValidation {
            status,
            message: Some("prueba".into()),
            is_mock: false,
            checked_at: Utc::now().to_rfc3339(),
            es_cancelable: None,
        }
    }

    #[test]
    fn ttl_depende_del_estado() {
        let cfg = SatConfig::default();
        assert_eq!(cfg.ttl_for(SatStatus::Vigente), 24);
        assert_eq!(cfg.ttl_for(SatStatus::Cancelado), 168);
        assert_eq!(cfg.ttl_for(SatStatus::Error), 1);
        assert_eq!(cfg.ttl_for(SatStatus::NoEncontrado), 24);
    }

    #[test]
    fn cache_persiste_y_recarga() {
        let path = std::env::temp_dir().join("gastomina_test_sat_cache.json");
        let _ = std::fs::remove_file(&path);

        let cache = SatCache::with_path(path.clone());
        cache.put("mock:abc-123", sample_result(SatStatus::Vigente), 24);

        let reopened = SatCache::with_path(path.clone());
        let cached = reopened.get("mock:abc-123").expect("resultado en disco");
        assert_eq!(cached.status, SatStatus::Vigente);
        assert!(reopened.get("inexistente").is_none());

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn parsea_respuesta_vigente_del_sat() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope">
  <s:Body>
    <ConsultaResponse xmlns="http://tempuri.org/">
      <ConsultaResult>
        <a:CodigoEstatus xmlns:a="http://schemas.datacontract.org/2004/07/SAT.ConsultaCFDIService.WCF">S - Comprobante obtenido satisfactoriamente.</a:CodigoEstatus>
        <a:Estado xmlns:a="http://schemas.datacontract.org/2004/07/SAT.ConsultaCFDIService.WCF">Vigente</a:Estado>
        <a:EsCancelable xmlns:a="http://schemas.datacontract.org/2004/07/SAT.ConsultaCFDIService.WCF">Cancelable con aceptación</a:EsCancelable>
      </ConsultaResult>
    </ConsultaResponse>
  </s:Body>
</s:Envelope>"#;

        let result = parse_soap_response("UUID-1", xml);
        assert_eq!(result.status, SatStatus::Vigente);
        assert_eq!(result.uuid, "UUID-1");
        assert!(result.estado_sat.contains("obtenido"));
    }

    #[test]
    fn envelope_usa_soap_1_1_y_escapa_la_expresion() {
        let xml = build_envelope("?re=XAXX010101000&rr=GAFO850101HDF&tt=11600.00&id=U1");
        assert!(xml.contains("http://schemas.xmlsoap.org/soap/envelope/"));
        assert!(xml.contains(
            "?re=XAXX010101000&amp;rr=GAFO850101HDF&amp;tt=11600.00&amp;id=U1"
        ));
    }

    #[test]
    fn cuerpo_vacio_es_error_descriptivo() {
        let result = parse_soap_response("UUID-3", "");
        assert_eq!(result.status, SatStatus::Error);
        assert!(result.estado_sat.contains("cuerpo vacío"));
    }
}
