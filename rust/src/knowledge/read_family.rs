//! Differential and negative tests of local immutable alternatives.
use std::collections::BTreeSet;

use super::{Endpoint, ListProfile, ReadFamily, Restriction};
use crate::authorization::{Clearance, Computation, Flow};
use crate::shapes::Schema;
use crate::{Classification, Name, Ontology, TypeRef};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn context() -> Result<Computation, Box<dyn std::error::Error>> {
    Ok(Computation::from_inputs(
        Clearance::new(Classification::Restricted),
        Flow::new(Classification::Public),
    )?)
}

fn list(
    schema: &Schema,
    name: &str,
    max: u32,
) -> Result<TypeRef, Box<dyn std::error::Error>> {
    Ok(TypeRef::List {
        element: Box::new(TypeRef::Named(
            schema.module().reference(name.parse()?),
        )),
        max_length: std::num::NonZeroU32::new(max).ok_or("zero")?,
    })
}

fn endpoint<'a>(
    ty: &'a TypeRef,
    restriction: Restriction<'a>,
) -> Endpoint<'a> {
    Endpoint {
        ty,
        restriction,
        profile: ListProfile::Immutable,
    }
}

const TYPES: &str = r#"
module example version "1.0.0";
refine Score = i64[0..4];
refine High = Score[2..4] @requires(high.read);
refine Other = i64[0..4];
union Choice { Good: High; Missing: bool; }
union Copy { Good: High; Missing: bool; }
"#;

#[test]
fn rejects_empty_meet_or_unsound_widening_before_selection() -> TestResult {
    let schema = Schema::compile(TYPES)?;
    let module = Ontology::new(schema.module().clone());
    let high = list(&schema, "High", 1)?;
    let score = list(&schema, "Score", 2)?;
    let slot: Name = "sample".parse()?;
    let source = endpoint(&high, Restriction::Integer(0, 3));
    let target = endpoint(&score, Restriction::Integer(2, 3));
    let check =
        |p, c| ReadFamily::check(&schema, &module, &[(&slot, p)], c).is_ok();
    assert!(check(source, target));
    assert!(!check(endpoint(&high, Restriction::Integer(0, 1)), target));
    assert!(!check(endpoint(&high, Restriction::Declared), target));
    assert!(!check(
        Endpoint {
            profile: ListProfile::Legacy,
            ..source
        },
        target
    ));
    assert!(!check(
        source,
        Endpoint {
            profile: ListProfile::Legacy,
            ..target
        }
    ));
    Ok(())
}

#[test]
fn scalar_meets_match_finite_membership_oracle() -> TestResult {
    let schema = Schema::compile(TYPES)?;
    let module = Ontology::new(schema.module().clone());
    let high = list(&schema, "High", 1)?;
    let score = list(&schema, "Score", 2)?;
    let slot: Name = "one".parse()?;
    for a in -1..=5 {
        for b in -1..=5 {
            let from = (2..=4)
                .filter(|x| a <= *x && *x <= b)
                .collect::<BTreeSet<_>>();
            for c in -1..=5 {
                for d in -1..=5 {
                    let into = (0..=4)
                        .filter(|x| c <= *x && *x <= d)
                        .collect::<BTreeSet<_>>();
                    let inputs =
                        [(&slot, endpoint(&high, Restriction::Integer(a, b)))];
                    let result = ReadFamily::check(
                        &schema,
                        &module,
                        &inputs,
                        endpoint(&score, Restriction::Integer(c, d)),
                    );
                    assert_eq!(
                        result.is_ok(),
                        !from.is_empty() && from.is_subset(&into)
                    );
                    if let Ok(family) = result {
                        for value in -1..=5 {
                            let bytes = value.to_string();
                            assert_eq!(
                                family
                                    .observe(
                                        &mut context()?,
                                        &slot,
                                        &BTreeSet::new(),
                                        family.requirements(),
                                        &[bytes.as_bytes()]
                                    )
                                    .is_ok(),
                                from.contains(&value)
                            );
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
fn tags_are_closed_nominal_and_payload_checked() -> TestResult {
    let schema = Schema::compile(TYPES)?;
    let module = Ontology::new(schema.module().clone());
    let union = list(&schema, "Choice", 1)?;
    let copy = list(&schema, "Copy", 1)?;
    let slot: Name = "one".parse()?;
    let tags = [Name::try_from("Good".to_owned())?];
    let restricted = endpoint(&union, Restriction::Tags(&tags));
    let wide = endpoint(&union, Restriction::Declared);
    let family =
        ReadFamily::check(&schema, &module, &[(&slot, restricted)], wide)?;
    assert!(
        ReadFamily::check(&schema, &module, &[(&slot, wide)], restricted)
            .is_err()
    );
    assert!(
        ReadFamily::check(
            &schema,
            &module,
            &[(&slot, restricted)],
            endpoint(&copy, Restriction::Declared)
        )
        .is_err()
    );
    for bad in [
        vec![],
        vec!["Other".parse()?],
        vec!["Good".parse()?, "Good".parse()?],
    ] {
        assert!(
            ReadFamily::check(
                &schema,
                &module,
                &[(&slot, endpoint(&union, Restriction::Tags(&bad)))],
                wide
            )
            .is_err()
        );
    }
    for (bytes, ok) in [
        (r#"{"tag":"Good","value":2}"#, true),
        (r#"{"tag":"Good","value":1}"#, false),
        (r#"{"tag":"Missing","value":false}"#, false),
    ] {
        let mut ctx = context()?;
        assert_eq!(
            family
                .observe(
                    &mut ctx,
                    &slot,
                    &BTreeSet::new(),
                    family.requirements(),
                    &[bytes.as_bytes()]
                )
                .is_ok(),
            ok
        );
        assert_eq!(ctx.current_label().is_ok(), ok);
    }
    Ok(())
}

#[test]
fn unselected_alias_controls_empty_and_nonempty_reads() -> TestResult {
    let schema = Schema::compile(TYPES)?;
    let mut module = Ontology::new(schema.module().clone());
    let alias = schema.module().reference("Guarded".parse()?);
    module.declare(
        "Guarded".parse()?,
        crate::Declaration::TypeAlias(crate::TypeAlias::new(list(
            &schema, "High", 1,
        )?)),
    )?;
    let guarded = TypeRef::Named(alias.clone());
    let raw = list(&schema, "Score", 2)?;
    let a: Name = "a".parse()?;
    let b: Name = "b".parse()?;
    let wide = endpoint(&raw, Restriction::Declared);
    let alt = endpoint(&guarded, Restriction::Declared);
    let family =
        ReadFamily::check(&schema, &module, &[(&a, wide), (&b, alt)], wide)?;
    let aliases = BTreeSet::from([alias]);
    assert_eq!(family.aliases().cloned().collect::<BTreeSet<_>>(), aliases);
    assert_eq!(
        family.requirements().obligations,
        ["high.read".parse()?].into()
    );
    for bytes in [&[][..], &[b"0".as_slice()]] {
        assert!(
            family
                .observe(
                    &mut context()?,
                    &a,
                    &BTreeSet::new(),
                    family.requirements(),
                    bytes
                )
                .is_err()
        );
        assert!(
            family
                .observe(
                    &mut context()?,
                    &a,
                    &aliases,
                    &crate::shapes::Requirements::default(),
                    bytes
                )
                .is_err()
        );
        let value = family.observe(
            &mut context()?,
            &a,
            &aliases,
            family.requirements(),
            bytes,
        )?;
        assert!(std::ptr::eq(value.family(), std::ptr::from_ref(&family)));
        assert_eq!(value.slot(), &a);
        assert_eq!(value.observed().view().producer(), &raw);
        assert_eq!(value.observed().requirements(), family.requirements());
    }
    assert!(
        ReadFamily::check(&schema, &module, &[(&a, wide), (&a, alt)], wide)
            .is_err()
    );
    assert!(ReadFamily::check(&schema, &module, &[], wide).is_err());
    let legacy = Endpoint {
        profile: ListProfile::Legacy,
        ..wide
    };
    assert!(
        ReadFamily::check(&schema, &module, &[(&a, legacy)], wide).is_ok()
    );
    Ok(())
}

#[test]
fn legacy_controls_each_axis_and_rejects_unrelated_types() -> TestResult {
    let schema = Schema::compile(TYPES)?;
    let module = Ontology::new(schema.module().clone());
    let high = list(&schema, "High", 1)?;
    let score = list(&schema, "Score", 1)?;
    let wider = list(&schema, "Score", 2)?;
    let other = list(&schema, "Other", 1)?;
    let slot: Name = "one".parse()?;
    for (p, c) in [(&high, &score), (&score, &wider)] {
        let input = endpoint(p, Restriction::Declared);
        let output = endpoint(c, Restriction::Declared);
        assert!(
            ReadFamily::check(&schema, &module, &[(&slot, input)], output)
                .is_ok()
        );
        assert!(
            ReadFamily::check(
                &schema,
                &module,
                &[(
                    &slot,
                    Endpoint {
                        profile: ListProfile::Legacy,
                        ..input
                    }
                )],
                output
            )
            .is_err()
        );
        assert!(
            ReadFamily::check(
                &schema,
                &module,
                &[(&slot, input)],
                Endpoint {
                    profile: ListProfile::Legacy,
                    ..output
                }
            )
            .is_err()
        );
    }
    let input = endpoint(&other, Restriction::Integer(1, 2));
    assert!(
        ReadFamily::check(
            &schema,
            &module,
            &[(&slot, input)],
            endpoint(&score, Restriction::Declared)
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn budget_charges_repeated_guards_before_deduplication() -> TestResult {
    let schema = Schema::compile(
        r#"module budget version "1.0.0";
        refine Grade = i64[0..4] @requires(a) @requires(b) @requires(c)
         @requires(d) @requires(e) @requires(f) @requires(g) @requires(h);"#,
    )?;
    let module = Ontology::new(schema.module().clone());
    let ty = list(&schema, "Grade", 1)?;
    let value = endpoint(&ty, Restriction::Declared);
    let names = (0..33)
        .map(|i| format!("s{i}").parse::<Name>())
        .collect::<Result<Vec<_>, _>>()?;
    let inputs = names.iter().map(|name| (name, value)).collect::<Vec<_>>();
    assert!(ReadFamily::check(&schema, &module, &inputs, value).is_err());
    let slots = inputs.get(..32).ok_or("short roster")?;
    let family = ReadFamily::check(&schema, &module, slots, value)?;
    assert_eq!(family.requirements().obligations.len(), 8);
    let heavier = Schema::compile(
        r#"module budget version "1.0.0";
        refine Grade = i64[0..4] @requires(a) @requires(b) @requires(c)
         @requires(d) @requires(e) @requires(f) @requires(g) @requires(h) @requires(i);"#,
    )?;
    assert!(matches!(
        ReadFamily::check(&heavier, &module, slots, value),
        Err(crate::shapes::Error::Limit)
    ));
    Ok(())
}
