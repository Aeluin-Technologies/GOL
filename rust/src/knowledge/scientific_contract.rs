//! Scientific result kinds remain distinct even with identical payloads.

use super::{ResultKind, ScientificContract};
use crate::instance::InstanceBody;
use crate::{ModuleVersion, Version};

type TestResult = Result<(), Box<dyn std::error::Error>>;

pub(super) const KINDS: [(&str, ResultKind); 16] = [
    ("Observation", ResultKind::Observation),
    ("Assertion", ResultKind::Assertion),
    ("Deduction", ResultKind::Deduction),
    ("Association", ResultKind::Association),
    ("Probability", ResultKind::Probability),
    ("IdentityHypothesis", ResultKind::IdentityHypothesis),
    ("RelationHypothesis", ResultKind::RelationHypothesis),
    ("Decision", ResultKind::Decision),
    ("Prediction", ResultKind::Prediction),
    ("Mechanism", ResultKind::Mechanism),
    ("Intervention", ResultKind::Intervention),
    ("Identification", ResultKind::Identification),
    ("Bound", ResultKind::Bound),
    ("Estimate", ResultKind::Estimate),
    ("Simulation", ResultKind::Simulation),
    ("Abstention", ResultKind::Abstention),
];

pub(super) fn body(
    kind: &str,
    payload: &str,
) -> Result<InstanceBody, serde_json::Error> {
    serde_json::from_value(serde_json::json!({"fields":{
        "contractModule":"study.port","contractVersion":"1.0.0","contractName":kind,
        "subjectModule":"study.subject","subjectVersion":"1.0.0","subjectName":"Effect",
        "payloadModule":"study.data","payloadVersion":"1.0.0","payloadName":payload,
        "kind":kind
    }}))
}

#[cfg(feature = "parser")]
#[test]
fn standard_declaration_compiles_and_enumerates_exactly_the_checked_kinds()
-> TestResult {
    use sha2::{Digest, Sha256};

    use crate::semantic::{Environment, analyze_project};
    use crate::syntax::parse_sources;
    let [profile] = super::scientific_sources();
    assert_eq!(profile.name, "std/science.gol");
    assert_eq!(
        super::standard_sources().map(|source| source.name),
        [
            "std/foundation.gol",
            "std/measurement.gol",
            "std/evidence.gol",
            "std/operations.gol",
        ]
    );
    assert_eq!(
        format!("{:x}", Sha256::digest(profile.text.as_bytes())),
        "24ed2dc9e6ffd7bc1610af80a908603c2c6660db33e0561084c4a07a53f1507f"
    );
    let sources = super::standard_sources()
        .into_iter()
        .chain(super::scientific_sources());
    let mut modules = parse_sources(sources).collect::<Result<Vec<_>, _>>()?;
    modules.push(crate::syntax::parse_source(
        "study.gol",
        r#"
        ontology study.results version "1.0.0" {
            import gol.science version "1.0.0" as science;
            entity Receipt {
                key number: u64;
                field output: Ref<science.ResultContract>;
            }
        }
    "#,
    )?);
    let registry = crate::ExternalTypeRegistry::default();
    let project = analyze_project(&modules, &Environment::new(&registry))?;
    let science = project
        .modules()
        .get(&"gol.science".parse::<crate::OntologyId>()?)
        .ok_or("missing science")?;
    let Some(crate::Declaration::Enum(kind)) =
        science.declarations().get("ResultKind")
    else {
        return Err("missing result kinds".into());
    };
    assert_eq!(
        kind.variants
            .iter()
            .map(crate::Name::as_str)
            .collect::<std::collections::BTreeSet<_>>(),
        KINDS.map(|(name, _)| name).into()
    );
    assert!(science.declarations().get("ResultContract").is_some());
    Ok(())
}

#[test]
fn rejects_wrong_declarations_unknown_kinds_and_malformed_pins() -> TestResult
{
    let owner =
        ModuleVersion::new("gol.science".parse()?, Version::new(1, 0, 0));
    let declaration = owner.reference("ResultContract".parse()?);
    let stale =
        ModuleVersion::new("gol.science".parse()?, Version::new(1, 0, 1));
    let original = body("Association", "Score")?;
    for wrong in [
        ModuleVersion::new("other.science".parse()?, Version::new(1, 0, 0))
            .reference("ResultContract".parse()?),
        stale.reference("ResultContract".parse()?),
        owner.reference("ResultKind".parse()?),
    ] {
        assert!(ScientificContract::decode(&wrong, &original).is_err());
    }
    for (field, invalid) in [
        ("kind", "Truth"),
        ("kind", "association"),
        ("contractModule", "bad module"),
        ("payloadName", ""),
        ("payloadVersion", "latest"),
        ("subjectName", "not a name"),
        ("extra", "ignored"),
    ] {
        let mut hostile = original.clone();
        hostile
            .fields
            .insert(field.to_owned(), serde_json::json!(invalid));
        assert!(ScientificContract::decode(&declaration, &hostile).is_err());
    }
    for field in original.fields.keys() {
        let mut missing = original.clone();
        missing.fields.remove(field);
        assert!(ScientificContract::decode(&declaration, &missing).is_err());
        missing.fields.insert(field.clone(), serde_json::json!(42));
        assert!(ScientificContract::decode(&declaration, &missing).is_err());
    }
    let mut overlong = original.clone();
    overlong
        .fields
        .insert("subjectName".to_owned(), serde_json::json!("x".repeat(257)));
    assert!(ScientificContract::decode(&declaration, &overlong).is_err());
    let mut relation = original;
    relation.roles.insert("extra".to_owned(), Vec::new());
    assert!(ScientificContract::decode(&declaration, &relation).is_err());
    Ok(())
}

#[test]
fn same_payload_preserves_all_sixteen_result_kinds_and_pins() -> TestResult {
    let owner =
        ModuleVersion::new("gol.science".parse()?, Version::new(1, 0, 0));
    let declaration = owner.reference("ResultContract".parse()?);
    let pin = |module: &str,
               name: &str|
     -> Result<crate::SymbolRef, Box<dyn std::error::Error>> {
        Ok(ModuleVersion::new(module.parse()?, Version::new(1, 0, 0))
            .reference(name.parse()?))
    };
    for (name, kind) in KINDS {
        let decoded =
            ScientificContract::decode(&declaration, &body(name, "Score")?)?;
        assert_eq!(decoded.kind(), kind);
        assert_eq!(decoded.key(), &pin("study.port", name)?);
        assert_eq!(decoded.subject(), &pin("study.subject", "Effect")?);
        assert_eq!(decoded.payload(), &pin("study.data", "Score")?);
    }
    Ok(())
}
