use std::path::Path;

use roxmltree::{Document, Node};

use crate::models::nomina::{
    Concepto, Deduccion, Emisor, Incapacidad, Nomina, NominaDatos, NominaReceptor, OtroPago,
    Percepcion, Receptor,
};
use crate::utils::helpers;

/// Errores posibles durante el parseo de un CFDI de nómina.
#[derive(Debug, thiserror::Error)]
pub enum ParserError {
    #[error("No se pudo leer el archivo: {0}")]
    Io(#[from] std::io::Error),
    #[error("XML mal formado: {0}")]
    Xml(#[from] roxmltree::Error),
    #[error("El archivo no contiene un Comprobante CFDI válido")]
    NotCfdi,
    #[error("El CFDI no contiene el complemento de Nómina 1.2")]
    NotNomina,
}

/// Devuelve el primer hijo elemento con el nombre local indicado.
fn child<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    node.children()
        .find(|n| n.is_element() && n.tag_name().name() == name)
}

/// Devuelve todos los hijos elemento con el nombre local indicado.
fn children<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Vec<Node<'a, 'input>> {
    node.children()
        .filter(|n| n.is_element() && n.tag_name().name() == name)
        .collect()
}

fn attr(node: Node, name: &str) -> Option<String> {
    node.attribute(name).map(|s| s.trim().to_string())
}

fn attr_or_empty(node: Node, name: &str) -> String {
    attr(node, name).unwrap_or_default()
}

fn parse_concepto(node: Node) -> Concepto {
    Concepto {
        clave_prod_serv: attr_or_empty(node, "ClaveProdServ"),
        cantidad: helpers::num(node.attribute("Cantidad")),
        clave_unidad: attr_or_empty(node, "ClaveUnidad"),
        descripcion: attr_or_empty(node, "Descripcion"),
        valor_unitario: helpers::num(node.attribute("ValorUnitario")),
        importe: helpers::num(node.attribute("Importe")),
    }
}

fn parse_percepcion(node: Node) -> Percepcion {
    let importe_gravado = helpers::num(node.attribute("ImporteGravado"));
    let importe_exento = helpers::num(node.attribute("ImporteExento"));
    Percepcion {
        tipo_percepcion: attr_or_empty(node, "TipoPercepcion"),
        clave: attr_or_empty(node, "Clave"),
        concepto: attr_or_empty(node, "Concepto"),
        importe_gravado,
        importe_exento,
        importe_total: importe_gravado + importe_exento,
    }
}

fn parse_deduccion(node: Node) -> Deduccion {
    Deduccion {
        tipo_deduccion: attr_or_empty(node, "TipoDeduccion"),
        clave: attr_or_empty(node, "Clave"),
        concepto: attr_or_empty(node, "Concepto"),
        importe: helpers::num(node.attribute("Importe")),
    }
}

fn parse_otro_pago(node: Node) -> OtroPago {
    let subsidio_causado = child(node, "SubsidioAlEmpleo")
        .and_then(|n| helpers::opt_num(n.attribute("SubsidioCausado")));
    OtroPago {
        tipo_otro_pago: attr_or_empty(node, "TipoOtroPago"),
        clave: attr_or_empty(node, "Clave"),
        concepto: attr_or_empty(node, "Concepto"),
        importe: helpers::num(node.attribute("Importe")),
        subsidio_causado,
    }
}

fn parse_incapacidad(node: Node) -> Incapacidad {
    Incapacidad {
        dias_incapacidad: attr(node, "DiasIncapacidad")
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(0),
        tipo_incapacidad: attr_or_empty(node, "TipoIncapacidad"),
        importe_monetario: helpers::opt_num(node.attribute("ImporteMonetario")),
    }
}

fn parse_nomina_receptor(node: Node) -> NominaReceptor {
    NominaReceptor {
        curp: attr(node, "Curp"),
        num_seguridad_social: attr(node, "NumSeguridadSocial"),
        fecha_inicio_rel_laboral: attr(node, "FechaInicioRelLaboral"),
        antiguedad: attr(node, "Antiguedad"),
        tipo_contrato: attr(node, "TipoContrato"),
        sindicalizado: attr(node, "Sindicalizado"),
        tipo_jornada: attr(node, "TipoJornada"),
        tipo_regimen: attr(node, "TipoRegimen"),
        num_empleado: attr(node, "NumEmpleado"),
        departamento: attr(node, "Departamento"),
        puesto: attr(node, "Puesto"),
        riesgo_puesto: attr(node, "RiesgoPuesto"),
        periodicidad_pago: attr(node, "PeriodicidadPago"),
        banco: attr(node, "Banco"),
        cuenta_bancaria: attr(node, "CuentaBancaria"),
        salario_base_cot_apor: helpers::opt_num(node.attribute("SalarioBaseCotApor")),
        salario_diario_integrado: helpers::opt_num(node.attribute("SalarioDiarioIntegrado")),
        clave_ent_fed: attr(node, "ClaveEntFed"),
    }
}

fn parse_nomina_datos(node: Node) -> NominaDatos {
    let percepciones_node = child(node, "Percepciones");
    let deducciones_node = child(node, "Deducciones");
    let otros_pagos_node = child(node, "OtrosPagos");
    let incapacidades_node = child(node, "Incapacidades");

    let percepciones = percepciones_node
        .map(|n| children(n, "Percepcion").into_iter().map(parse_percepcion).collect())
        .unwrap_or_default();
    let deducciones = deducciones_node
        .map(|n| children(n, "Deduccion").into_iter().map(parse_deduccion).collect())
        .unwrap_or_default();
    let otros_pagos = otros_pagos_node
        .map(|n| children(n, "OtroPago").into_iter().map(parse_otro_pago).collect())
        .unwrap_or_default();
    let incapacidades = incapacidades_node
        .map(|n| {
            children(n, "Incapacidad")
                .into_iter()
                .map(parse_incapacidad)
                .collect()
        })
        .unwrap_or_default();

    let emisor = child(node, "Emisor");
    let receptor = child(node, "Receptor");

    NominaDatos {
        version: attr_or_empty(node, "Version"),
        tipo_nomina: attr_or_empty(node, "TipoNomina"),
        fecha_pago: attr_or_empty(node, "FechaPago"),
        fecha_inicial_pago: attr(node, "FechaInicialPago"),
        fecha_final_pago: attr(node, "FechaFinalPago"),
        num_dias_pagados: helpers::num(node.attribute("NumDiasPagados")),
        // Los totales viven en `nomina12:Nomina` (no en los nodos hijos):
        // `Percepciones` solo trae TotalGravado/TotalExento y `Deducciones`
        // desglosa TotalOtrasDeducciones/TotalImpuestosRetenidos.
        total_percepciones: helpers::num(node.attribute("TotalPercepciones")),
        total_deducciones: helpers::num(node.attribute("TotalDeducciones")),
        total_otros_pagos: helpers::num(node.attribute("TotalOtrosPagos")),
        total_gravado: percepciones_node
            .map(|n| helpers::num(n.attribute("TotalGravado")))
            .unwrap_or(0.0),
        total_exento: percepciones_node
            .map(|n| helpers::num(n.attribute("TotalExento")))
            .unwrap_or(0.0),
        registro_patronal: emisor.and_then(|n| attr(n, "RegistroPatronal")),
        rfc_patron_origen: emisor.and_then(|n| attr(n, "RfcPatronOrigen")),
        receptor: receptor.map(parse_nomina_receptor).unwrap_or_default(),
        percepciones,
        deducciones,
        otros_pagos,
        incapacidades,
    }
}

/// Parsea un archivo XML de CFDI de nómina (Comprobante 3.3/4.0 + Nómina 1.2).
pub fn parse_nomina(path: &Path) -> Result<Nomina, ParserError> {
    let raw = std::fs::read_to_string(path)?;
    let content = raw.trim_start_matches('\u{feff}');
    let doc = Document::parse(content)?;
    let root = doc.root_element();

    if root.tag_name().name() != "Comprobante" {
        return Err(ParserError::NotCfdi);
    }

    // El complemento de nómina puede venir con distintos prefijos (nomina12,
    // nomina, etc.); se busca por nombre local.
    let nomina_node = doc
        .descendants()
        .find(|n| n.is_element() && n.tag_name().name() == "Nomina")
        .ok_or(ParserError::NotNomina)?;

    let emisor = child(root, "Emisor")
        .map(|n| Emisor {
            rfc: attr_or_empty(n, "Rfc"),
            nombre: attr_or_empty(n, "Nombre"),
            regimen_fiscal: attr(n, "RegimenFiscal"),
        })
        .unwrap_or_default();

    let receptor = child(root, "Receptor")
        .map(|n| Receptor {
            rfc: attr_or_empty(n, "Rfc"),
            nombre: attr_or_empty(n, "Nombre"),
            regimen_fiscal: attr(n, "RegimenFiscalReceptor")
                .or_else(|| attr(n, "RegimenFiscal")),
            uso_cfdi: attr(n, "UsoCFDI"),
            domicilio_fiscal: attr(n, "DomicilioFiscalReceptor"),
        })
        .unwrap_or_default();

    let conceptos = child(root, "Conceptos")
        .map(|c| children(c, "Concepto").into_iter().map(parse_concepto).collect())
        .unwrap_or_default();

    let tfd = doc
        .descendants()
        .find(|n| n.is_element() && n.tag_name().name() == "TimbreFiscalDigital");
    let (uuid, fecha_timbrado) = match tfd {
        Some(t) => (attr_or_empty(t, "UUID"), attr(t, "FechaTimbrado")),
        None => (String::new(), None),
    };

    let nombre_archivo = helpers::file_name(path);
    if !helpers::is_valid_rfc(&emisor.rfc) {
        log::warn!(
            "RFC de emisor con formato inesperado en {}: '{}'",
            nombre_archivo,
            emisor.rfc
        );
    }
    if !helpers::is_valid_rfc(&receptor.rfc) {
        log::warn!(
            "RFC de receptor con formato inesperado en {}: '{}'",
            nombre_archivo,
            receptor.rfc
        );
    }

    Ok(Nomina {
        version: attr_or_empty(root, "Version"),
        uuid: uuid.to_uppercase(),
        tipo_comprobante: attr_or_empty(root, "TipoDeComprobante"),
        serie: attr(root, "Serie"),
        folio: attr(root, "Folio"),
        metodo_pago: attr(root, "MetodoPago"),
        forma_pago: attr(root, "FormaPago"),
        moneda: attr(root, "Moneda").unwrap_or_else(|| "MXN".to_string()),
        subtotal: helpers::num(root.attribute("SubTotal")),
        descuento: helpers::num(root.attribute("Descuento")),
        total: helpers::num(root.attribute("Total")),
        total_raw: attr_or_empty(root, "Total"),
        fecha_emision: attr_or_empty(root, "Fecha"),
        fecha_timbrado,
        lugar_expedicion: attr(root, "LugarExpedicion"),
        emisor,
        receptor,
        conceptos,
        datos: parse_nomina_datos(nomina_node),
        nombre_archivo,
        ruta_xml: path.to_string_lossy().to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOMINA_40: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<cfdi:Comprobante xmlns:cfdi="http://www.sat.gob.mx/cfd/4" xmlns:nomina12="http://www.sat.gob.mx/nomina12" Version="4.0" Fecha="2026-01-15T09:00:00" SubTotal="15000.00" Total="12450.00" Moneda="MXN" TipoDeComprobante="N" MetodoPago="PUE" FormaPago="03" LugarExpedicion="06600">
  <cfdi:Emisor Rfc="ATK010101ABC" Nombre="ATK Servicios SA de CV" RegimenFiscal="601"/>
  <cfdi:Receptor Rfc="GAFO850101HDF" Nombre="Juan Perez Lopez" RegimenFiscalReceptor="605" UsoCFDI="CN01" DomicilioFiscalReceptor="06600"/>
  <cfdi:Conceptos>
    <cfdi:Concepto ClaveProdServ="84111506" Cantidad="1" ClaveUnidad="ACT" Descripcion="Pago de nómina" ValorUnitario="15000.00" Importe="15000.00"/>
  </cfdi:Conceptos>
  <cfdi:Complemento>
    <nomina12:Nomina Version="1.2" TipoNomina="O" FechaPago="2026-01-15" FechaInicialPago="2026-01-01" FechaFinalPago="2026-01-15" NumDiasPagados="15" TotalPercepciones="15000.00" TotalDeducciones="2550.00" TotalOtrosPagos="0.00">
      <nomina12:Emisor RegistroPatronal="A1234567890" RfcPatronOrigen="ATK010101ABC"/>
      <nomina12:Receptor Curp="PELJ850101HDFRPN01" NumSeguridadSocial="12345678901" FechaInicioRelLaboral="2020-01-01" Antiguedad="P72W" TipoContrato="01" Sindicalizado="No" TipoJornada="01" TipoRegimen="02" NumEmpleado="EMP-001" Departamento="SISTEMAS" Puesto="DESARROLLADOR" RiesgoPuesto="1" PeriodicidadPago="04" Banco="012" CuentaBancaria="123456789012345678" SalarioBaseCotApor="500.00" SalarioDiarioIntegrado="500.00" ClaveEntFed="DIF"/>
      <nomina12:Percepciones TotalSueldos="15000.00" TotalGravado="15000.00" TotalExento="0.00">
        <nomina12:Percepcion TipoPercepcion="001" Clave="P001" Concepto="Sueldo" ImporteGravado="14000.00" ImporteExento="0.00"/>
        <nomina12:Percepcion TipoPercepcion="029" Clave="P002" Concepto="Vales de despensa" ImporteGravado="0.00" ImporteExento="1000.00"/>
      </nomina12:Percepciones>
      <nomina12:Deducciones TotalOtrasDeducciones="500.00" TotalImpuestosRetenidos="2050.00">
        <nomina12:Deduccion TipoDeduccion="002" Clave="D001" Concepto="ISR" Importe="2000.00"/>
        <nomina12:Deduccion TipoDeduccion="001" Clave="D002" Concepto="IMSS" Importe="550.00"/>
      </nomina12:Deducciones>
      <nomina12:OtrosPagos>
        <nomina12:OtroPago TipoOtroPago="002" Clave="OP001" Concepto="Subsidio al empleo" Importe="0.00">
          <nomina12:SubsidioAlEmpleo SubsidioCausado="0.00"/>
        </nomina12:OtroPago>
      </nomina12:OtrosPagos>
      <nomina12:Incapacidades>
        <nomina12:Incapacidad DiasIncapacidad="2" TipoIncapacidad="01" ImporteMonetario="100.00"/>
      </nomina12:Incapacidades>
    </nomina12:Nomina>
    <tfd:TimbreFiscalDigital xmlns:tfd="http://www.sat.gob.mx/TimbreFiscalDigital" UUID="b1b2c3d4-1111-2222-3333-444455556666" FechaTimbrado="2026-01-15T09:01:00"/>
  </cfdi:Complemento>
</cfdi:Comprobante>"#;

    #[test]
    fn parsea_nomina_12_completa() {
        let path = std::env::temp_dir().join("gastomina_test_nomina_40.xml");
        std::fs::write(&path, NOMINA_40).unwrap();

        let nomina = parse_nomina(&path).unwrap();
        assert_eq!(nomina.version, "4.0");
        assert_eq!(nomina.tipo_comprobante, "N");
        assert_eq!(nomina.uuid, "B1B2C3D4-1111-2222-3333-444455556666");
        assert_eq!(nomina.emisor.rfc, "ATK010101ABC");
        assert_eq!(nomina.receptor.nombre, "Juan Perez Lopez");
        assert_eq!(nomina.datos.version, "1.2");
        assert_eq!(nomina.datos.tipo_nomina, "O");
        assert_eq!(nomina.datos.fecha_pago, "2026-01-15");
        assert!((nomina.datos.num_dias_pagados - 15.0).abs() < 0.001);
        assert!((nomina.datos.total_percepciones - 15000.0).abs() < 0.001);
        assert!((nomina.datos.total_deducciones - 2550.0).abs() < 0.001);
        assert_eq!(nomina.datos.percepciones.len(), 2);
        assert_eq!(nomina.datos.deducciones.len(), 2);
        assert_eq!(nomina.datos.otros_pagos.len(), 1);
        assert_eq!(nomina.datos.incapacidades.len(), 1);
        assert_eq!(nomina.datos.receptor.num_empleado.as_deref(), Some("EMP-001"));
        assert_eq!(
            nomina.datos.registro_patronal.as_deref(),
            Some("A1234567890")
        );
        assert!((nomina.neto_calculado() - 12450.0).abs() < 0.001);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn parsea_los_ejemplos_del_repositorio() {
        let ejemplos = Path::new("../ejemplos");
        for (archivo, tipo, total) in [
            ("nomina-ordinaria", "O", 12450.0),
            ("nomina-extraordinaria", "E", 17000.0),
            ("nomina-con-avisos", "O", 11000.0),
        ] {
            let path = ejemplos.join(format!("{archivo}.xml"));
            let nomina = parse_nomina(&path).expect("el ejemplo debe parsear");
            assert_eq!(nomina.datos.tipo_nomina, tipo, "{archivo}");
            assert!((nomina.total - total).abs() < 0.001, "{archivo}");
        }
    }

    #[test]
    fn serializa_campos_en_camel_case_para_el_frontend() {
        let path = Path::new("../ejemplos/nomina-ordinaria.xml");
        let nomina = parse_nomina(path).expect("el ejemplo debe parsear");
        let json = serde_json::to_value(&nomina).unwrap();

        assert_eq!(json["datos"]["totalPercepciones"], 15000.0);
        assert_eq!(json["datos"]["receptor"]["numEmpleado"], "EMP-001");
        assert_eq!(json["datos"]["percepciones"][0]["importeTotal"], 14000.0);
        assert!(json["rutaXml"].is_string());
    }

    #[test]
    fn rechaza_cfdi_sin_complemento_de_nomina() {
        let path = std::env::temp_dir().join("gastomina_test_sin_nomina.xml");
        std::fs::write(
            &path,
            r#"<cfdi:Comprobante xmlns:cfdi="http://www.sat.gob.mx/cfd/4" Version="4.0" Total="100.00"><cfdi:Emisor Rfc="XAXX010101000"/></cfdi:Comprobante>"#,
        )
        .unwrap();

        let error = parse_nomina(&path).unwrap_err();
        assert!(matches!(error, ParserError::NotNomina));

        let _ = std::fs::remove_file(&path);
    }
}
