//! Verificación visual de proveedores (`Prov`) y personal (`Personal`).
//!
//! La app consulta, por cada XML de nómina, si el RFC del receptor existe como
//! proveedor en la base de datos que corresponde al RFC emisor. También revisa
//! si ya existe en `Personal` para saber si se va a agregar o si ya está.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Duration;

use tauri::State;
use tiberius::{AuthMethod, Client, Config as TiberiusConfig, EncryptionLevel};
use tokio::net::TcpStream;
use tokio_util::compat::{Compat, TokioAsyncWriteCompatExt};

use crate::models::validation::{
    ProviderEstado, ProviderLookup, ProviderQuery,
};
use crate::AppState;

type SqlClient = Client<Compat<TcpStream>>;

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

/// Configuración de conexión a SQL Server, leída del `.env`.
struct SqlConfig {
    server: String,
    port: u16,
    user: String,
    password: String,
    trust_server_certificate: bool,
    encryption: String,
}

impl SqlConfig {
    fn from_env() -> Self {
        Self {
            server: env_or(&["SQL_SERVER_HOST", "DB_SERVER"], ""),
            port: env_first(&["SQL_SERVER_PORT", "DB_PORT"])
                .and_then(|v| v.parse().ok())
                .unwrap_or(1433),
            user: env_or(&["SQL_SERVER_USER", "DB_USER"], ""),
            password: env_or(
                &["SQL_SERVER_PASS", "SQL_SERVER_PASSWORD", "DB_PASSWORD"],
                "",
            ),
            trust_server_certificate: env_first(&["SQL_SERVER_TRUST_CERT", "DB_TRUST_CERT"])
                .map(|v| v.eq_ignore_ascii_case("true"))
                .unwrap_or(false),
            encryption: env_or(&["SQL_SERVER_ENCRYPTION", "DB_ENCRYPTION"], "required"),
        }
    }

    fn is_configured(&self) -> bool {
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

async fn connect(config: &SqlConfig, database: &str) -> Result<SqlClient, String> {
    if !config.is_configured() {
        return Err(
            "No hay conexión SQL configurada. Revisa SQL_SERVER_HOST y SQL_SERVER_USER en el .env."
                .to_string(),
        );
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

/// Lee los proveedores y las claves de Personal de la base indicada.
async fn load_data(
    client: &mut SqlClient,
) -> Result<(HashMap<String, (String, String)>, HashSet<String>), String> {
    let stream = client
        .simple_query(
            "SELECT Proveedor, RFC, Nombre \
             FROM dbo.Prov \
             WHERE Tipo = 'Proveedor' \
             ORDER BY Proveedor",
        )
        .await
        .map_err(|e| format!("Error consultando dbo.Prov: {e}"))?;

    let rows = stream
        .into_first_result()
        .await
        .map_err(|e| format!("Error leyendo dbo.Prov: {e}"))?;

    let mut by_rfc: HashMap<String, (String, String)> = HashMap::new();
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
        by_rfc.insert(key, (proveedor, nombre));
    }

    let stream = client
        .simple_query("SELECT Personal FROM dbo.Personal")
        .await
        .map_err(|e| format!("Error consultando dbo.Personal: {e}"))?;

    let rows = stream
        .into_first_result()
        .await
        .map_err(|e| format!("Error leyendo dbo.Personal: {e}"))?;

    let mut personal = HashSet::new();
    for row in rows {
        if let Some(clave) = row.get::<&str, _>("Personal") {
            let clave = clave.trim();
            if !clave.is_empty() {
                personal.insert(clave.to_string());
            }
        }
    }

    Ok((by_rfc, personal))
}

fn sin_configuracion(query: ProviderQuery, database: Option<String>, mensaje: &str) -> ProviderLookup {
    ProviderLookup {
        uuid: query.uuid,
        ruta_xml: query.ruta_xml,
        estado: ProviderEstado::SinConfiguracion,
        proveedor: None,
        rfc_proveedor: None,
        nombre_proveedor: None,
        personal_existe: None,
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
        personal_existe: None,
        database_name: database,
        mensaje: Some(mensaje),
    }
}

/// Consulta `Prov` y `Personal` para cada XML.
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
            Ok(mut client) => match load_data(&mut client).await {
                Ok((by_rfc, personal)) => {
                    for query in group {
                        let rfc = query.rfc_receptor.trim().to_uppercase();
                        match by_rfc.get(&rfc) {
                            Some((proveedor, nombre)) => {
                                let exists = personal.contains(proveedor);
                                results.push(ProviderLookup {
                                    uuid: query.uuid,
                                    ruta_xml: query.ruta_xml,
                                    estado: if exists {
                                        ProviderEstado::YaExiste
                                    } else {
                                        ProviderEstado::PorAgregar
                                    },
                                    proveedor: Some(proveedor.clone()),
                                    rfc_proveedor: Some(rfc),
                                    nombre_proveedor: Some(nombre.clone()),
                                    personal_existe: Some(exists),
                                    database_name: Some(database.clone()),
                                    mensaje: None,
                                });
                            }
                            None => {
                                let mensaje = format!(
                                    "No se encontró el RFC {rfc} en dbo.Prov (Tipo='Proveedor')."
                                );
                                results.push(ProviderLookup {
                                    uuid: query.uuid,
                                    ruta_xml: query.ruta_xml,
                                    estado: ProviderEstado::SinProveedor,
                                    proveedor: None,
                                    rfc_proveedor: None,
                                    nombre_proveedor: None,
                                    personal_existe: None,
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
