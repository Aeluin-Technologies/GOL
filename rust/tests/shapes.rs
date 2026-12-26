//! Exercise the closed, immutable type profile across compilation and use.
#![cfg(feature = "archive")]

use galadril_ontology::authorization::{Clearance, Computation, Flow};
use galadril_ontology::shapes::{Error, Requirements, Schema};
use galadril_ontology::{Classification, ModuleVersion, Version};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const EXAMPLE: &str = r#"
    module sensor.data version "1.0.0";
    refine Percent = i64[0..100] @label(Internal) @requires(sensor.read);
    refine High = Percent[80..100];
    interface Reading { value: Percent; }
    interface Located extends Reading { value: Percent; site: String; }
    record Sample implements Located @compartment(lab) {
        site: String;
        value: High;
    }
    record Audited extends Sample @requires(audit.read) {
        value: High;
        site: String;
        checked: bool;
    }
    record Envelope<T: Reading> @destination(Archive) { source: T; }
    instantiate Message = Envelope<Sample>;
    instantiate AnyMessage = Envelope<Reading>;
    union Outcome @purpose(review) {
        Data: AnyMessage;
        Missing: bool;
    }
"#;

#[test]
fn assignments_preserve_ancestry_arguments_ranges_and_versions() -> TestResult
{
    let schema = Schema::compile(EXAMPLE)?;
    assert!(schema.assignable("Audited", "Reading"));
    assert!(schema.assignable("High", "Percent"));
    assert!(!schema.assignable("Percent", "High"));
    assert!(schema.assignable("Message", "AnyMessage"));
    assert!(!schema.assignable("AnyMessage", "Message"));
    assert!(!schema.assignable("MissingType", "MissingType"));
    assert!(!schema.assignable("Envelope", "Envelope"));
    let old =
        ModuleVersion::new("sensor.data".parse()?, Version::new(0, 9, 0));
    let current = schema.module().reference("Sample".parse()?);
    let consumer = schema.module().reference("Reading".parse()?);
    assert!(schema.assignable_pinned(&current, &consumer));
    assert!(
        !schema
            .assignable_pinned(&old.reference("Sample".parse()?), &consumer)
    );
    Ok(())
}

#[test]
fn closed_records_and_discriminators_check_concrete_values() -> TestResult {
    let schema = Schema::compile(EXAMPLE)?;
    let value = br#"{"tag":"Data","value":{"fields":{"source":{"fields":{"site":"A","value":80},"type":"Sample"}},"type":"Message"}}"#;
    schema.validate("Outcome", value)?;
    schema.validate("Outcome", br#"{"tag":"Missing","value":false}"#)?;
    for invalid in [
        r#"{"tag":"Unknown","value":false}"#,
        r#"{"tag":"Data","value":false}"#,
        r#"{"tag":"Missing","value":0}"#,
        r#"{"tag":"Missing","value":false,"extra":null}"#,
        r#"{"tag":"Missing","tag":"Missing","value":false}"#,
    ] {
        assert!(schema.validate("Outcome", invalid.as_bytes()).is_err());
    }
    for invalid in [
        r#"{"fields":{"value":80},"type":"Reading"}"#,
        r#"{"fields":{"site":"A","value":79},"type":"Sample"}"#,
        r#"{"fields":{"site":"A","value":80.0},"type":"Sample"}"#,
        r#"{"fields":{"extra":0,"site":"A","value":80},"type":"Sample"}"#,
        r#"{"fields":{"value":80},"type":"Sample"}"#,
    ] {
        assert!(schema.validate("Reading", invalid.as_bytes()).is_err());
    }
    Ok(())
}

#[test]
fn requirements_follow_all_branches_and_survive_dynamic_observation()
-> TestResult {
    let schema = Schema::compile(EXAMPLE)?;
    let floor = schema.requirements("Outcome")?;
    assert_eq!(floor.flow.classification, Classification::Internal);
    assert_eq!(floor.flow.compartments, ["lab".parse()?].into());
    assert_eq!(floor.flow.purposes, Some(["review".parse()?].into()));
    assert_eq!(floor.flow.destinations, Some(["Archive".parse()?].into()));
    assert_eq!(
        floor.obligations,
        ["sensor.read".parse()?, "audit.read".parse()?].into()
    );
    let mut clearance = Clearance::new(Classification::Restricted);
    clearance.compartments.insert("lab".parse()?);
    let mut context = Computation::from_inputs(
        clearance,
        Flow::new(Classification::Confidential),
    )?;
    let actual = Requirements {
        flow: Flow::new(Classification::Public),
        obligations: ["tenant.read".parse()?].into(),
    };
    let observed = schema.observe(
        &mut context,
        "Outcome",
        br#"{"tag":"Missing","value":false}"#,
        &actual,
    )?;
    assert_eq!(observed.flow.classification, Classification::Confidential);
    assert_eq!(observed.flow, *context.current_label()?);
    assert_eq!(observed.obligations.len(), 3);
    assert!(
        schema
            .observe(&mut context, "Outcome", b"false", &actual)
            .is_err()
    );
    assert!(context.current_label().is_err());
    Ok(())
}

#[test]
fn invalid_declarations_do_not_reach_a_compiled_schema() {
    for body in [
        "refine Empty = i64[1..0];",
        "refine Overflow = i64[-9223372036854775809..1];",
        "refine A = i64[0..1]; refine B = A[0..2];",
        "refine A = B[0..1]; refine B = A[0..1];",
        "record A { a: i64; a: i64; }",
        "interface A extends B { a: i64; } interface B extends A { a: i64; }",
        "record A { x: A; }",
        "record A<T: Missing> { item: T; }",
        "record A<T: bool> { item: T; } instantiate Bad = A<i64>;",
        "record A<T: bool> { item: T; } record B { item: A; }",
        "record A<T: bool> { item: T; } instantiate A1 = A<bool>; instantiate A2 = A<bool>;",
        "interface A { x: i64; } record B implements A { other: String; }",
        "refine A = i64[1..5]; interface B { x: A; } record C implements B { x: i64; }",
        "union U { A: i64; A: bool; }",
        "union U { A: i64; B: Absent; }",
        "record R @label(Internal) @label(Public) { a: i64; }",
        "record R @label(Unknown) { a: i64; }",
        "record R @destination() { a: i64; }",
    ] {
        let source = format!(r#"module m version "1.0.0"; {body}"#);
        assert!(Schema::compile(&source).is_err(), "{body}");
    }
}

#[test]
fn canonical_types_replay_sorted_declarations_and_reject_malleability()
-> TestResult {
    let a = r#"module m version "1.0.0"; record Box { y: bool; x: A; } refine A = i64[-1..1];"#;
    let b = r#"module m version "1.0.0";
        // equivalent declaration order
        refine A=i64[-1..1]; record Box { x:A; y:bool; }"#;
    let mut bytes = Schema::compile(a)?.canonical_bytes()?;
    let frozen = br#"module m version"1.0.0";refine A=i64[-1..1];record Box{x:A;y:bool;}"#;
    let mut expected = b"GOLT\x01\0\0\0\x43".to_vec();
    expected.extend_from_slice(frozen);
    assert_eq!(bytes, expected);
    assert_eq!(bytes, Schema::compile(b)?.canonical_bytes()?);
    assert_eq!(bytes, Schema::from_bytes(&bytes)?.canonical_bytes()?);
    for end in 0..bytes.len() {
        let prefix = bytes.get(..end).ok_or("invalid prefix")?;
        assert!(Schema::from_bytes(prefix).is_err());
    }
    bytes.push(b' ');
    assert!(Schema::from_bytes(&bytes).is_err());
    assert!(Schema::from_bytes(&vec![0; 1_000_000]).is_err());
    assert_eq!(
        Schema::compile(&"a".repeat(1_000_000)).err(),
        Some(Error::Limit)
    );
    Ok(())
}

#[test]
fn interval_refinements_follow_the_finite_membership_oracle() -> TestResult {
    for lo in -3..=3 {
        for hi in lo..=3 {
            let source = format!(
                r#"module m version "1.0.0"; refine A = i64[{lo}..{hi}];"#
            );
            let schema = Schema::compile(&source)?;
            for candidate in -4..=4 {
                assert_eq!(
                    schema
                        .validate("A", candidate.to_string().as_bytes())
                        .is_ok(),
                    (lo..=hi).contains(&candidate)
                );
            }
        }
    }
    Ok(())
}

#[test]
fn branch_dependencies_narrow_release_and_poison_insufficient_clearance()
-> TestResult {
    let schema = Schema::compile(
        r#"module m version "1.0.0";
      refine Count = i64[0..10] @destination(A) @destination(B);
      union State @destination(B) @destination(C) {
          Absent: bool;
          Present: Count;
      }
      record Guarded @label(Restricted) @purpose(review) { state: State; }
      record Export @purpose(report) { payload: Guarded; }"#,
    )?;
    let export = schema.requirements("Export")?;
    assert_eq!(export.flow.destinations, Some(["B".parse()?].into()));
    assert_eq!(export.flow.purposes, Some(Default::default()));
    let mut context = Computation::from_inputs(
        Clearance::new(Classification::Confidential),
        Flow::new(Classification::Public),
    )?;
    assert!(
        schema
            .observe(&mut context, "Guarded", b"{}", &Requirements::default())
            .is_err()
    );
    assert!(context.current_label().is_err());
    assert_eq!(Schema::from_bytes(&schema.canonical_bytes()?)?, schema);
    Ok(())
}

#[test]
fn recursion_has_a_base_case_and_bounded_inspection() -> TestResult {
    let schema = Schema::compile(
        r#"module m version "1.0.0";
        union List { End: bool; Next: Cons; }
        record Cons { head: i64; tail: List; }
    "#,
    )?;
    let mut payload = r#"{"tag":"End","value":true}"#.to_owned();
    for depth in 1..=17 {
        payload = format!(
            r#"{{"tag":"Next","value":{{"fields":{{"head":1,"tail":{payload}}},"type":"Cons"}}}}"#
        );
        assert_eq!(
            schema.validate("List", payload.as_bytes()).is_ok(),
            depth < 16
        );
    }
    Ok(())
}

#[test]
fn repeated_implementations_are_monotone_in_the_static_floor() -> TestResult {
    let mut body =
        r#"module m version "1.0.0"; interface Base { value: String; }"#
            .to_owned();
    let mut previous = Requirements::default();
    for i in 0..16 {
        body.push_str(&format!(
            "record R{i} implements Base @requires(g{i}) {{ value: String; }}"
        ));
        let schema = Schema::compile(&body)?;
        let floor = schema.requirements("Base")?;
        assert_eq!(previous.join(floor), *floor);
        assert_eq!(floor.obligations.len(), i + 1);
        previous.clone_from(floor);
    }
    Ok(())
}

#[test]
fn admission_sees_unused_templates_and_separates_resolved_floors() -> TestResult
{
    let schema = Schema::compile(
        r#"module m version "1.0.0";
      record Unused<T: i64> @requires(unused.read) { value: T; }
      refine Count = i64[0..100] @requires(counter.read);
      record Batch { total: Count; }"#,
    )?;
    let guard = "unused.read".parse()?;
    assert_eq!(schema.policies().count(), 3);
    assert!(
        schema
            .policies()
            .any(|policy| policy.obligations.contains(&guard))
    );
    assert_eq!(schema.floors().count(), 5);
    for (name, floor) in schema.floors() {
        assert_eq!(schema.requirements(name.as_str())?, floor);
        assert!(!floor.obligations.contains(&guard));
    }
    assert_eq!(
        schema.requirements("Batch")?.obligations,
        ["counter.read".parse()?].into()
    );
    Ok(())
}
