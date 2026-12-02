//! Simulación de los movimientos de Gasto Nómina.
//!
//! Calcula, **sin escribir en la base de datos**, lo que se insertaría en
//! `Prov`, `Personal`, `Gasto`, `GastoD` y `Concepto` para cada XML.
//! Sirve para revisar el resultado antes de habilitar la inserción real.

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
    next_pro: i64,
    /// Clave propuesta para cada RFC que no existe en Prov (una por RFC).
    new_by_rfc: HashMap<String, String>,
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
             WHERE UPPER(LTRIM(RTRIM(RFC))) IN ({})",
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

    let max_pro = query_rows(
        client,
        "SELECT MAX(TRY_CAST(SUBSTRING(LTRIM(RTRIM(Proveedor)), 5, 20) AS INT)) AS MaxPro \
         FROM Prov WHERE Proveedor LIKE 'PRO-%'",
    )
    .await?
    .first()
    .and_then(|r| r.get::<i32, _>("MaxPro"))
    .unwrap_or(0) as i64;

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
        next_pro: max_pro + 1,
        new_by_rfc: HashMap::new(),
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

    let candidatos = snapshot.prov_by_rfc.get(&rfc).cloned().unwrap_or_default();
    let (clave, nuevo, existente, revision) = match candidatos.first() {
        Some(_) => {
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
            (elegido.clave.clone(), false, Some(elegido.clone()), revision)
        }
        None => {
            let clave = snapshot
                .new_by_rfc
                .get(&rfc)
                .cloned()
                .unwrap_or_else(|| {
                    let clave = format!("PRO-{:04}", snapshot.next_pro);
                    snapshot.next_pro += 1;
                    snapshot.new_by_rfc.insert(rfc.clone(), clave.clone());
                    clave
                });
            (clave, true, None, None)
        }
    };

    let nombres = split_name(&empleado, curp.as_deref()).0;

    let proveedor = ProviderPlan {
        clave: clave.clone(),
        nuevo,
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
    if !nuevo {
        if let Some(tipo) = proveedor.tipo_actual.as_deref() {
            if !tipo.eq_ignore_ascii_case("Proveedor") {
                avisos.push(format!("El proveedor existente tiene Tipo '{tipo}'."));
            }
        }
    }
    if nuevo {
        avisos.push(format!(
            "Se dará de alta el proveedor {clave} (no tiene proyecto asignado)."
        ));
    }

    let (estado, mensaje) = if let Some(mensaje) = revision {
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
    let observaciones = truncate(&build_observaciones(nomina, nombres, finiquito), 100);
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
    }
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
}
