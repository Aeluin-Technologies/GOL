//! Counterexamples for immutable list substitution within one admitted module.

use std::collections::BTreeSet;
use std::num::NonZeroU32;

use super::{ListPosition, ListView};
use crate::authorization::{Clearance, Computation, Flow};
use crate::shapes::Schema;
use crate::{
    Classification, Declaration, FlowContract, IfcLabel, Ontology,
    SecurityContract, TransferConstraint, TypeAlias, TypeRef, Version,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const TYPES: &str = r#"
    module sensors version "1.0.0";
    refine Percent = i64[0..100] @requires(sensor.read);
    refine High = Percent[80..100] @requires(high.read);
    refine Other = i64[0..100];
"#;

fn list(
    schema: &Schema,
    name: &str,
    max: u32,
) -> Result<TypeRef, Box<dyn std::error::Error>> {
    Ok(TypeRef::List {
        element: Box::new(TypeRef::Named(
            schema.module().reference(name.parse()?),
        )),
        max_length: NonZeroU32::new(max).ok_or("zero bound")?,
    })
}

#[test]
fn rejects_missing_alias_and_unrelated_ancestry() -> TestResult {
    let schema = Schema::compile(TYPES)?;
    let mut module = Ontology::new(schema.module().clone());
    let alias = schema.module().reference("Limited".parse()?);
    module.declare(
        "Limited".parse()?,
        Declaration::TypeAlias(TypeAlias::new(list(&schema, "High", 2)?)),
    )?;
    let source = TypeRef::Named(alias.clone());
    let target = list(&schema, "Percent", 4)?;
    let view = ListView::check(
        &schema,
        &module,
        &source,
        &target,
        ListPosition::Read,
    )?;
    assert!(!view.retains(&BTreeSet::new(), view.requirements()));
    assert!(view.retains(&[alias].into(), view.requirements()));
    assert_eq!(view.producer(), &source);
    assert_eq!(view.element().key().name().as_str(), "High");
    assert_eq!(
        view.requirements().obligations,
        ["sensor.read".parse()?, "high.read".parse()?].into()
    );
    assert!(
        ListView::check(
            &schema,
            &module,
            &source,
            &target,
            ListPosition::Write
        )
        .is_err()
    );
    assert!(
        ListView::check(
            &schema,
            &module,
            &source,
            &list(&schema, "Other", 4)?,
            ListPosition::Read
        )
        .is_err()
    );
    Ok(())
}

fn context() -> Result<Computation, Box<dyn std::error::Error>> {
    Ok(Computation::from_inputs(
        Clearance::new(Classification::Restricted),
        Flow::new(Classification::Public),
    )?)
}

#[test]
fn guarded_chain_requires_both_aliases_before_even_an_empty_list() -> TestResult
{
    let schema = Schema::compile(TYPES)?;
    let mut module = Ontology::new(schema.module().clone());
    let guard = schema.module().reference("Guarded".parse()?);
    let outer = schema.module().reference("Samples".parse()?);
    let mut security = SecurityContract::new(Version::new(1, 0, 0));
    module.declare(
        "Secret".parse()?,
        Declaration::IfcLabel(IfcLabel::new(Classification::Restricted)),
    )?;
    security.flow = Some(FlowContract::new(
        schema.module().reference("Secret".parse()?),
        TransferConstraint::Denied,
    ));
    let mut inner = TypeAlias::new(TypeRef::Named(
        schema.module().reference("High".parse()?),
    ));
    inner.security = Some(Box::new(security));
    module.declare("Guarded".parse()?, Declaration::TypeAlias(inner))?;
    module.declare(
        "Samples".parse()?,
        Declaration::TypeAlias(TypeAlias::new(list(&schema, "Guarded", 2)?)),
    )?;
    let source = TypeRef::Named(outer.clone());
    let target = list(&schema, "Percent", 4)?;
    let view = ListView::check(
        &schema,
        &module,
        &source,
        &target,
        ListPosition::Read,
    )?;
    let floor = view.requirements();
    assert_eq!(floor.flow.classification, Classification::Restricted);
    assert_eq!(floor.flow.destinations, Some(BTreeSet::new()));
    assert_eq!(floor.flow.purposes, Some(BTreeSet::new()));
    let mut aliases = BTreeSet::from([outer]);
    let mut failed = context()?;
    assert!(view.observe(&mut failed, &aliases, floor, &[]).is_err());
    assert!(failed.current_label().is_err());
    aliases.insert(guard);
    let mut lost = floor.clone();
    lost.obligations.clear();
    assert!(!view.retains(&aliases, &lost));
    lost = floor.clone();
    lost.flow.destinations = None;
    assert!(!view.retains(&aliases, &lost));
    let observed =
        view.observe(&mut context()?, &aliases, floor, &[b"80", b"100"])?;
    assert_eq!(observed.requirements(), floor);
    assert_eq!(observed.view().element(), view.element());
    assert_eq!(observed.aliases(), &aliases);
    for values in [&[b"79".as_slice()][..], &[b"80", b"80", b"80"], &[b"80 "]]
    {
        let mut failed = context()?;
        assert!(view.observe(&mut failed, &aliases, floor, values).is_err());
        assert!(failed.current_label().is_err());
    }
    Ok(())
}

#[test]
fn bounded_substitution_matches_length_and_interval_oracle() -> TestResult {
    let schema = Schema::compile(TYPES)?;
    let module = Ontology::new(schema.module().clone());
    for a in 1..=4 {
        for b in 1..=4 {
            for (p, c, compatible) in [
                ("High", "Percent", true),
                ("Percent", "High", false),
                ("High", "High", true),
                ("Percent", "Other", false),
            ] {
                let source = list(&schema, p, a)?;
                let target = list(&schema, c, b)?;
                let check = |position| {
                    ListView::check(
                        &schema, &module, &source, &target, position,
                    )
                };
                assert_eq!(
                    check(ListPosition::Write).is_ok(),
                    a == b && p == c
                );
                let read = check(ListPosition::Read);
                assert_eq!(read.is_ok(), a <= b && compatible);
                if let Ok(view) = read {
                    for n in 79..=101 {
                        let bytes = n.to_string();
                        let result = view
                            .observe(
                                &mut context()?,
                                &BTreeSet::new(),
                                view.requirements(),
                                &[bytes.as_bytes()],
                            )
                            .is_ok();
                        assert_eq!(result, (80..=100).contains(&n));
                        if result {
                            schema.validate(c, bytes.as_bytes())?;
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
fn concrete_dispatch_keeps_hidden_siblings_and_prior_controls() -> TestResult {
    let schema = Schema::compile(
        r#"
        module sensors version "1.0.0";
        interface Reading { value: i64; }
        record Shown implements Reading { value: i64; }
        record Hidden implements Reading @requires(privileged.read) @label(Confidential) { value: i64; }
        record Box<T: Reading> { sample: T; }
        instantiate Specific = Box<Shown>;
        instantiate General = Box<Reading>;
    "#,
    )?;
    let module = Ontology::new(schema.module().clone());
    let source = list(&schema, "Specific", 1)?;
    let target = list(&schema, "General", 2)?;
    let view = ListView::check(
        &schema,
        &module,
        &source,
        &target,
        ListPosition::Read,
    )?;
    let mut history = view.requirements().clone();
    assert_eq!(history.obligations, ["privileged.read".parse()?].into());
    assert_eq!(history.flow.classification, Classification::Confidential);
    history.obligations.insert("prior.read".parse()?);
    let mut denied = Computation::from_inputs(
        Clearance::new(Classification::Internal),
        Flow::new(Classification::Public),
    )?;
    let aliases = BTreeSet::new();
    assert!(view.observe(&mut denied, &aliases, &history, &[]).is_err());
    assert!(denied.current_label().is_err());
    let mut allowed = Computation::from_inputs(
        Clearance::new(Classification::Restricted),
        Flow::new(Classification::Restricted),
    )?;
    let bytes = [br#"{"fields":{"sample":{"fields":{"value":7},"type":"Shown"}},"type":"Specific"}"#.as_slice()];
    let result = view.observe(&mut allowed, &aliases, &history, &bytes)?;
    assert_eq!(result.values(), bytes);
    assert_eq!(result.requirements().obligations, history.obligations);
    assert_eq!(
        result.requirements().flow.classification,
        Classification::Restricted
    );
    Ok(())
}

#[test]
fn rejects_stale_pins_cycles_shadowing_and_excessive_aliases() -> TestResult {
    let schema = Schema::compile(TYPES)?;
    let old = Schema::compile(&TYPES.replace("1.0.0", "0.9.0"))?;
    let target = list(&schema, "Percent", 4)?;
    let mut module = Ontology::new(schema.module().clone());
    let read = |scope: &Ontology, source: &TypeRef| {
        ListView::check(&schema, scope, source, &target, ListPosition::Read)
            .is_ok()
    };
    assert!(!read(&Ontology::new(old.module().clone()), &target));
    assert!(!read(&module, &list(&old, "High", 2)?));
    assert!(!read(&module, &list(&schema, "Unknown", 1)?));
    let mut next = target.clone();
    for index in 0..129 {
        let name: crate::Name = format!("Step{index}").parse()?;
        module.declare(
            name.clone(),
            Declaration::TypeAlias(TypeAlias::new(next)),
        )?;
        next = TypeRef::Named(schema.module().reference(name));
        assert_eq!(read(&module, &next), index < 128);
    }
    let cycle = TypeRef::Named(schema.module().reference("Cycle".parse()?));
    module.declare(
        "Cycle".parse()?,
        Declaration::TypeAlias(TypeAlias::new(cycle.clone())),
    )?;
    assert!(!read(&module, &cycle));
    module.declare(
        "High".parse()?,
        Declaration::TypeAlias(TypeAlias::new(target.clone())),
    )?;
    assert!(!read(&module, &list(&schema, "High", 2)?));
    Ok(())
}

#[test]
fn rejects_aliases_shadowing_open_templates_and_primitives() -> TestResult {
    let schema = Schema::compile(&format!(
        "{TYPES} record Unused<T: i64> @requires(unused.read) {{ value: T; }}"
    ))?;
    let target = list(&schema, "Percent", 4)?;
    for name in ["Unused", "String"] {
        let mut module = Ontology::new(schema.module().clone());
        module.declare(
            name.parse()?,
            Declaration::TypeAlias(TypeAlias::new(list(&schema, "High", 2)?)),
        )?;
        let source = TypeRef::Named(schema.module().reference(name.parse()?));
        assert!(
            matches!(
                ListView::check(
                    &schema,
                    &module,
                    &source,
                    &target,
                    ListPosition::Read
                ),
                Err(crate::shapes::Error::Reference)
            ),
            "accepted alias shadowing {name}"
        );
    }
    Ok(())
}

#[test]
fn observation_budgets_are_independent_of_declared_maximum() -> TestResult {
    let schema = Schema::compile(TYPES)?;
    let module = Ontology::new(schema.module().clone());
    let ty = list(&schema, "String", u32::MAX)?;
    let view =
        ListView::check(&schema, &module, &ty, &ty, ListPosition::Read)?;
    let observe =
        |values: &[&[u8]]| -> Result<bool, Box<dyn std::error::Error>> {
            Ok(view
                .observe(
                    &mut context()?,
                    &BTreeSet::new(),
                    view.requirements(),
                    values,
                )
                .is_ok())
        };
    let mut items = vec![br#""""#.as_slice(); 4096];
    assert!(observe(&items)?);
    items.push(br#""""#);
    assert!(!observe(&items)?);
    let element = format!("\"{}\"", "a".repeat(32_766));
    assert!(observe(&[element.as_bytes(), element.as_bytes()])?);
    assert!(!observe(&[
        element.as_bytes(),
        element.as_bytes(),
        br#""""#
    ])?);
    Ok(())
}

#[test]
fn destination_alias_restricts_release_and_cannot_replace_the_write_type()
-> TestResult {
    let schema = Schema::compile(TYPES)?;
    let mut module = Ontology::new(schema.module().clone());
    let source = list(&schema, "High", 2)?;
    let target = TypeRef::Named(schema.module().reference("Limited".parse()?));
    let mut alias = TypeAlias::new(source.clone());
    let mut security = SecurityContract::new(Version::new(1, 0, 0));
    security.flow = Some(FlowContract::new(
        schema.module().reference("Lab".parse()?),
        TransferConstraint::Restricted {
            destinations: ["archive".parse()?].into(),
            purposes: ["review".parse()?].into(),
        },
    ));
    alias.security = Some(Box::new(security));
    module.declare("Limited".parse()?, Declaration::TypeAlias(alias))?;
    let check = |scope: &Ontology, position| {
        ListView::check(&schema, scope, &source, &target, position).is_ok()
    };
    assert!(!check(&module, ListPosition::Read));
    let mut label = IfcLabel::new(Classification::Internal);
    label.compartments.insert("lab".parse()?);
    module.declare("Lab".parse()?, Declaration::IfcLabel(label))?;
    assert!(!check(&module, ListPosition::Write));
    let view = ListView::check(
        &schema,
        &module,
        &source,
        &target,
        ListPosition::Read,
    )?;
    assert_eq!(view.position(), ListPosition::Read);
    assert_eq!(view.consumer(), &target);
    assert_eq!(view.module(), &module);
    assert!(!view.retains(&BTreeSet::new(), view.requirements()));
    let flow = &view.requirements().flow;
    assert_eq!(flow.classification, Classification::Internal);
    assert_eq!(flow.destinations, Some(["archive".parse()?].into()));
    assert_eq!(flow.purposes, Some(["review".parse()?].into()));
    assert_eq!(flow.compartments, ["lab".parse()?].into());
    Ok(())
}

fn policy_names(
    count: usize,
) -> Result<BTreeSet<crate::QualifiedName>, crate::ModelError> {
    (0..count).map(|i| format!("lab{i}").parse()).collect()
}

#[test]
fn metadata_budget_bounds_empty_list_history_and_context() -> TestResult {
    let schema = Schema::compile(TYPES)?;
    let module = Ontology::new(schema.module().clone());
    let ty = list(&schema, "String", 1)?;
    let view =
        ListView::check(&schema, &module, &ty, &ty, ListPosition::Read)?;
    let mut history = view.requirements().clone();
    history.obligations = policy_names(512)?;
    let aliases = BTreeSet::new();
    view.observe(&mut context()?, &aliases, &history, &[])?;
    let mut previous = Flow::new(Classification::Public);
    previous.purposes = Some(["prior".parse()?].into());
    let mut joined = Computation::from_inputs(
        Clearance::new(Classification::Restricted),
        previous,
    )?;
    assert!(view.observe(&mut joined, &aliases, &history, &[]).is_err());
    assert!(joined.current_label().is_err());
    history.flow.purposes = Some(["review".parse()?].into());
    let mut failed = context()?;
    assert!(view.observe(&mut failed, &aliases, &history, &[]).is_err());
    assert!(failed.current_label().is_err());
    history.obligations = ["x".repeat(129).parse()?].into();
    assert!(!view.retains(&aliases, &history));
    let mut control = Flow::new(Classification::Public);
    control.destinations = Some(policy_names(513)?);
    let mut failed = Computation::from_inputs(
        Clearance::new(Classification::Restricted),
        control,
    )?;
    assert!(
        view.observe(&mut failed, &aliases, view.requirements(), &[])
            .is_err()
    );
    assert!(failed.current_label().is_err());
    Ok(())
}

#[test]
fn metadata_budget_precedes_alias_policy_cloning() -> TestResult {
    let schema = Schema::compile(TYPES)?;
    let source = TypeRef::Named(schema.module().reference("Limited".parse()?));
    let target = list(&schema, "String", 2)?;
    for size in [511, 512] {
        let mut module = Ontology::new(schema.module().clone());
        let mut label = IfcLabel::new(Classification::Internal);
        label.compartments = policy_names(size)?;
        module.declare("Lab".parse()?, Declaration::IfcLabel(label))?;
        let mut security = SecurityContract::new(Version::new(1, 0, 0));
        security.flow = Some(FlowContract::new(
            schema.module().reference("Lab".parse()?),
            TransferConstraint::Restricted {
                destinations: ["archive".parse()?].into(),
                purposes: BTreeSet::new(),
            },
        ));
        let mut alias = TypeAlias::new(target.clone());
        alias.security = Some(Box::new(security));
        module.declare("Limited".parse()?, Declaration::TypeAlias(alias))?;
        let checked = ListView::check(
            &schema,
            &module,
            &source,
            &target,
            ListPosition::Read,
        );
        assert_eq!(checked.is_ok(), size == 511);
    }
    Ok(())
}
