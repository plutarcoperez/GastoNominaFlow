//! Simulación de los movimientos de Gasto Nómina.
//!
//! Calcula, **sin escribir en la base de datos**, lo que se insertaría en
//! `Personal`, `Gasto` y `GastoD` para cada XML.
//! Sirve para revisar el resultado antes de habilitar la inserción real.
//!
//! Regla de escritura: `Prov` y `Concepto` son de **solo lectura**; el proceso
//! nunca inserta ni modifica registros ahí. Solo escribe en `Personal`,
//! `Gasto`, `GastoD` y `GastoNominaXML` (y limpia `PersonalCfg` huérfano).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use chrono::{Datelike, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::commands::nomina_parser::parse_nomina;
use crate::commands::provider_lookup::{connect, SqlClient, SqlConfig};
use crate::models::nomina::Nomina;
use crate::AppState;

const FORMA_PAGO: &str = "03 Transferencia electrónica de fondos";
const CONDICION: &str = "PUE Pago en una Sola Exhibicion";
const USUARIO: &str = "VGARCIA";
const MOV: &str = "Gasto Nomina";
const CLASE: &str = "REEMBOLSABLE";
const SUBCLASE: &str = "PERSONAL";
const ESTATUS: &str = "SINAFECTAR";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MovementQuery {
    pub uuid: String,
    pub ruta_xml: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MovementStatus {
    /// Todo listo para insertar.
    Listo,
    /// El RFC del receptor no existe en Prov. No se crea automáticamente.
    SinProveedor,
    /// Faltan conceptos del XML en la tabla Concepto (Modulo = 'GAS').
    ConceptoFaltante,
    /// El RFC existe en Prov con otro nombre (requiere revisión).
    Revisar,
    /// El proveedor no tiene proyecto asignado.
    SinProyecto,
    /// No hay base de datos o conexión SQL configurada.
    SinConfiguracion,
    /// El UUID ya se procesó (tabla de control).
    YaProcesado,
    /// Error de lectura o de SQL Server.
    Error,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MovementPlan {
    pub uuid: String,
    pub ruta_xml: String,
    pub archivo: String,
    pub database_name: Option<String>,
    pub empleado: String,
    pub rfc: String,
    pub estado: MovementStatus,
    pub mensaje: Option<String>,
    pub es_finiquito: bool,
    pub avisos: Vec<String>,
    pub proveedor: Option<ProviderPlan>,
    pub personal: Option<PersonalPlan>,
    pub movimientos: Vec<GastoPlan>,
    /// Conceptos del XML que no existen en Concepto (Modulo = 'GAS').
    pub conceptos_faltantes: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderPlan {
    pub clave: String,
    pub nuevo: bool,
    pub nombre: String,
    pub nombre_corto: String,
    pub rfc: String,
    pub curp: Option<String>,
    pub tipo_actual: Option<String>,
    pub proyecto: Option<String>,
    pub condicion: String,
    pub estatus: String,
    pub forma_pago: String,
    pub def_moneda: String,
    pub checar_limite: String,
    pub contacto_tipo: String,
    pub mfat_tipo_operacion: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonalPlan {
    pub clave: String,
    pub nuevo: bool,
    pub apellido_paterno: String,
    pub apellido_materno: String,
    pub nombre: String,
    pub tipo: String,
    pub pais: String,
    pub codigo_postal: Option<String>,
    pub zona_economica: String,
    pub registro: Option<String>,
    pub registro2: Option<String>,
    pub registro3: Option<String>,
    pub fecha_nacimiento: Option<String>,
    pub lugar_nacimiento: Option<String>,
    pub nacionalidad: String,
    pub sexo: Option<String>,
    pub departamento: Option<String>,
    pub puesto: Option<String>,
    pub moneda: String,
    pub dias_periodo: String,
    pub sdi: Option<f64>,
    pub empresa: String,
    pub contacto_tipo: String,
    pub estatus: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GastoPlan {
    pub proyecto: String,
    pub porcentaje: f64,
    pub cont_uso: Option<String>,
    pub empresa: String,
    pub mov: String,
    pub usuario: String,
    pub observaciones: String,
    pub referencia: String,
    pub fecha_emision: String,
    pub estatus: String,
    pub acreedor: String,
    pub clase: String,
    pub subclase: String,
    pub forma_pago: String,
    pub condicion: String,
    pub importe: f64,
    pub renglones: Vec<GastoDPlan>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GastoDPlan {
    pub renglon: i64,
    pub concepto: String,
    pub tipo: String,
    pub precio: f64,
    pub importe: f64,
    pub origen: String,
    pub concepto_existe: bool,
    pub cont_uso: Option<String>,
    pub proyecto: String,
    pub porcentaje_deducible: f64,
}

#[derive(Debug, Clone)]
struct ProvRow {
    clave: String,
    nombre: String,
    nombre_corto: String,
    tipo: Option<String>,
    proyecto: Option<String>,
}

struct Snapshot {
    empresa: String,
    prov_by_rfc: HashMap<String, Vec<ProvRow>>,
    personal: HashSet<String>,
    cont_uso: HashMap<String, String>,
    conceptos: HashSet<String>,
    proyectos: HashMap<String, Vec<(String, f64)>>,
    processed: HashSet<String>,
}

/// Punto de entrada: calcula el plan sin ejecutar escrituras.
#[tauri::command]
pub async fn preview_movements(
    state: State<'_, AppState>,
    queries: Vec<MovementQuery>,
) -> Result<Vec<MovementPlan>, String> {
    let mut plans: Vec<MovementPlan> = Vec::new();

    // Resolver la base por RFC emisor es sincrónico; el guard no cruza awaits.
    let resolved: Vec<(MovementQuery, Result<Nomina, String>, Option<String>)> = {
        let store = state
            .db_config
            .read()
            .map_err(|_| "No se pudo leer la configuración de bases de datos.".to_string())?;

        queries
            .into_iter()
            .map(|query| {
                let parsed = parse_nomina(Path::new(&query.ruta_xml))
                    .map_err(|e| format!("No se pudo leer el XML: {e}"));
                let database = parsed
                    .as_ref()
                    .ok()
                    .and_then(|n| store.database_name_for_rfc(&n.emisor.rfc));
                (query, parsed, database)
            })
            .collect()
    };

    let mut by_db: BTreeMap<String, Vec<(MovementQuery, Nomina)>> = BTreeMap::new();

    for (query, parsed, database) in resolved {
        match parsed {
            Ok(nomina) => match database {
                Some(db) => by_db.entry(db).or_default().push((query, nomina)),
                None => plans.push(error_plan(
                    query,
                    None,
                    MovementStatus::SinConfiguracion,
                    format!(
                        "No hay base de datos configurada para el RFC emisor '{}'.",
                        nomina.emisor.rfc
                    ),
                    Some(&nomina),
                )),
            },
            Err(message) => plans.push(error_plan(
                query,
                None,
                MovementStatus::Error,
                message,
                None,
            )),
        }
    }

    let config = SqlConfig::from_env();

    for (database, group) in by_db {
        if !config.is_configured() {
            for (query, nomina) in group {
                plans.push(error_plan(
                    query,
                    Some(database.clone()),
                    MovementStatus::SinConfiguracion,
                    "No hay conexión SQL configurada en el .env.".to_string(),
                    Some(&nomina),
                ));
            }
            continue;
        }

        let mut client = match connect(&config, &database).await {
            Ok(client) => client,
            Err(error) => {
                for (query, nomina) in group {
                    plans.push(error_plan(
                        query,
                        Some(database.clone()),
                        MovementStatus::Error,
                        error.clone(),
                        Some(&nomina),
                    ));
                }
                continue;
            }
        };

        let rfcs: Vec<String> = group
            .iter()
            .map(|(_, n)| n.receptor.rfc.trim().to_uppercase())
            .collect();

        match load_snapshot(&mut client, &rfcs).await {
            Ok(mut snapshot) => {
                for (query, nomina) in group {
                    plans.push(build_plan(&query, &nomina, &database, &mut snapshot));
                }
            }
            Err(error) => {
                for (query, nomina) in group {
                    plans.push(error_plan(
                        query,
                        Some(database.clone()),
                        MovementStatus::Error,
                        error.clone(),
                        Some(&nomina),
                    ));
                }
            }
        }
    }

    Ok(plans)
}

async fn query_rows(client: &mut SqlClient, sql: &str) -> Result<Vec<tiberius::Row>, String> {
    let stream = client
        .simple_query(sql)
        .await
        .map_err(|e| format!("Error consultando SQL Server: {e}"))?;
    stream
        .into_first_result()
        .await
        .map_err(|e| format!("Error leyendo resultados de SQL Server: {e}"))
}

fn sql_escape(value: &str) -> String {
    value.replace('\'', "''")
}

fn sql_in_list(values: &[String]) -> String {
    values
        .iter()
        .map(|v| format!("'{}'", sql_escape(v)))
        .collect::<Vec<_>>()
        .join(",")
}

async fn load_snapshot(client: &mut SqlClient, rfcs: &[String]) -> Result<Snapshot, String> {
    let empresas = query_rows(
        client,
        "SELECT TOP 1 Empresa FROM Empresa WHERE Empresa <> 'DEMO' ORDER BY Empresa",
    )
    .await?;
    let empresa = empresas
        .first()
        .and_then(|r| r.get::<&str, _>("Empresa"))
        .unwrap_or("")
        .trim()
        .to_string();
    if empresa.is_empty() {
        return Err("No hay una empresa distinta de DEMO en la tabla Empresa.".to_string());
    }

    let mut unique: Vec<String> = rfcs
        .iter()
        .map(|r| r.trim().to_uppercase())
        .filter(|r| !r.is_empty())
        .collect();
    unique.sort();
    unique.dedup();

    let mut prov_by_rfc: HashMap<String, Vec<ProvRow>> = HashMap::new();
    if !unique.is_empty() {
        let sql = format!(
            "SELECT Proveedor, RFC, Nombre, NombreCorto, Tipo, Proyecto \
             FROM Prov \
             WHERE UPPER(LTRIM(RTRIM(REPLACE(REPLACE(RFC, CHAR(13), ''), CHAR(10), '')))) \
                   IN ({})",
            sql_in_list(&unique)
        );
        for row in query_rows(client, &sql).await? {
            let clave = row
                .get::<&str, _>("Proveedor")
                .unwrap_or("")
                .trim()
                .to_string();
            let rfc = row
                .get::<&str, _>("RFC")
                .unwrap_or("")
                .trim()
                .to_uppercase();
            if clave.is_empty() || rfc.is_empty() {
                continue;
            }
            prov_by_rfc.entry(rfc).or_default().push(ProvRow {
                clave,
                nombre: row
                    .get::<&str, _>("Nombre")
                    .unwrap_or("")
                    .trim()
                    .to_string(),
                nombre_corto: row
                    .get::<&str, _>("NombreCorto")
                    .unwrap_or("")
                    .trim()
                    .to_string(),
                tipo: row
                    .get::<&str, _>("Tipo")
                    .map(|v| v.trim().to_string())
                    .filter(|v| !v.is_empty()),
                proyecto: row
                    .get::<&str, _>("Proyecto")
                    .map(|v| v.trim().to_string())
                    .filter(|v| !v.is_empty()),
            });
        }
        for list in prov_by_rfc.values_mut() {
            list.sort_by(|a, b| a.clave.cmp(&b.clave));
        }
    }

    let mut personal = HashSet::new();
    for row in query_rows(client, "SELECT Personal FROM Personal").await? {
        if let Some(clave) = row.get::<&str, _>("Personal") {
            let clave = clave.trim();
            if !clave.is_empty() {
                personal.insert(clave.to_string());
            }
        }
    }

    let mut cont_uso = HashMap::new();
    for row in query_rows(client, "SELECT Descripcion, ContUso FROM ContUso").await? {
        if let (Some(desc), Some(clave)) = (
            row.get::<&str, _>("Descripcion"),
            row.get::<&str, _>("ContUso"),
        ) {
            let desc = desc.trim();
            if !desc.is_empty() {
                cont_uso.insert(normalize(desc), clave.trim().to_string());
            }
        }
    }

    let mut conceptos = HashSet::new();
    for row in query_rows(
        client,
        "SELECT Concepto FROM Concepto WHERE Modulo = 'GAS'",
    )
    .await?
    {
        if let Some(concepto) = row.get::<&str, _>("Concepto") {
            let concepto = concepto.trim();
            if !concepto.is_empty() {
                conceptos.insert(concepto.to_string());
            }
        }
    }

    let has_provpoyecto = query_rows(
        client,
        "SELECT CASE WHEN OBJECT_ID('dbo.ProvPoyecto') IS NULL THEN 0 ELSE 1 END AS Existe",
    )
    .await?
    .first()
    .and_then(|r| r.get::<i32, _>("Existe"))
    .unwrap_or(0)
        == 1;

    let mut proyectos: HashMap<String, Vec<(String, f64)>> = HashMap::new();
    if has_provpoyecto {
        for row in query_rows(
            client,
            "SELECT Proveedor, Proyecto, Porcentaje FROM ProvPoyecto",
        )
        .await?
        {
            let clave = row
                .get::<&str, _>("Proveedor")
                .unwrap_or("")
                .trim()
                .to_string();
            let proyecto = row
                .get::<&str, _>("Proyecto")
                .unwrap_or("")
                .trim()
                .to_string();
            let porcentaje = row
                .get::<i32, _>("Porcentaje")
                .map(|v| v as f64)
                .or_else(|| row.get::<f64, _>("Porcentaje"))
                .unwrap_or(0.0);
            if !clave.is_empty() && !proyecto.is_empty() {
                proyectos
                    .entry(clave)
                    .or_default()
                    .push((proyecto, porcentaje));
            }
        }
    }

    let has_control = query_rows(
        client,
        "SELECT CASE WHEN OBJECT_ID('dbo.GastoNominaXML') IS NULL THEN 0 ELSE 1 END AS Existe",
    )
    .await?
    .first()
    .and_then(|r| r.get::<i32, _>("Existe"))
    .unwrap_or(0)
        == 1;

    let mut processed = HashSet::new();
    if has_control {
        for row in query_rows(client, "SELECT UUID FROM GastoNominaXML").await? {
            if let Some(uuid) = row.get::<&str, _>("UUID") {
                processed.insert(uuid.trim().to_uppercase());
            }
        }
    }

    Ok(Snapshot {
        empresa,
        prov_by_rfc,
        personal,
        cont_uso,
        conceptos,
        proyectos,
        processed,
    })
}

fn build_plan(
    query: &MovementQuery,
    nomina: &Nomina,
    database: &str,
    snapshot: &mut Snapshot,
) -> MovementPlan {
    let empleado = nomina.receptor.nombre.trim().to_string();
    let rfc = nomina.receptor.rfc.trim().to_uppercase();
    let curp = nomina
        .datos
        .receptor
        .curp
        .as_deref()
        .map(|v| v.trim().to_uppercase())
        .filter(|v| !v.is_empty());

    // Conceptos del XML que deben existir en Concepto (Modulo='GAS').
    let mut conceptos_xml: Vec<String> = nomina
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
    conceptos_xml.sort();
    conceptos_xml.dedup();
    let conceptos_faltantes: Vec<String> = conceptos_xml
        .into_iter()
        .filter(|concepto| !snapshot.conceptos.contains(concepto))
        .collect();

    let candidatos = snapshot.prov_by_rfc.get(&rfc).cloned().unwrap_or_default();

    // El receptor debe existir en Prov; no se crea automáticamente.
    if candidatos.is_empty() {
        return MovementPlan {
            uuid: query.uuid.clone(),
            ruta_xml: query.ruta_xml.clone(),
            archivo: nomina.nombre_archivo.clone(),
            database_name: Some(database.to_string()),
            empleado,
            rfc,
            estado: MovementStatus::SinProveedor,
            mensaje: Some(
                "El RFC del receptor no existe en Prov. No se agrega automáticamente."
                    .to_string(),
            ),
            es_finiquito: is_finiquito(nomina),
            avisos: Vec::new(),
            proveedor: None,
            personal: None,
            movimientos: Vec::new(),
            conceptos_faltantes,
        };
    }

    let elegido = candidatos
        .iter()
        .find(|p| normalize(&p.nombre) == normalize(&empleado))
        .unwrap_or(&candidatos[0]);
    let revision = if normalize(&elegido.nombre) != normalize(&empleado) {
        Some(format!(
            "El RFC existe en Prov con otro nombre: {} ({})",
            elegido.nombre, elegido.clave
        ))
    } else {
        None
    };
    let clave = elegido.clave.clone();
    let existente = Some(elegido.clone());

    let nombres = first_word(&split_name(&empleado, curp.as_deref()).0);

    let proveedor = ProviderPlan {
        clave: clave.clone(),
        nuevo: false,
        nombre: existente
            .as_ref()
            .map(|p| p.nombre.clone())
            .unwrap_or_else(|| empleado.clone()),
        nombre_corto: existente
            .as_ref()
            .map(|p| p.nombre_corto.clone())
            .unwrap_or_else(|| first_word(&nombres)),
        rfc: rfc.clone(),
        curp: curp.clone(),
        tipo_actual: existente.as_ref().and_then(|p| p.tipo.clone()),
        proyecto: existente.as_ref().and_then(|p| p.proyecto.clone()),
        condicion: CONDICION.to_string(),
        estatus: "ALTA".to_string(),
        forma_pago: FORMA_PAGO.to_string(),
        def_moneda: "Pesos".to_string(),
        checar_limite: "Anticipo".to_string(),
        contacto_tipo: "Proveedor".to_string(),
        mfat_tipo_operacion: "otros".to_string(),
    };

    let personal = build_personal(nomina, &clave, curp.as_deref(), snapshot);

    let mut proyectos = snapshot.proyectos.get(&clave).cloned().unwrap_or_default();
    if proyectos.is_empty() {
        if let Some(proyecto) = existente.as_ref().and_then(|p| p.proyecto.clone()) {
            proyectos.push((proyecto, 100.0));
        }
    }

    let finiquito = is_finiquito(nomina);

    let mut avisos = Vec::new();
    if let Some(tipo) = proveedor.tipo_actual.as_deref() {
        if !tipo.eq_ignore_ascii_case("Proveedor") {
            avisos.push(format!("El proveedor existente tiene Tipo '{tipo}'."));
        }
    }

    let (estado, mensaje) = if !conceptos_faltantes.is_empty() {
        (
            MovementStatus::ConceptoFaltante,
            Some(format!(
                "Faltan conceptos en Concepto (Modulo='GAS'): {}.",
                conceptos_faltantes.join(", ")
            )),
        )
    } else if let Some(mensaje) = revision {
        (MovementStatus::Revisar, Some(mensaje))
    } else if proyectos.is_empty() {
        (
            MovementStatus::SinProyecto,
            Some("El proveedor no tiene proyecto asignado en Prov ni en ProvPoyecto.".to_string()),
        )
    } else if snapshot.processed.contains(&query.uuid.trim().to_uppercase()) {
        (
            MovementStatus::YaProcesado,
            Some("Este UUID ya está registrado en la tabla de control.".to_string()),
        )
    } else {
        (MovementStatus::Listo, None)
    };

    if estado == MovementStatus::Revisar {
        avisos.push(
            "No se generará el movimiento hasta revisar el proveedor.".to_string(),
        );
    }
    if estado == MovementStatus::ConceptoFaltante {
        avisos.push(
            "No se generará el movimiento hasta que existan los conceptos.".to_string(),
        );
    }

    // Solo los XML listos (receptor en Prov y con proyecto) generan movimientos.
    let movimientos: Vec<GastoPlan> = if estado == MovementStatus::Listo {
        proyectos
            .iter()
            .map(|(proyecto, porcentaje)| {
                build_gasto(
                    nomina,
                    proyecto,
                    *porcentaje,
                    &clave,
                    &nombres,
                    finiquito,
                    snapshot,
                )
            })
            .collect()
    } else {
        Vec::new()
    };

    MovementPlan {
        uuid: query.uuid.clone(),
        ruta_xml: query.ruta_xml.clone(),
        archivo: nomina.nombre_archivo.clone(),
        database_name: Some(database.to_string()),
        empleado,
        rfc,
        estado,
        mensaje,
        es_finiquito: finiquito,
        avisos,
        proveedor: Some(proveedor),
        personal: Some(personal),
        movimientos,
        conceptos_faltantes,
    }
}

fn build_personal(
    nomina: &Nomina,
    clave: &str,
    curp: Option<&str>,
    snapshot: &Snapshot,
) -> PersonalPlan {
    let (nombre, paterno, materno) = split_name(&nomina.receptor.nombre, curp);
    let fecha_nacimiento = birthdate_from_rfc(&nomina.receptor.rfc);
    let lugar_nacimiento = curp.and_then(state_from_curp);
    let sexo = curp.and_then(sex_from_curp);

    PersonalPlan {
        clave: clave.to_string(),
        nuevo: !snapshot.personal.contains(clave),
        apellido_paterno: truncate(&paterno, 30),
        apellido_materno: truncate(&materno, 30),
        nombre: truncate(&nombre, 30),
        tipo: "Empleado".to_string(),
        pais: "Mexico".to_string(),
        codigo_postal: nomina
            .receptor
            .domicilio_fiscal
            .as_deref()
            .map(|v| truncate(v.trim(), 15)),
        zona_economica: "A".to_string(),
        registro: curp.map(|v| truncate(v, 30)),
        registro2: Some(truncate(&nomina.receptor.rfc, 30)),
        registro3: nomina
            .datos
            .receptor
            .num_seguridad_social
            .as_deref()
            .map(|v| truncate(v.trim(), 30)),
        fecha_nacimiento: fecha_nacimiento.map(|d| d.format("%Y-%m-%d").to_string()),
        lugar_nacimiento: lugar_nacimiento.map(|v| truncate(&v, 50)),
        nacionalidad: "Mexicana".to_string(),
        sexo,
        departamento: nomina
            .datos
            .receptor
            .departamento
            .as_deref()
            .map(|v| truncate(v.trim(), 50)),
        puesto: nomina
            .datos
            .receptor
            .puesto
            .as_deref()
            .map(|v| truncate(v.trim(), 50)),
        moneda: "Pesos".to_string(),
        dias_periodo: "Dias Periodo".to_string(),
        sdi: nomina.datos.receptor.salario_diario_integrado,
        empresa: snapshot.empresa.clone(),
        contacto_tipo: "Personal".to_string(),
        estatus: "ALTA".to_string(),
    }
}

fn build_gasto(
    nomina: &Nomina,
    proyecto: &str,
    porcentaje: f64,
    clave: &str,
    nombres: &str,
    finiquito: bool,
    snapshot: &Snapshot,
) -> GastoPlan {
    let factor = porcentaje / 100.0;
    let importe = round2(nomina.total * factor);
    let base_observaciones = build_observaciones(nomina, nombres, finiquito);
    let observaciones = with_proyecto(&base_observaciones, proyecto, 100);
    let referencia = with_proyecto(&base_observaciones, proyecto, 50);
    let cont_uso = snapshot.cont_uso.get(&normalize(proyecto)).cloned();

    let mut renglones: Vec<GastoDPlan> = Vec::new();
    let mut siguiente = 2048i64;

    let mut push = |concepto: &str,
                    precio: f64,
                    tipo: &str,
                    origen: String,
                    renglones: &mut Vec<GastoDPlan>| {
        let concepto = concepto.trim();
        renglones.push(GastoDPlan {
            renglon: siguiente,
            concepto: concepto.to_string(),
            tipo: tipo.to_string(),
            precio,
            importe: precio,
            origen,
            concepto_existe: snapshot.conceptos.contains(concepto),
            cont_uso: cont_uso.clone(),
            proyecto: proyecto.to_string(),
            porcentaje_deducible: 100.0,
        });
        siguiente += 2048;
    };

    for p in &nomina.datos.percepciones {
        let gravado = p.importe_gravado;
        let exento = p.importe_exento;
        let origen = match (gravado.abs() > 0.0001, exento.abs() > 0.0001) {
            (true, true) => "gravado+exento",
            (true, false) => "gravado",
            (false, true) => "exento",
            (false, false) => "cero",
        };
        push(
            &p.concepto,
            round2((gravado + exento) * factor),
            "percepcion",
            origen.to_string(),
            &mut renglones,
        );
    }

    for d in &nomina.datos.deducciones {
        push(
            &d.concepto,
            round2(-d.importe * factor),
            "deduccion",
            "deduccion".to_string(),
            &mut renglones,
        );
    }

    // El último renglón absorbe la diferencia por redondeo para cuadrar.
    let suma: f64 = renglones.iter().map(|r| r.precio).sum();
    let diferencia = round2(importe - suma);
    if diferencia.abs() >= 0.005 {
        if let Some(ultimo) = renglones.last_mut() {
            ultimo.precio = round2(ultimo.precio + diferencia);
            ultimo.importe = ultimo.precio;
            ultimo.origen = format!("{} + ajuste", ultimo.origen);
        }
    }

    GastoPlan {
        proyecto: proyecto.to_string(),
        porcentaje,
        cont_uso,
        empresa: snapshot.empresa.clone(),
        mov: MOV.to_string(),
        usuario: USUARIO.to_string(),
        observaciones,
        referencia,
        fecha_emision: fecha_sin_hora(nomina.fecha_timbrado.as_deref(), &nomina.fecha_emision),
        estatus: ESTATUS.to_string(),
        acreedor: clave.to_string(),
        clase: CLASE.to_string(),
        subclase: SUBCLASE.to_string(),
        forma_pago: FORMA_PAGO.to_string(),
        condicion: CONDICION.to_string(),
        importe,
        renglones,
    }
}

fn build_observaciones(nomina: &Nomina, nombres: &str, finiquito: bool) -> String {
    if finiquito {
        let hoy = Local::now().date_naive();
        return format!(
            "FINIQUITO {} {:02}.{:02}.{:02}",
            nombres,
            hoy.day(),
            hoy.month(),
            hoy.year().rem_euclid(100)
        );
    }

    let inicio = parse_date(nomina.datos.fecha_inicial_pago.as_deref())
        .or_else(|| parse_date(nomina.datos.fecha_final_pago.as_deref()))
        .or_else(|| parse_date(Some(&nomina.fecha_emision)));
    let fin = parse_date(nomina.datos.fecha_final_pago.as_deref())
        .or_else(|| parse_date(Some(&nomina.fecha_emision)));

    match (inicio, fin) {
        (Some(inicio), Some(fin)) => {
            format!("{} NOM del {} al {}", nombres, inicio.day(), fmt_dd_mmm_yy(fin))
        }
        _ => format!("{nombres} NOM"),
    }
}

/// Fecha de timbrado sin hora (`YYYY-MM-DD`). Si no viene, usa la fecha de
/// emisión del CFDI; si ninguna es válida, la fecha actual.
fn fecha_sin_hora(timbrado: Option<&str>, emision: &str) -> String {
    let raw = timbrado
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| emision.trim());
    if let Some(date) = raw
        .get(..10)
        .and_then(|value| NaiveDate::parse_from_str(value, "%Y-%m-%d").ok())
    {
        return date.format("%Y-%m-%d").to_string();
    }
    Local::now().date_naive().format("%Y-%m-%d").to_string()
}

/// Agrega " - <proyecto>" al final. Si hay que truncar, recorta la parte
/// variable para que el nombre del proyecto nunca se pierda.
fn with_proyecto(base: &str, proyecto: &str, max: usize) -> String {
    let proyecto = proyecto.trim();
    if proyecto.is_empty() {
        return truncate(base, max);
    }
    let suffix = format!(" - {proyecto}");
    let suffix_len = suffix.chars().count();
    if suffix_len >= max {
        return truncate(&suffix, max);
    }
    format!("{}{}", truncate(base, max - suffix_len), suffix)
}

/// Regla del SAT: se considera separación/indemnización cuando el régimen es
/// 13 o existen percepciones 022 (prima por antigüedad), 023 (pagos por
/// separación) o 025 (indemnizaciones). El nodo `SeparacionIndemnizacion` es
/// obligatorio en esos casos, por lo que basta revisar estas claves.
fn is_finiquito(nomina: &Nomina) -> bool {
    let regimen = nomina
        .datos
        .receptor
        .tipo_regimen
        .as_deref()
        .unwrap_or("")
        .trim();
    if regimen == "13" {
        return true;
    }
    nomina.datos.percepciones.iter().any(|p| {
        matches!(
            p.tipo_percepcion.trim(),
            "022" | "023" | "025"
        )
    })
}

fn parse_date(value: Option<&str>) -> Option<NaiveDate> {
    let value = value?.trim();
    NaiveDate::parse_from_str(value, "%Y-%m-%d").ok()
}

fn fmt_dd_mmm_yy(date: NaiveDate) -> String {
    const MESES: [&str; 12] = [
        "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
    ];
    format!(
        "{:02} {} {:02}",
        date.day(),
        MESES[date.month0() as usize],
        date.year().rem_euclid(100)
    )
}

fn birthdate_from_rfc(rfc: &str) -> Option<NaiveDate> {
    let rfc = rfc.trim().to_uppercase();
    if rfc.len() != 13 {
        return None;
    }
    let yy: i32 = rfc[4..6].parse().ok()?;
    let mm: u32 = rfc[6..8].parse().ok()?;
    let dd: u32 = rfc[8..10].parse().ok()?;
    let yy_actual = (Local::now().year() % 100) as i32;
    let year = if yy <= yy_actual { 2000 + yy } else { 1900 + yy };
    NaiveDate::from_ymd_opt(year, mm, dd)
}

fn sex_from_curp(curp: &str) -> Option<String> {
    let curp = curp.trim().to_uppercase();
    match curp.chars().nth(10)? {
        'H' => Some("Hombre".to_string()),
        'M' => Some("Mujer".to_string()),
        _ => None,
    }
}

fn state_from_curp(curp: &str) -> Option<String> {
    let curp = curp.trim().to_uppercase();
    if curp.len() < 13 {
        return None;
    }
    let code = &curp[11..13];
    let state = match code {
        "AS" => "AGUASCALIENTES",
        "BC" => "BAJA CALIFORNIA",
        "BS" => "BAJA CALIFORNIA SUR",
        "CC" => "CAMPECHE",
        "CL" => "COAHUILA",
        "CM" => "COLIMA",
        "CS" => "CHIAPAS",
        "CH" => "CHIHUAHUA",
        "DF" => "CIUDAD DE MEXICO",
        "DG" => "DURANGO",
        "GT" => "GUANAJUATO",
        "GR" => "GUERRERO",
        "HG" => "HIDALGO",
        "JC" => "JALISCO",
        "MC" => "MEXICO",
        "MN" => "MICHOACAN",
        "MS" => "MORELOS",
        "NT" => "NAYARIT",
        "NL" => "NUEVO LEON",
        "OC" => "OAXACA",
        "PL" => "PUEBLA",
        "QT" => "QUERETARO",
        "QR" => "QUINTANA ROO",
        "SP" => "SAN LUIS POTOSI",
        "SL" => "SINALOA",
        "SR" => "SONORA",
        "TC" => "TABASCO",
        "TS" => "TAMAULIPAS",
        "TL" => "TLAXCALA",
        "VZ" => "VERACRUZ",
        "YN" => "YUCATAN",
        "ZS" => "ZACATECAS",
        "NE" => "NACIDO EN EL EXTRANJERO",
        _ => return None,
    };
    Some(state.to_string())
}

fn first_word(value: &str) -> String {
    value.split_whitespace().next().unwrap_or("").to_string()
}

fn first_letter(value: &str) -> char {
    value.chars().next().unwrap_or(' ').to_ascii_uppercase()
}

fn first_vowel(value: &str) -> char {
    value
        .chars()
        .skip(1)
        .find(|c| "AEIOU".contains(c.to_ascii_uppercase()))
        .map(|c| c.to_ascii_uppercase())
        .unwrap_or('X')
}

fn split_name(full: &str, curp: Option<&str>) -> (String, String, String) {
    let tokens: Vec<&str> = full.split_whitespace().collect();
    if tokens.is_empty() {
        return (String::new(), String::new(), String::new());
    }
    if tokens.len() == 1 {
        return (tokens[0].to_string(), String::new(), String::new());
    }
    if tokens.len() == 2 {
        return (tokens[0].to_string(), tokens[1].to_string(), String::new());
    }

    if let Some(curp) = curp {
        let curp = curp.trim().to_uppercase();
        if curp.len() >= 4 {
            let bytes = curp.as_bytes();
            for k in 1..tokens.len().saturating_sub(1) {
                let nombres = tokens[..k].join(" ");
                let paterno = tokens[k];
                let materno = tokens[k + 1..].join(" ");
                if paterno.is_empty() || materno.is_empty() {
                    continue;
                }
                let ok = first_letter(paterno) == bytes[0] as char
                    && first_vowel(paterno) == bytes[1] as char
                    && first_letter(&materno) == bytes[2] as char
                    && first_letter(&nombres) == bytes[3] as char;
                if ok {
                    return (nombres, paterno.to_string(), materno);
                }
            }
        }
    }

    let k = if tokens.len() >= 4 { 2 } else { 1 };
    (
        tokens[..k].join(" "),
        tokens[k].to_string(),
        tokens[k + 1..].join(" "),
    )
}

fn normalize(value: &str) -> String {
    value
        .chars()
        .map(|c| match c {
            'Á' | 'À' | 'Ä' | 'Â' => 'A',
            'É' | 'È' | 'Ë' | 'Ê' => 'E',
            'Í' | 'Ì' | 'Ï' | 'Î' => 'I',
            'Ó' | 'Ò' | 'Ö' | 'Ô' => 'O',
            'Ú' | 'Ù' | 'Ü' | 'Û' => 'U',
            'Ñ' => 'N',
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            other => other,
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_uppercase()
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn truncate(value: &str, max: usize) -> String {
    value.chars().take(max).collect()
}

fn error_plan(
    query: MovementQuery,
    database: Option<String>,
    estado: MovementStatus,
    mensaje: String,
    nomina: Option<&Nomina>,
) -> MovementPlan {
    MovementPlan {
        uuid: query.uuid,
        ruta_xml: query.ruta_xml,
        archivo: nomina
            .map(|n| n.nombre_archivo.clone())
            .unwrap_or_default(),
        database_name: database,
        empleado: nomina
            .map(|n| n.receptor.nombre.trim().to_string())
            .unwrap_or_default(),
        rfc: nomina
            .map(|n| n.receptor.rfc.trim().to_uppercase())
            .unwrap_or_default(),
        estado,
        mensaje: Some(mensaje),
        es_finiquito: nomina.map(is_finiquito).unwrap_or(false),
        avisos: Vec::new(),
        proveedor: None,
        personal: None,
        movimientos: Vec::new(),
        conceptos_faltantes: Vec::new(),
    }
}

// ---------------------------------------------------------------------------
// Inserción real (o simulada con rollback) de los movimientos en Intelisis
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MovementInsertResult {
    pub uuid: String,
    pub rfc: String,
    pub empleado: String,
    /// insertado | simulado | omitido | error
    pub estado: String,
    pub mensaje: Option<String>,
    pub gasto_ids: Vec<i32>,
    pub personal_creado: bool,
    pub conceptos_creados: Vec<String>,
    /// Todos los movimientos se afectaron con `spAfectar`.
    pub afectado: bool,
}

/// Inserta los movimientos de los XML en Intelisis.
///
/// Con `commit = false` hace todas las operaciones dentro de una transacción y
/// la revierte al final (prueba segura). Solo procesa los planes en estado
/// `Listo`; el resto se devuelve como omitido.
#[tauri::command]
pub async fn generate_movements(
    state: State<'_, AppState>,
    queries: Vec<MovementQuery>,
    commit: bool,
) -> Result<Vec<MovementInsertResult>, String> {
    let mut results = Vec::new();

    let resolved: Vec<(MovementQuery, Result<Nomina, String>, Option<String>)> = {
        let store = state
            .db_config
            .read()
            .map_err(|_| "No se pudo leer la configuración de bases de datos.".to_string())?;

        queries
            .into_iter()
            .map(|query| {
                let parsed = parse_nomina(Path::new(&query.ruta_xml))
                    .map_err(|e| format!("No se pudo leer el XML: {e}"));
                let database = parsed
                    .as_ref()
                    .ok()
                    .and_then(|n| store.database_name_for_rfc(&n.emisor.rfc));
                (query, parsed, database)
            })
            .collect()
    };

    let mut by_db: BTreeMap<String, Vec<(MovementQuery, Nomina)>> = BTreeMap::new();

    for (query, parsed, database) in resolved {
        match parsed {
            Ok(nomina) => match database {
                Some(db) => by_db.entry(db).or_default().push((query, nomina)),
                None => results.push(omitted_result(
                    &query,
                    Some(&nomina),
                    format!(
                        "No hay base de datos configurada para el RFC emisor '{}'.",
                        nomina.emisor.rfc
                    ),
                )),
            },
            Err(message) => results.push(omitted_result(&query, None, message)),
        }
    }

    let config = SqlConfig::from_env();

    for (database, group) in by_db {
        if !config.is_configured() {
            for (query, nomina) in group {
                results.push(omitted_result(
                    &query,
                    Some(&nomina),
                    "No hay conexión SQL configurada en el .env.".to_string(),
                ));
            }
            continue;
        }

        let mut client = match connect(&config, &database).await {
            Ok(client) => client,
            Err(error) => {
                for (query, nomina) in group {
                    results.push(omitted_result(&query, Some(&nomina), error.clone()));
                }
                continue;
            }
        };

        let rfcs: Vec<String> = group
            .iter()
            .map(|(_, n)| n.receptor.rfc.trim().to_uppercase())
            .collect();

        let mut snapshot = match load_snapshot(&mut client, &rfcs).await {
            Ok(snapshot) => snapshot,
            Err(error) => {
                for (query, nomina) in group {
                    results.push(omitted_result(&query, Some(&nomina), error.clone()));
                }
                continue;
            }
        };

        if commit {
            if let Err(error) = ensure_control_table(&mut client).await {
                for (query, nomina) in group {
                    results.push(omitted_result(&query, Some(&nomina), error.clone()));
                }
                continue;
            }
        }

        for (query, nomina) in group {
            let plan = build_plan(&query, &nomina, &database, &mut snapshot);
            if plan.estado != MovementStatus::Listo {
                results.push(omitted_result(
                    &query,
                    Some(&nomina),
                    plan.mensaje
                        .clone()
                        .unwrap_or_else(|| "El XML no está listo para insertarse.".to_string()),
                ));
                continue;
            }

            match insert_plan(&mut client, &plan, commit).await {
                Ok(result) => {
                    // Evita que otro XML del mismo empleado vuelva a intentar
                    // insertar el Personal dentro del mismo lote.
                    if result.personal_creado {
                        if let Some(personal) = plan.personal.as_ref() {
                            snapshot.personal.insert(personal.clave.clone());
                        }
                    }
                    results.push(result);
                }
                Err(error) => results.push(MovementInsertResult {
                    uuid: plan.uuid.clone(),
                    rfc: plan.rfc.clone(),
                    empleado: plan.empleado.clone(),
                    estado: "error".to_string(),
                    mensaje: Some(error),
                    gasto_ids: Vec::new(),
                    personal_creado: false,
                    conceptos_creados: Vec::new(),
                    afectado: false,
                }),
            }
        }
    }

    Ok(results)
}

fn omitted_result(
    query: &MovementQuery,
    nomina: Option<&Nomina>,
    mensaje: String,
) -> MovementInsertResult {
    MovementInsertResult {
        uuid: query.uuid.clone(),
        rfc: nomina
            .map(|n| n.receptor.rfc.trim().to_uppercase())
            .unwrap_or_default(),
        empleado: nomina
            .map(|n| n.receptor.nombre.trim().to_string())
            .unwrap_or_default(),
        estado: "omitido".to_string(),
        mensaje: Some(mensaje),
        gasto_ids: Vec::new(),
        personal_creado: false,
        conceptos_creados: Vec::new(),
        afectado: false,
    }
}

/// Resultado de la limpieza del historial de pruebas en una base.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistorialBaseResult {
    pub database: String,
    pub cancelados: usize,
    pub eliminados: usize,
    pub control_limpiado: usize,
    pub errores: Vec<String>,
}

/// Resultado de la limpieza del historial en las bases con selección.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistorialLimpiezaResult {
    pub bases: Vec<HistorialBaseResult>,
}

/// Un gasto seleccionado para limpiar.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistorialSeleccion {
    pub database: String,
    pub gasto_id: i32,
}

/// Un gasto generado por la app, para el historial de pruebas.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistorialMovimiento {
    pub database: String,
    pub gasto_id: i32,
    pub fecha_proceso: String,
    pub proveedor: String,
    pub proyecto: String,
    pub importe: f64,
    pub mov: String,
    pub mov_id: String,
    pub estatus: String,
    pub observaciones: String,
    pub en_control: bool,
}

/// Listado del historial de pruebas de todas las bases configuradas.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistorialListadoResult {
    pub movimientos: Vec<HistorialMovimiento>,
    pub errores: Vec<String>,
}

struct ControlFila {
    uuid: String,
    ids: Vec<i32>,
    ids_explicitos: bool,
    proveedor: String,
    fecha: String,
}

fn configured_bases(state: &AppState) -> Result<Vec<String>, String> {
    let store = state
        .db_config
        .read()
        .map_err(|_| "No se pudo leer la configuración de bases de datos.".to_string())?;
    let mut names: Vec<String> = store
        .catalog()
        .entries
        .into_iter()
        .map(|entry| entry.name.trim().to_uppercase())
        .filter(|name| !name.is_empty())
        .collect();
    names.sort();
    names.dedup();
    Ok(names)
}

fn parse_control_ids(raw: &str, fallback: Option<i32>) -> Vec<i32> {
    let mut ids: Vec<i32> = raw
        .split(',')
        .filter_map(|part| part.trim().parse::<i32>().ok())
        .filter(|id| *id > 0)
        .collect();
    if ids.is_empty() {
        if let Some(id) = fallback {
            if id > 0 {
                ids.push(id);
            }
        }
    }
    ids
}

async fn cargar_controles(client: &mut SqlClient) -> Result<Vec<ControlFila>, String> {
    let control_exists = query_rows(
        client,
        "SELECT CASE WHEN OBJECT_ID('dbo.GastoNominaXML') IS NULL THEN 0 ELSE 1 END AS Existe",
    )
    .await?
    .first()
    .and_then(|row| row.get::<i32, _>("Existe"))
    .unwrap_or(0)
        == 1;
    if !control_exists {
        return Ok(Vec::new());
    }

    let has_gasto_ids = query_rows(
        client,
        "SELECT CASE WHEN COL_LENGTH('dbo.GastoNominaXML', 'GastoIDs') IS NULL THEN 0 ELSE 1 END AS Existe",
    )
    .await?
    .first()
    .and_then(|row| row.get::<i32, _>("Existe"))
    .unwrap_or(0)
        == 1;

    let sql = if has_gasto_ids {
        "SELECT UUID, ISNULL(GastoID, 0) AS GastoID, ISNULL(GastoIDs, '') AS GastoIDs, \
                ISNULL(Proveedor, '') AS Proveedor, \
                CONVERT(varchar(19), FechaProceso, 120) AS Fecha \
         FROM dbo.GastoNominaXML"
    } else {
        "SELECT UUID, ISNULL(GastoID, 0) AS GastoID, '' AS GastoIDs, \
                ISNULL(Proveedor, '') AS Proveedor, \
                CONVERT(varchar(19), FechaProceso, 120) AS Fecha \
         FROM dbo.GastoNominaXML"
    };

    let mut controles = Vec::new();
    for row in query_rows(client, sql).await? {
        let uuid = row.get::<&str, _>("UUID").unwrap_or("").trim().to_string();
        if uuid.is_empty() {
            continue;
        }
        let raw = row.get::<&str, _>("GastoIDs").unwrap_or("").trim().to_string();
        let ids = parse_control_ids(&raw, row.get::<i32, _>("GastoID"));
        if ids.is_empty() {
            continue;
        }
        controles.push(ControlFila {
            uuid,
            ids,
            ids_explicitos: !raw.is_empty(),
            proveedor: row
                .get::<&str, _>("Proveedor")
                .unwrap_or("")
                .trim()
                .to_string(),
            fecha: row.get::<&str, _>("Fecha").unwrap_or("").trim().to_string(),
        });
    }
    Ok(controles)
}

/// Lista los gastos generados por la app (control + patrón) para el historial.
#[tauri::command]
pub async fn get_historial_pruebas(
    state: State<'_, AppState>,
) -> Result<HistorialListadoResult, String> {
    let config = SqlConfig::from_env();
    if !config.is_configured() {
        return Err("No hay conexión SQL configurada en el .env.".to_string());
    }
    if let Some(error) = &config.password_error {
        return Err(error.clone());
    }

    let bases = configured_bases(&state)?;
    let mut movimientos = Vec::new();
    let mut errores = Vec::new();

    for database in bases {
        match connect(&config, &database).await {
            Err(error) => errores.push(format!("{database}: {error}")),
            Ok(mut client) => {
                if let Err(error) =
                    listar_historial_base(&mut client, &database, &mut movimientos).await
                {
                    errores.push(format!("{database}: {error}"));
                }
            }
        }
    }

    movimientos.sort_by(|a, b| {
        b.fecha_proceso
            .cmp(&a.fecha_proceso)
            .then_with(|| b.gasto_id.cmp(&a.gasto_id))
    });

    Ok(HistorialListadoResult {
        movimientos,
        errores,
    })
}

async fn listar_historial_base(
    client: &mut SqlClient,
    database: &str,
    movimientos: &mut Vec<HistorialMovimiento>,
) -> Result<(), String> {
    let controles = cargar_controles(client).await?;
    let control_ids: Vec<i32> = {
        let mut ids: Vec<i32> = controles
            .iter()
            .flat_map(|control| control.ids.iter().copied())
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    };

    let mut sql = String::from(
        "SELECT ID, LTRIM(RTRIM(Estatus)) AS Estatus, ISNULL(Acreedor, '') AS Acreedor, \
                ISNULL(Proyecto, '') AS Proyecto, CAST(ISNULL(Importe, 0) AS float) AS Importe, \
                ISNULL(Mov, '') AS Mov, ISNULL(MovID, '') AS MovID, \
                ISNULL(Observaciones, '') AS Observaciones, \
                CONVERT(varchar(19), ISNULL(UltimoCambio, GETDATE()), 120) AS UltimoCambio \
         FROM dbo.Gasto \
         WHERE ISNULL(Observaciones, '') LIKE '% NOM del % - %' \
            OR ISNULL(Observaciones, '') LIKE 'FINIQUITO % - %'",
    );
    if !control_ids.is_empty() {
        sql.push_str(" OR ID IN (");
        sql.push_str(
            &control_ids
                .iter()
                .map(|id| id.to_string())
                .collect::<Vec<_>>()
                .join(","),
        );
        sql.push(')');
    }
    sql.push_str(" ORDER BY ID");

    for row in query_rows(client, &sql).await? {
        let Some(gasto_id) = row.get::<i32, _>("ID") else {
            continue;
        };
        let control = controles.iter().find(|c| c.ids.contains(&gasto_id));
        let ultimo_cambio = row
            .get::<&str, _>("UltimoCambio")
            .unwrap_or("")
            .trim()
            .to_string();
        let (fecha_proceso, en_control) = match control {
            Some(c) if !c.fecha.is_empty() => (c.fecha.clone(), true),
            Some(_) => (ultimo_cambio, true),
            None => (ultimo_cambio, false),
        };
        movimientos.push(HistorialMovimiento {
            database: database.to_string(),
            gasto_id,
            fecha_proceso,
            proveedor: row
                .get::<&str, _>("Acreedor")
                .unwrap_or("")
                .trim()
                .to_string(),
            proyecto: row
                .get::<&str, _>("Proyecto")
                .unwrap_or("")
                .trim()
                .to_string(),
            importe: row.get::<f64, _>("Importe").unwrap_or(0.0),
            mov: row.get::<&str, _>("Mov").unwrap_or("").trim().to_string(),
            mov_id: row.get::<&str, _>("MovID").unwrap_or("").trim().to_string(),
            estatus: row
                .get::<&str, _>("Estatus")
                .unwrap_or("")
                .trim()
                .to_uppercase(),
            observaciones: row
                .get::<&str, _>("Observaciones")
                .unwrap_or("")
                .trim()
                .to_string(),
            en_control,
        });
    }

    Ok(())
}

/// Limpia los gastos seleccionados: cancela `CONCLUIDO`, elimina `SINAFECTAR`
/// y quita el control del XML solo si ya no le quedan gastos pendientes.
#[tauri::command]
pub async fn limpiar_historial(
    state: State<'_, AppState>,
    seleccion: Vec<HistorialSeleccion>,
) -> Result<HistorialLimpiezaResult, String> {
    let config = SqlConfig::from_env();
    if !config.is_configured() {
        return Err("No hay conexión SQL configurada en el .env.".to_string());
    }
    if let Some(error) = &config.password_error {
        return Err(error.clone());
    }
    if seleccion.is_empty() {
        return Err("No hay gastos seleccionados.".to_string());
    }

    let bases = configured_bases(&state)?;
    if bases.is_empty() {
        return Err("No hay bases de datos configuradas en db_config.json.".to_string());
    }

    let mut por_base: BTreeMap<String, Vec<i32>> = BTreeMap::new();
    for item in seleccion {
        let base = item.database.trim().to_uppercase();
        if base.is_empty() || item.gasto_id <= 0 {
            continue;
        }
        if !bases.contains(&base) {
            return Err(format!(
                "La base '{}' no está configurada en db_config.json.",
                item.database
            ));
        }
        por_base.entry(base).or_default().push(item.gasto_id);
    }
    if por_base.is_empty() {
        return Err("No hay gastos seleccionados.".to_string());
    }

    let mut results = Vec::new();
    for (database, mut ids) in por_base {
        ids.sort_unstable();
        ids.dedup();
        let mut item = HistorialBaseResult {
            database: database.clone(),
            cancelados: 0,
            eliminados: 0,
            control_limpiado: 0,
            errores: Vec::new(),
        };
        match connect(&config, &database).await {
            Ok(mut client) => {
                if let Err(error) = limpiar_seleccion_base(&mut client, &ids, &mut item).await {
                    item.errores.push(error);
                }
            }
            Err(error) => item.errores.push(error),
        }
        results.push(item);
    }

    Ok(HistorialLimpiezaResult { bases: results })
}

async fn limpiar_seleccion_base(
    client: &mut SqlClient,
    ids: &[i32],
    item: &mut HistorialBaseResult,
) -> Result<(), String> {
    let seleccionados: HashSet<i32> = ids.iter().copied().collect();

    for &id in ids {
        let estatus = match estatus_gasto(client, id).await {
            Ok(Some(estatus)) => estatus,
            Ok(None) => continue,
            Err(e) => {
                item.errores
                    .push(format!("Gasto {id}: no se pudo verificar el estatus: {e}"));
                continue;
            }
        };

        if estatus == "CONCLUIDO" {
            let cancel =
                format!("EXEC spAfectar 'GAS', {id}, 'CANCELAR', 'Todo', NULL, 'VGARCIA'");
            let mut error: Option<String> = None;
            match client.simple_query(&cancel).await {
                Ok(stream) => {
                    if let Err(e) = stream.into_first_result().await {
                        error = Some(e.to_string());
                    }
                }
                Err(e) => error = Some(e.to_string()),
            }

            let nuevo = match estatus_gasto(client, id).await {
                Ok(valor) => valor,
                Err(e) => {
                    item.errores
                        .push(format!("Gasto {id}: no se pudo verificar el estatus: {e}"));
                    continue;
                }
            };
            if nuevo.as_deref() == Some("CANCELADO") {
                item.cancelados += 1;
            } else {
                item.errores.push(format!(
                    "Gasto {id}: no quedó CANCELADO{}.",
                    error
                        .map(|detalle| format!(" ({detalle})"))
                        .unwrap_or_default()
                ));
            }
        } else if estatus == "SINAFECTAR" {
            let borrar = format!(
                "SET XACT_ABORT ON; BEGIN TRANSACTION; \
                 DELETE FROM dbo.GastoD WHERE ID = {id}; \
                 DELETE FROM dbo.Gasto WHERE ID = {id} AND LTRIM(RTRIM(Estatus)) = 'SINAFECTAR'; \
                 IF @@ROWCOUNT = 0 BEGIN ROLLBACK TRANSACTION; THROW 50000, 'El gasto ya no esta SINAFECTAR.', 1; END \
                 COMMIT TRANSACTION;"
            );
            let mut error: Option<String> = None;
            match client.simple_query(&borrar).await {
                Ok(stream) => {
                    if let Err(e) = stream.into_first_result().await {
                        error = Some(e.to_string());
                    }
                }
                Err(e) => error = Some(e.to_string()),
            }
            match error {
                None => item.eliminados += 1,
                Some(e) => item
                    .errores
                    .push(format!("Gasto {id}: no se pudo eliminar: {e}")),
            }
        }
    }

    // Control: quitar solo los XML tocados que ya no tienen gastos pendientes.
    let controles = cargar_controles(client).await?;
    for control in controles {
        if !control.ids.iter().any(|id| seleccionados.contains(id)) {
            continue;
        }
        let lista = control
            .ids
            .iter()
            .map(|id| id.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let pendientes_sql = if control.ids_explicitos {
            format!(
                "SELECT COUNT(*) AS n FROM dbo.Gasto \
                 WHERE ID IN ({lista}) AND LTRIM(RTRIM(Estatus)) IN ('SINAFECTAR', 'CONCLUIDO')"
            )
        } else {
            let prov = control.proveedor.replace('\'', "''");
            let mut sql = format!(
                "SELECT COUNT(*) AS n FROM dbo.Gasto \
                 WHERE LTRIM(RTRIM(Estatus)) IN ('SINAFECTAR', 'CONCLUIDO') \
                   AND (ID IN ({lista})"
            );
            if !control.fecha.is_empty() {
                let fecha = control.fecha.replace('\'', "''");
                sql.push_str(&format!(
                    " OR (ISNULL(Acreedor, '') = N'{prov}' \
                     AND CAST(ISNULL(UltimoCambio, GETDATE()) AS date) = CAST(CONVERT(datetime, '{fecha}', 120) AS date) \
                     AND (ISNULL(Observaciones, '') LIKE '% NOM del % - %' \
                          OR ISNULL(Observaciones, '') LIKE 'FINIQUITO % - %'))"
                ));
            }
            sql.push_str(")");
            sql
        };

        let pendientes = match query_rows(client, &pendientes_sql).await {
            Ok(rows) => rows
                .first()
                .and_then(|row| row.get::<i32, _>("n"))
                .unwrap_or(1),
            Err(e) => {
                item.errores.push(format!(
                    "XML {}: no se pudo verificar si quedan pendientes: {e}",
                    control.uuid
                ));
                continue;
            }
        };
        if pendientes > 0 {
            continue;
        }

        let uuid = control.uuid.replace('\'', "''");
        let sin_params: &[&dyn tiberius::ToSql] = &[];
        match client
            .execute(
                format!("DELETE FROM dbo.GastoNominaXML WHERE UUID = N'{uuid}'"),
                sin_params,
            )
            .await
        {
            Ok(result) => item.control_limpiado += result.total() as usize,
            Err(e) => item.errores.push(format!(
                "XML {}: no se pudo limpiar el control: {e}",
                control.uuid
            )),
        }
    }

    Ok(())
}

async fn estatus_gasto(client: &mut SqlClient, id: i32) -> Result<Option<String>, String> {
    let check =
        format!("SELECT LTRIM(RTRIM(Estatus)) AS Estatus FROM dbo.Gasto WHERE ID = {id}");
    match client.simple_query(&check).await {
        Ok(stream) => match stream.into_first_result().await {
            Ok(rows) => Ok(rows
                .first()
                .and_then(|row| row.get::<&str, _>("Estatus"))
                .map(|value| value.trim().to_uppercase())),
            Err(e) => Err(e.to_string()),
        },
        Err(e) => Err(e.to_string()),
    }
}

async fn run_control_statement(client: &mut SqlClient, sql: &str) -> Result<(), String> {
    let stream = client
        .simple_query(sql)
        .await
        .map_err(|e| format!("No se pudo preparar la tabla de control: {e}"))?;
    stream
        .into_results()
        .await
        .map_err(|e| format!("No se pudo preparar la tabla de control: {e}"))?;
    Ok(())
}

async fn ensure_control_table(client: &mut SqlClient) -> Result<(), String> {
    // Cada paso va en un lote separado: SQL Server compila el lote completo
    // antes de ejecutarlo, así que el UPDATE no puede ver una columna que se
    // agrega en el mismo lote.
    run_control_statement(
        client,
        "IF OBJECT_ID('dbo.GastoNominaXML') IS NULL \
         CREATE TABLE dbo.GastoNominaXML ( \
           UUID varchar(36) NOT NULL CONSTRAINT PK_GastoNominaXML PRIMARY KEY, \
           Empresa varchar(5) NULL, \
           Proveedor varchar(10) NULL, \
           RutaXml varchar(500) NULL, \
           GastoID int NULL, \
           GastoIDs varchar(500) NULL, \
           FechaProceso datetime NOT NULL \
             CONSTRAINT DF_GastoNominaXML_Fecha DEFAULT GETDATE() \
         )",
    )
    .await?;

    run_control_statement(
        client,
        "IF COL_LENGTH('dbo.GastoNominaXML', 'GastoIDs') IS NULL \
         ALTER TABLE dbo.GastoNominaXML ADD GastoIDs varchar(500) NULL",
    )
    .await?;

    run_control_statement(
        client,
        "UPDATE dbo.GastoNominaXML SET GastoIDs = CAST(GastoID AS varchar(20)) \
         WHERE GastoIDs IS NULL AND GastoID IS NOT NULL",
    )
    .await?;

    Ok(())
}

async fn insert_plan(
    client: &mut SqlClient,
    plan: &MovementPlan,
    commit: bool,
) -> Result<MovementInsertResult, String> {
    client
        .simple_query("BEGIN TRANSACTION")
        .await
        .map_err(|e| format!("No se pudo iniciar la transacción: {e}"))?;

    match insert_plan_inner(client, plan).await {
        Ok(mut result) => {
            if commit {
                let commit_result = match client.simple_query("COMMIT TRANSACTION").await {
                    Ok(stream) => stream
                        .into_first_result()
                        .await
                        .map(|_| ())
                        .map_err(|e| e.to_string()),
                    Err(error) => Err(error.to_string()),
                };

                if let Err(error) = commit_result {
                    let _ = client.simple_query("ROLLBACK TRANSACTION").await;
                    return Err(format!("No se pudo confirmar la transacción: {error}"));
                }
                result.estado = "insertado".to_string();

                // Ya con el Gasto/GastoD confirmados, se afecta el movimiento.
                result.mensaje = afectar_movimientos(client, &result.gasto_ids).await?;
                result.afectado = true;
            } else {
                let rollback_result = match client.simple_query("ROLLBACK TRANSACTION").await {
                    Ok(stream) => stream
                        .into_first_result()
                        .await
                        .map(|_| ())
                        .map_err(|e| e.to_string()),
                    Err(error) => Err(error.to_string()),
                };

                if let Err(error) = rollback_result {
                    return Err(format!("No se pudo revertir la prueba: {error}"));
                }
                result.estado = "simulado".to_string();
            }
            Ok(result)
        }
        Err(error) => {
            let _ = client.simple_query("ROLLBACK TRANSACTION").await;
            Err(error)
        }
    }
}

async fn insert_plan_inner(
    client: &mut SqlClient,
    plan: &MovementPlan,
) -> Result<MovementInsertResult, String> {
    ensure_control_table(client).await?;

    let mut personal_creado = false;
    if let Some(personal) = plan.personal.as_ref().filter(|p| p.nuevo) {
        insert_personal(client, personal).await?;
        personal_creado = true;
    }

    let mut gasto_ids = Vec::new();
    let conceptos_creados = Vec::new();

    for movimiento in &plan.movimientos {
        let gasto_id = insert_gasto(client, movimiento).await?;
        gasto_ids.push(gasto_id);

        for renglon in &movimiento.renglones {
            insert_gasto_d(client, gasto_id, renglon, &movimiento.referencia).await?;
        }
    }

    insert_control(client, plan, &gasto_ids).await?;

    Ok(MovementInsertResult {
        uuid: plan.uuid.clone(),
        rfc: plan.rfc.clone(),
        empleado: plan.empleado.clone(),
        estado: "insertado".to_string(),
        mensaje: None,
        gasto_ids,
        personal_creado,
        conceptos_creados,
        afectado: false,
    })
}

/// Afecta en Intelisis cada movimiento insertado.
///
/// `spAfectar` puede reportar errores de integración (por ejemplo, un objeto
/// `master.dbo.IntelisisET` faltante) después de cambiar el estatus. Por eso se
/// verifica el estatus del Gasto: si quedó `CONCLUIDO`, se considera afectado y
/// solo se devuelve un aviso.
async fn afectar_movimientos(
    client: &mut SqlClient,
    gasto_ids: &[i32],
) -> Result<Option<String>, String> {
    let mut aviso: Option<String> = None;

    for id in gasto_ids {
        let sql = format!(
            "EXEC spAfectar 'GAS', {id}, 'AFECTAR', 'Todo', NULL, 'VGARCIA'"
        );

        let mut error: Option<String> = None;
        match client.simple_query(&sql).await {
            Ok(stream) => {
                if let Err(e) = stream.into_first_result().await {
                    error = Some(e.to_string());
                }
            }
            Err(e) => error = Some(e.to_string()),
        }

        let check = format!(
            "SELECT LTRIM(RTRIM(Estatus)) AS Estatus FROM dbo.Gasto WHERE ID = {id}"
        );
        let estatus = match client.simple_query(&check).await {
            Ok(stream) => match stream.into_first_result().await {
                Ok(rows) => rows
                    .first()
                    .and_then(|row| row.get::<&str, _>("Estatus"))
                    .map(|value| value.to_string()),
                Err(e) => {
                    return Err(format!(
                        "El movimiento {id} se insertó, pero no se pudo verificar su estatus: {e}"
                    ));
                }
            },
            Err(e) => {
                return Err(format!(
                    "El movimiento {id} se insertó, pero no se pudo verificar su estatus: {e}"
                ));
            }
        };

        if estatus.as_deref() == Some("CONCLUIDO") {
            if let Some(detalle) = error {
                aviso = Some(format!(
                    "El movimiento {id} quedó afectado, pero spAfectar reportó: {detalle}"
                ));
            }
            continue;
        }

        if let Some(detalle) = error {
            return Err(format!(
                "El movimiento {id} se insertó, pero no se pudo afectar: {detalle}"
            ));
        }

        return Err(format!(
            "El movimiento {id} se insertó, pero quedó en estatus '{}'.",
            estatus.unwrap_or_default()
        ));
    }

    Ok(aviso)
}

async fn insert_personal(
    client: &mut SqlClient,
    p: &PersonalPlan,
) -> Result<(), String> {
    // Si la configuración de Personal quedó huérfana de un alta anterior, se
    // elimina para que el trigger tgPersonalABC pueda crearla de nuevo.
    let limpiar = "IF NOT EXISTS (SELECT 1 FROM dbo.Personal WHERE Personal = @P1) \
                   DELETE FROM dbo.PersonalCfg WHERE Personal = @P1";
    let clave_ref: &dyn tiberius::ToSql = &p.clave;
    client
        .execute(limpiar, &[clave_ref])
        .await
        .map_err(|e| format!("Error preparando PersonalCfg: {e}"))?;

    let sql = "INSERT INTO dbo.Personal (\
                 Personal, ApellidoPaterno, ApellidoMaterno, Nombre, Tipo, Pais, \
                 CodigoPostal, ZonaEconomica, Registro, Registro2, Registro3, \
                 FechaNacimiento, LugarNacimiento, Nacionalidad, Sexo, Departamento, \
                 Puesto, Moneda, DiasPeriodo, SDI, FechaAlta, UltimaModificacion, \
                 Estatus, UltimoCambio, Empresa, ContactoTipo\
               ) VALUES (\
                 @P1, @P2, @P3, @P4, @P5, @P6, @P7, @P8, @P9, @P10, @P11, \
                 CONVERT(datetime, @P12, 112), @P13, @P14, @P15, @P16, @P17, @P18, \
                 @P19, @P20, GETDATE(), GETDATE(), @P21, GETDATE(), @P22, @P23\
               )";

    // El servidor usa idioma Español; el estilo 112 requiere YYYYMMDD.
    let fecha_nacimiento = p.fecha_nacimiento.as_ref().map(|v| v.replace('-', ""));

    let params: Vec<&dyn tiberius::ToSql> = vec![
        &p.clave,
        &p.apellido_paterno,
        &p.apellido_materno,
        &p.nombre,
        &p.tipo,
        &p.pais,
        &p.codigo_postal,
        &p.zona_economica,
        &p.registro,
        &p.registro2,
        &p.registro3,
        &fecha_nacimiento,
        &p.lugar_nacimiento,
        &p.nacionalidad,
        &p.sexo,
        &p.departamento,
        &p.puesto,
        &p.moneda,
        &p.dias_periodo,
        &p.sdi,
        &p.estatus,
        &p.empresa,
        &p.contacto_tipo,
    ];

    client
        .execute(sql, &params)
        .await
        .map_err(|e| format!("Error insertando en Personal: {e}"))?;
    Ok(())
}

async fn insert_gasto(
    client: &mut SqlClient,
    movimiento: &GastoPlan,
) -> Result<i32, String> {
    let sql = "INSERT INTO dbo.Gasto (\
                 Empresa, Mov, FechaEmision, Proyecto, Moneda, TipoCambio, Usuario, \
                 Observaciones, Estatus, Acreedor, Clase, Subclase, FormaPago, \
                 Condicion, Importe, Retencion, Impuestos, Sucursal, FechaRequerida\
               ) OUTPUT INSERTED.ID VALUES (\
                 @P1, 'Gasto Nomina', CONVERT(datetime, REPLACE(@P8, '-', ''), 112), @P2, 'Pesos', 1, 'VGARCIA', @P3, \
                 'SINAFECTAR', @P4, 'REEMBOLSABLE', 'PERSONAL', @P5, @P6, @P7, \
                 0, 0, 0, GETDATE()\
               )";

    let importe = movimiento.importe;
    let params: Vec<&dyn tiberius::ToSql> = vec![
        &movimiento.empresa,
        &movimiento.proyecto,
        &movimiento.observaciones,
        &movimiento.acreedor,
        &movimiento.forma_pago,
        &movimiento.condicion,
        &importe,
        &movimiento.fecha_emision,
    ];

    let stream = client
        .query(sql, &params)
        .await
        .map_err(|e| format!("Error insertando en Gasto: {e}"))?;
    let rows = stream
        .into_first_result()
        .await
        .map_err(|e| format!("Error leyendo el ID de Gasto: {e}"))?;

    rows.first()
        .and_then(|row| row.get::<i32, _>("ID"))
        .ok_or_else(|| "No se obtuvo el ID del Gasto insertado.".to_string())
}

async fn insert_gasto_d(
    client: &mut SqlClient,
    gasto_id: i32,
    renglon: &GastoDPlan,
    referencia: &str,
) -> Result<(), String> {
    let sql = "INSERT INTO dbo.GastoD (\
                 ID, Renglon, RenglonSub, Concepto, Fecha, Referencia, Cantidad, \
                 Precio, Importe, ContUso, Proyecto, PorcentajeDeducible\
               ) VALUES (\
                 @P1, @P2, 0, @P3, GETDATE(), @P4, 1, @P5, @P6, @P7, @P8, 100\
               )";

    let renglon_numero = renglon.renglon as f64;
    let precio = renglon.precio;
    let referencia = referencia.to_string();

    let params: Vec<&dyn tiberius::ToSql> = vec![
        &gasto_id,
        &renglon_numero,
        &renglon.concepto,
        &referencia,
        &precio,
        &precio,
        &renglon.cont_uso,
        &renglon.proyecto,
    ];

    client
        .execute(sql, &params)
        .await
        .map_err(|e| format!("Error insertando en GastoD ({}): {e}", renglon.concepto))?;
    Ok(())
}

async fn insert_control(
    client: &mut SqlClient,
    plan: &MovementPlan,
    gasto_ids: &[i32],
) -> Result<(), String> {
    let sql = "IF NOT EXISTS (SELECT 1 FROM dbo.GastoNominaXML WHERE UUID = @P1) \
               INSERT INTO dbo.GastoNominaXML (\
                 UUID, Empresa, Proveedor, RutaXml, GastoID, GastoIDs, FechaProceso\
               ) VALUES (@P1, @P2, @P3, @P4, @P5, @P6, GETDATE())";

    let uuid = plan.uuid.clone();
    let empresa = plan
        .movimientos
        .first()
        .map(|m| m.empresa.clone())
        .unwrap_or_default();
    let proveedor = plan
        .proveedor
        .as_ref()
        .map(|p| p.clave.clone())
        .unwrap_or_default();
    let ruta = truncate(&plan.ruta_xml, 500);
    let gasto_id = gasto_ids.first().copied().unwrap_or(0);
    let gasto_ids_text = gasto_ids
        .iter()
        .map(|id| id.to_string())
        .collect::<Vec<_>>()
        .join(",");
    let params: Vec<&dyn tiberius::ToSql> = vec![
        &uuid,
        &empresa,
        &proveedor,
        &ruta,
        &gasto_id,
        &gasto_ids_text,
    ];

    client
        .execute(sql, &params)
        .await
        .map_err(|e| format!("Error registrando el control del XML: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separa_nombres_usando_curp() {
        let (nombres, paterno, materno) =
            split_name("JOSE GUADALUPE PEREZ GONZALEZ", Some("PEGJ790308HGTXXX01"));
        assert_eq!(nombres, "JOSE GUADALUPE");
        assert_eq!(paterno, "PEREZ");
        assert_eq!(materno, "GONZALEZ");
    }

    #[test]
    fn separa_tres_palabras() {
        let (nombres, paterno, materno) =
            split_name("AURORA RAMOS GARDUNO", Some("RAGA791222MGTMRR09"));
        assert_eq!(nombres, "AURORA");
        assert_eq!(paterno, "RAMOS");
        assert_eq!(materno, "GARDUNO");
    }

    #[test]
    fn calcula_fecha_de_nacimiento_del_rfc() {
        let fecha = birthdate_from_rfc("RADO010712235").unwrap();
        assert_eq!(fecha.format("%Y-%m-%d").to_string(), "2001-07-12");
    }

    #[test]
    fn obtiene_sexo_y_estado_de_la_curp() {
        let curp = "RAGA791222MGTMRR09";
        assert_eq!(sex_from_curp(curp).as_deref(), Some("Mujer"));
        assert_eq!(state_from_curp(curp).as_deref(), Some("GUANAJUATO"));
    }

    #[test]
    fn formatea_observacion_normal() {
        let fecha = NaiveDate::from_ymd_opt(2026, 9, 27).unwrap();
        assert_eq!(fmt_dd_mmm_yy(fecha), "27 sep 26");
    }

    #[test]
    fn fecha_emision_toma_la_fecha_de_timbrado_sin_hora() {
        assert_eq!(
            fecha_sin_hora(Some("2026-11-30T23:59:12"), "2026-12-01T00:00:00"),
            "2026-11-30"
        );
        assert_eq!(fecha_sin_hora(None, "2026-12-01T00:00:00"), "2026-12-01");
    }

    #[test]
    fn usa_solo_el_primer_nombre() {
        assert_eq!(first_word("JOSE GUADALUPE"), "JOSE");
        assert_eq!(first_word("DIANA CAROLINA"), "DIANA");
        assert_eq!(first_word("ANGEL"), "ANGEL");
    }

    #[test]
    fn conserva_el_proyecto_al_truncar() {
        let obs = "JOSE GUADALUPE PEREZ GONZALEZ NOM del 16 al 30 nov 26";
        let referencia = with_proyecto(obs, "HILVANA", 50);
        assert!(referencia.ends_with(" - HILVANA"));
        assert_eq!(referencia.chars().count(), 50);
        assert_eq!(
            with_proyecto("AURORA NOM", "HILVANA", 100),
            "AURORA NOM - HILVANA"
        );
    }
}
