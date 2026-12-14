//! Verificación visual de proveedores (`Prov`).
//!
//! La app consulta, por cada XML de nómina, si el RFC del receptor existe como
//! proveedor en la base de datos que corresponde al RFC emisor. Si existe, el
//! empleado se puede agregar a `Personal`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::time::Duration;

use serde::Serialize;
use tauri::State;
use tiberius::{AuthMethod, Client, Config as TiberiusConfig, EncryptionLevel};
use tokio::net::TcpStream;
use tokio_util::compat::{Compat, TokioAsyncWriteCompatExt};

use crate::commands::nomina_parser::parse_nomina;
use crate::models::validation::{
    ProviderEstado, ProviderLookup, ProviderQuery,
};
use crate::AppState;

pub(crate) type SqlClient = Client<Compat<TcpStream>>;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

fn env_first(keys: &[&str]) -> Option<String> {
    for key in keys {
        if let Ok(value) = std::env::var(key) {
            let value = value.trim();
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

fn env_or(keys: &[&str], default: &str) -> String {
    env_first(keys).unwrap_or_else(|| default.to_string())
}

/// `(local)` y `.` son alias de SQL Server; para TCP se usa `localhost`.
fn normalize_host(value: &str) -> String {
    let host = value.trim();
    if host == "." || host.eq_ignore_ascii_case("(local)") {
        return "localhost".to_string();
    }
    host.to_string()
}

/// Resuelve la contraseña: si es un token Fernet (`gAAAAA...`) se descifra con
/// `FERNET_KEY`; si es texto plano se usa tal cual.
fn resolve_password(raw: &str) -> (String, bool, Option<String>) {
    let value = raw.trim();
    if value.is_empty() {
        return (String::new(), false, None);
    }
    if !value.starts_with("gAAAAA") {
        return (value.to_string(), false, None);
    }

    let Some(key) = env_first(&["FERNET_KEY", "DB_FERNET_KEY", "SQL_SERVER_FERNET_KEY"]) else {
        return (
            String::new(),
            true,
            Some(
                "La contraseña de SQL está cifrada (Fernet) pero falta FERNET_KEY en el .env."
                    .to_string(),
            ),
        );
    };

    match crate::utils::fernet::decrypt(value, &key) {
        Ok(password) => (password, true, None),
        Err(error) => (
            String::new(),
            true,
            Some(format!(
                "No se pudo descifrar la contraseña de SQL con FERNET_KEY: {error}."
            )),
        ),
    }
}

/// Configuración de conexión a SQL Server, leída del `.env`.
pub(crate) struct SqlConfig {
    pub(crate) server: String,
    pub(crate) port: u16,
    pub(crate) user: String,
    pub(crate) password: String,
    pub(crate) password_encrypted: bool,
    pub(crate) password_error: Option<String>,
    pub(crate) trust_server_certificate: bool,
    pub(crate) encryption: String,
}

impl SqlConfig {
    pub(crate) fn from_env() -> Self {
        let raw_password = env_or(
            &[
                "SQL_SERVER_PASS",
                "SQL_SERVER_PASSWORD",
                "DB_PASSWORD",
                "DATABASE_PASSWORD_ENCRYPTED",
                "DATABASE_PASSWORD",
            ],
            "",
        );
        let (password, password_encrypted, password_error) = resolve_password(&raw_password);

        Self {
            server: normalize_host(&env_or(
                &["SQL_SERVER_HOST", "DB_SERVER", "DATABASE_SERVER"],
                "",
            )),
            port: env_first(&["SQL_SERVER_PORT", "DB_PORT", "DATABASE_PORT"])
                .and_then(|v| v.parse().ok())
                .unwrap_or(1433),
            user: env_or(&["SQL_SERVER_USER", "DB_USER", "DATABASE_USER"], ""),
            password,
            password_encrypted,
            password_error,
            trust_server_certificate: env_first(&["SQL_SERVER_TRUST_CERT", "DB_TRUST_CERT"])
                .map(|v| v.eq_ignore_ascii_case("true"))
                .unwrap_or(false),
            encryption: env_or(&["SQL_SERVER_ENCRYPTION", "DB_ENCRYPTION"], "required"),
        }
    }

    pub(crate) fn is_configured(&self) -> bool {
        !self.server.trim().is_empty() && !self.user.trim().is_empty()
    }

    fn encryption_level(&self) -> EncryptionLevel {
        match self.encryption.trim().to_ascii_lowercase().as_str() {
            "off" => EncryptionLevel::Off,
            "not_supported" | "notsupported" | "none" => EncryptionLevel::NotSupported,
            _ => EncryptionLevel::Required,
        }
    }
}

/// Datos de conexión visibles en la interfaz (nunca expone la contraseña).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DbConnectionInfo {
    pub configured: bool,
    pub server: String,
    pub port: u16,
    pub user: String,
    pub has_password: bool,
    pub password_encrypted: bool,
    pub password_error: Option<String>,
    pub encryption: String,
    pub trust_server_certificate: bool,
    /// `.env` de mayor prioridad que se cargó al iniciar.
    pub env_source: Option<String>,
    /// `db_config.json` en uso.
    pub db_config_source: Option<String>,
}

/// Indica a qué servidor SQL apunta la app y qué archivos de configuración usa.
#[tauri::command]
pub fn get_db_connection_info(state: State<'_, AppState>) -> DbConnectionInfo {
    let config = SqlConfig::from_env();
    let db_config_source = state
        .db_config
        .read()
        .ok()
        .and_then(|store| store.catalog().source_path);

    DbConnectionInfo {
        configured: config.is_configured(),
        server: config.server.trim().to_string(),
        port: config.port,
        user: config.user.trim().to_string(),
        has_password: !config.password.is_empty(),
        password_encrypted: config.password_encrypted,
        password_error: config.password_error.clone(),
        encryption: config.encryption.trim().to_string(),
        trust_server_certificate: config.trust_server_certificate,
        env_source: crate::env_source().map(|path| path.to_string_lossy().to_string()),
        db_config_source,
    }
}

pub(crate) async fn connect(config: &SqlConfig, database: &str) -> Result<SqlClient, String> {
    if !config.is_configured() {
        return Err(
            "No hay conexión SQL configurada. Revisa SQL_SERVER_HOST y SQL_SERVER_USER en el .env."
                .to_string(),
        );
    }
    if let Some(error) = &config.password_error {
        return Err(error.clone());
    }

    let mut cfg = TiberiusConfig::new();
    cfg.host(config.server.trim());
    cfg.port(config.port);
    cfg.database(database.trim());
    cfg.authentication(AuthMethod::sql_server(
        config.user.trim(),
        &config.password,
    ));
    cfg.encryption(config.encryption_level());
    if config.trust_server_certificate {
        cfg.trust_cert();
    }

    let tcp = tokio::time::timeout(CONNECT_TIMEOUT, TcpStream::connect(cfg.get_addr()))
        .await
        .map_err(|_| "Tiempo de espera agotado al conectar a SQL Server.".to_string())?
        .map_err(|e| format!("No se pudo conectar a SQL Server: {e}"))?;

    tcp.set_nodelay(true)
        .map_err(|e| format!("No se pudo configurar el socket SQL: {e}"))?;

    let client = tokio::time::timeout(CONNECT_TIMEOUT, Client::connect(cfg, tcp.compat_write()))
        .await
        .map_err(|_| "Tiempo de espera agotado al iniciar sesión en SQL Server.".to_string())?
        .map_err(|e| format!("No se pudo iniciar sesión en SQL Server: {e}"))?;

    Ok(client)
}

/// Lee los proveedores de la base indicada, indexados por RFC.
type ProviderRow = (String, String, Option<String>);

async fn load_providers(client: &mut SqlClient) -> Result<HashMap<String, ProviderRow>, String> {
    let stream = client
        .simple_query(
            "SELECT Proveedor, RFC, Nombre, Proyecto \
             FROM dbo.Prov \
             ORDER BY Proveedor",
        )
        .await
        .map_err(|e| format!("Error consultando dbo.Prov: {e}"))?;

    let rows = stream
        .into_first_result()
        .await
        .map_err(|e| format!("Error leyendo dbo.Prov: {e}"))?;

    let mut by_rfc: HashMap<String, ProviderRow> = HashMap::new();
    for row in rows {
        let Some(rfc) = row.get::<&str, _>("RFC") else {
            continue;
        };
        let key = rfc.trim().to_uppercase();
        if key.is_empty() || by_rfc.contains_key(&key) {
            continue;
        }
        let proveedor = row
            .get::<&str, _>("Proveedor")
            .unwrap_or_default()
            .trim()
            .to_string();
        let nombre = row
            .get::<&str, _>("Nombre")
            .unwrap_or_default()
            .trim()
            .to_string();
        let proyecto = row
            .get::<&str, _>("Proyecto")
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        by_rfc.insert(key, (proveedor, nombre, proyecto));
    }

    Ok(by_rfc)
}

/// Claves de proveedor con al menos un proyecto en `ProvPoyecto`.
///
/// La tabla no existe en todas las bases, por eso se comprueba antes.
async fn load_proyectos(client: &mut SqlClient) -> Result<HashSet<String>, String> {
    let stream = client
        .simple_query(
            "SELECT CASE WHEN OBJECT_ID('dbo.ProvPoyecto') IS NULL THEN 0 ELSE 1 END AS Existe",
        )
        .await
        .map_err(|e| format!("Error consultando ProvPoyecto: {e}"))?;

    let rows = stream
        .into_first_result()
        .await
        .map_err(|e| format!("Error leyendo ProvPoyecto: {e}"))?;

    let existe = rows
        .first()
        .and_then(|row| row.get::<i32, _>("Existe"))
        .unwrap_or(0);
    if existe == 0 {
        return Ok(HashSet::new());
    }

    let stream = client
        .simple_query("SELECT Proveedor FROM dbo.ProvPoyecto")
        .await
        .map_err(|e| format!("Error consultando dbo.ProvPoyecto: {e}"))?;

    let rows = stream
        .into_first_result()
        .await
        .map_err(|e| format!("Error leyendo dbo.ProvPoyecto: {e}"))?;

    let mut claves = HashSet::new();
    for row in rows {
        if let Some(clave) = row.get::<&str, _>("Proveedor") {
            let clave = clave.trim();
            if !clave.is_empty() {
                claves.insert(clave.to_string());
            }
        }
    }

    Ok(claves)
}

/// Conceptos existentes en `Concepto` para el módulo `GAS`.
async fn load_conceptos(client: &mut SqlClient) -> Result<HashSet<String>, String> {
    let stream = client
        .simple_query("SELECT Concepto FROM dbo.Concepto WHERE Modulo = 'GAS'")
        .await
        .map_err(|e| format!("Error consultando dbo.Concepto: {e}"))?;

    let rows = stream
        .into_first_result()
        .await
        .map_err(|e| format!("Error leyendo dbo.Concepto: {e}"))?;

    let mut conceptos = HashSet::new();
    for row in rows {
        if let Some(concepto) = row.get::<&str, _>("Concepto") {
            let concepto = concepto.trim();
            if !concepto.is_empty() {
                conceptos.insert(concepto.to_string());
            }
        }
    }

    Ok(conceptos)
}

/// Conceptos del XML que no existen en la tabla `Concepto`.
fn conceptos_faltantes(ruta: &str, existentes: &HashSet<String>) -> Vec<String> {
    let Ok(nomina) = parse_nomina(Path::new(ruta)) else {
        return Vec::new();
    };

    let mut conceptos: Vec<String> = nomina
        .datos
        .percepciones
        .iter()
        .map(|p| p.concepto.trim().to_string())
        .chain(
            nomina
                .datos
                .deducciones
                .iter()
                .map(|d| d.concepto.trim().to_string()),
        )
        .filter(|concepto| !concepto.is_empty())
        .collect();

    conceptos.sort();
    conceptos.dedup();
    conceptos
        .into_iter()
        .filter(|concepto| !existentes.contains(concepto))
        .collect()
}

/// UUIDs ya procesados en la tabla de control (si existe).
async fn load_procesados(client: &mut SqlClient) -> Result<HashSet<String>, String> {
    let stream = client
        .simple_query(
            "SELECT CASE WHEN OBJECT_ID('dbo.GastoNominaXML') IS NULL THEN 0 ELSE 1 END AS Existe",
        )
        .await
        .map_err(|e| format!("Error consultando GastoNominaXML: {e}"))?;

    let rows = stream
        .into_first_result()
        .await
        .map_err(|e| format!("Error leyendo GastoNominaXML: {e}"))?;

    let existe = rows
        .first()
        .and_then(|row| row.get::<i32, _>("Existe"))
        .unwrap_or(0);
    if existe == 0 {
        return Ok(HashSet::new());
    }

    let stream = client
        .simple_query("SELECT UUID FROM dbo.GastoNominaXML")
        .await
        .map_err(|e| format!("Error consultando GastoNominaXML: {e}"))?;

    let rows = stream
        .into_first_result()
        .await
        .map_err(|e| format!("Error leyendo GastoNominaXML: {e}"))?;

    let mut procesados = HashSet::new();
    for row in rows {
        if let Some(uuid) = row.get::<&str, _>("UUID") {
            let uuid = uuid.trim().to_uppercase();
            if !uuid.is_empty() {
                procesados.insert(uuid);
            }
        }
    }

    Ok(procesados)
}

fn sin_configuracion(query: ProviderQuery, database: Option<String>, mensaje: &str) -> ProviderLookup {
    ProviderLookup {
        uuid: query.uuid,
        ruta_xml: query.ruta_xml,
        estado: ProviderEstado::SinConfiguracion,
        proveedor: None,
        rfc_proveedor: None,
        nombre_proveedor: None,
        proyecto: None,
        sin_proyecto: false,
        procesado: false,
        conceptos_faltantes: Vec::new(),
        database_name: database,
        mensaje: Some(mensaje.to_string()),
    }
}

fn error_lookup(query: ProviderQuery, database: Option<String>, mensaje: String) -> ProviderLookup {
    ProviderLookup {
        uuid: query.uuid,
        ruta_xml: query.ruta_xml,
        estado: ProviderEstado::Error,
        proveedor: None,
        rfc_proveedor: None,
        nombre_proveedor: None,
        proyecto: None,
        sin_proyecto: false,
        procesado: false,
        conceptos_faltantes: Vec::new(),
        database_name: database,
        mensaje: Some(mensaje),
    }
}

/// Consulta `Prov` para cada XML.
///
/// La base se resuelve con el RFC emisor usando `db_config.json`.
#[tauri::command]
pub async fn lookup_providers(
    state: State<'_, AppState>,
    queries: Vec<ProviderQuery>,
) -> Result<Vec<ProviderLookup>, String> {
    if queries.is_empty() {
        return Ok(Vec::new());
    }

    let config = SqlConfig::from_env();
    let mut results = Vec::with_capacity(queries.len());
    let mut by_db: BTreeMap<String, Vec<ProviderQuery>> = BTreeMap::new();

    {
        let store = state
            .db_config
            .read()
            .map_err(|_| "No se pudo leer la configuración de bases de datos.".to_string())?;

        for query in queries {
            match store.database_name_for_rfc(&query.rfc_emisor) {
                Some(database) => by_db.entry(database).or_default().push(query),
                None => {
                    let mensaje = format!(
                        "No hay base de datos configurada para el RFC emisor '{}'.",
                        query.rfc_emisor
                    );
                    results.push(sin_configuracion(query, None, &mensaje));
                }
            }
        }
    }

    if !config.is_configured() {
        for (database, group) in by_db {
            for query in group {
                let mensaje = format!(
                    "No hay conexión SQL configurada. Revisa SQL_SERVER_HOST, SQL_SERVER_USER y SQL_SERVER_PASS en el .env para la base {database}."
                );
                results.push(sin_configuracion(query, Some(database.clone()), &mensaje));
            }
        }
        return Ok(results);
    }

    for (database, group) in by_db {
        match connect(&config, &database).await {
            Ok(mut client) => match load_providers(&mut client).await {
                Ok(by_rfc) => {
                    let con_proyecto = load_proyectos(&mut client).await.unwrap_or_default();
                    let procesados = load_procesados(&mut client).await.unwrap_or_default();
                    let conceptos = load_conceptos(&mut client).await.unwrap_or_default();
                    for query in group {
                        let rfc = query.rfc_receptor.trim().to_uppercase();
                        let procesado = procesados
                            .contains(&query.uuid.trim().to_uppercase());
                        let faltantes = conceptos_faltantes(&query.ruta_xml, &conceptos);
                        match by_rfc.get(&rfc) {
                            Some((proveedor, nombre, proyecto)) => {
                                let tiene_proyecto =
                                    proyecto.is_some() || con_proyecto.contains(proveedor);
                                results.push(ProviderLookup {
                                    uuid: query.uuid,
                                    ruta_xml: query.ruta_xml,
                                    estado: ProviderEstado::PorAgregar,
                                    proveedor: Some(proveedor.clone()),
                                    rfc_proveedor: Some(rfc),
                                    nombre_proveedor: Some(nombre.clone()),
                                    proyecto: proyecto.clone(),
                                    sin_proyecto: !tiene_proyecto,
                                    procesado,
                                    conceptos_faltantes: faltantes.clone(),
                                    database_name: Some(database.clone()),
                                    mensaje: None,
                                });
                            }
                            None => {
                                let mensaje = format!(
                                    "No se encontró el RFC {rfc} en dbo.Prov."
                                );
                                results.push(ProviderLookup {
                                    uuid: query.uuid,
                                    ruta_xml: query.ruta_xml,
                                    estado: ProviderEstado::SinProveedor,
                                    proveedor: None,
                                    rfc_proveedor: None,
                                    nombre_proveedor: None,
                                    proyecto: None,
                                    sin_proyecto: false,
                                    procesado,
                                    conceptos_faltantes: faltantes,
                                    database_name: Some(database.clone()),
                                    mensaje: Some(mensaje),
                                });
                            }
                        }
                    }
                }
                Err(error) => {
                    for query in group {
                        results.push(error_lookup(
                            query,
                            Some(database.clone()),
                            error.clone(),
                        ));
                    }
                }
            },
            Err(error) => {
                for query in group {
                    results.push(error_lookup(
                        query,
                        Some(database.clone()),
                        error.clone(),
                    ));
                }
            }
        }
    }

    Ok(results)
}
