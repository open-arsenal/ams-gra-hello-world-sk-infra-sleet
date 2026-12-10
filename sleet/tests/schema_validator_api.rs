//! Integration tests for the public `sleet` schema parser, facet compiler, and OMS JSON validator API.

use std::fs;

use serde_json::json;
use sleet::facets::CompiledFacets;
use sleet::schema::model::Facet;
use sleet::schema::parser::{SchemaError, parse};
use sleet::validator::{ValidationError, validate_oms_json};

const TEST_XSD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"
           targetNamespace="https://www.vdl.afrl.af.mil/programs/oam"
           version="002.5.0">
  <xs:simpleType name="CallsignType">
    <xs:restriction base="xs:string">
      <xs:pattern value="[A-Z]{3}[0-9]{2}"/>
      <xs:minLength value="5"/>
      <xs:maxLength value="5"/>
    </xs:restriction>
  </xs:simpleType>

  <xs:simpleType name="AltitudeMetersType">
    <xs:restriction base="xs:double">
      <xs:minInclusive value="-500.0"/>
      <xs:maxInclusive value="100000.0"/>
    </xs:restriction>
  </xs:simpleType>

  <xs:complexType name="BaseReportType" abstract="true">
    <xs:sequence>
      <xs:element name="Callsign" type="CallsignType"/>
    </xs:sequence>
  </xs:complexType>

  <xs:complexType name="PositionReportType">
    <xs:complexContent>
      <xs:extension base="BaseReportType">
        <xs:sequence>
          <xs:element name="Altitude" type="AltitudeMetersType"/>
          <xs:element name="Waypoints" type="xs:int" minOccurs="0" maxOccurs="unbounded"/>
          <xs:element name="ProhibitedField" type="xs:string" minOccurs="0" maxOccurs="0"/>
        </xs:sequence>
      </xs:extension>
    </xs:complexContent>
  </xs:complexType>

  <xs:element name="PositionReport" type="BaseReportType"/>
</xs:schema>
"#;

#[test]
fn public_library_parses_xsd_and_validates_oms_json_messages() {
    let temp_dir = tempfile::tempdir().expect("create temporary directory");
    let xsd_path = temp_dir.path().join("test_uci.xsd");
    fs::write(&xsd_path, TEST_XSD).expect("write test XSD");

    let schema = parse(&xsd_path).expect("parse valid XSD through public API");
    assert_eq!(schema.version.as_deref(), Some("002.5.0"));
    assert!(schema.is_global_element("PositionReport"));

    let valid_payload = json!({
        "PositionReport": {
            "$type": "PositionReportType",
            "Callsign": "VIP01",
            "Altitude": 1500.5,
            "Waypoints": [10, 20, 30]
        }
    });
    let result = validate_oms_json(&schema, &valid_payload)
        .expect("valid polymorphic PositionReport must pass validation");
    assert_eq!(result.message_name, "PositionReport");

    let abstract_without_type = json!({
        "PositionReport": {
            "Callsign": "VIP01"
        }
    });
    let err = validate_oms_json(&schema, &abstract_without_type)
        .expect_err("abstract base type without $type must fail");
    assert_eq!(
        err,
        ValidationError::AbstractTypeInstantiation {
            path: "PositionReport".to_owned(),
            type_name: "BaseReportType".to_owned(),
        }
    );

    let pattern_violation = json!({
        "PositionReport": {
            "$type": "PositionReportType",
            "Callsign": "bad12",
            "Altitude": 100.0
        }
    });
    let err = validate_oms_json(&schema, &pattern_violation)
        .expect_err("callsign violating pattern facet must fail");
    assert!(matches!(
        err,
        ValidationError::FacetViolation {
            ref path,
            ref facet,
            ..
        } if path == "PositionReport.Callsign" && facet == "pattern"
    ));

    let range_violation = json!({
        "PositionReport": {
            "$type": "PositionReportType",
            "Callsign": "VIP01",
            "Altitude": 250_000.0
        }
    });
    let err = validate_oms_json(&schema, &range_violation)
        .expect_err("altitude above maxInclusive must fail");
    assert!(matches!(
        err,
        ValidationError::FacetViolation {
            ref path,
            ref facet,
            ..
        } if path == "PositionReport.Altitude" && facet == "maxInclusive"
    ));

    let prohibited_violation = json!({
        "PositionReport": {
            "$type": "PositionReportType",
            "Callsign": "VIP01",
            "Altitude": 100.0,
            "ProhibitedField": "not-allowed"
        }
    });
    let err = validate_oms_json(&schema, &prohibited_violation)
        .expect_err("prohibited maxOccurs=0 field must fail");
    assert_eq!(
        err,
        ValidationError::ProhibitedMember {
            path: "PositionReport".to_owned(),
            member: "ProhibitedField".to_owned(),
        }
    );
}

#[test]
fn public_library_surfaces_malformed_xsd_and_facet_compilation_behavior() {
    let temp_dir = tempfile::tempdir().expect("create temporary directory");
    let broken_path = temp_dir.path().join("broken.xsd");
    fs::write(
        &broken_path,
        r#"<?xml version="1.0"?><xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"><xs:complexType name="Unclosed"></xs:schema>"#,
    )
    .expect("write malformed XSD");

    let err = parse(&broken_path).expect_err("malformed XML must return SchemaError::Xml");
    assert!(matches!(err, SchemaError::Xml { .. }));

    let (compiled, warnings) = CompiledFacets::compile(&[
        Facet::Enumeration("READY".to_owned()),
        Facet::Enumeration("STANDBY".to_owned()),
        Facet::MinLength(5),
        Facet::MaxLength(7),
    ]);
    assert!(warnings.is_empty());
    assert!(compiled.has_constraints());
    assert!(
        compiled
            .validate(&json!("READY"), "xs:string", "State")
            .is_ok()
    );

    let violation = compiled
        .validate(&json!("OFF"), "xs:string", "State")
        .expect_err("value outside enumeration must fail");
    assert_eq!(violation.path, "State");
    assert_eq!(violation.facet, "enumeration");
}
