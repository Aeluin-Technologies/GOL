//! Exercise direct port substitution and the guarded deduction boundary.
#![cfg(feature = "authorization")]

use std::cell::Cell;
use std::num::NonZeroU64;

use galadril_ontology::authorization::{Clearance, Computation, Flow};
use galadril_ontology::connection::{
    Answer, Bounds, Connection, Port, Query, Stage,
};
use galadril_ontology::deduction::{Atom, Reference, Scope, Snapshot};
use galadril_ontology::grounding::Dictionary;
use galadril_ontology::knowledge::Statement;
use galadril_ontology::{Classification, ModuleVersion, SymbolRef, Version};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn symbol(
    name: &str,
    major: u64,
) -> Result<SymbolRef, Box<dyn std::error::Error>> {
    Ok(
        ModuleVersion::new(
            "test.contract".parse()?,
            Version::new(major, 0, 0),
        )
        .reference(name.parse()?),
    )
}

fn port() -> Result<Port, Box<dyn std::error::Error>> {
    Ok(Port {
        meaning: symbol("Temperature", 1)?,
        unit: symbol("Kelvin", 1)?,
        time: symbol("PhenomenonTime", 1)?,
        representation: symbol("SignedBigEndian64", 1)?,
        bounds: Bounds::new(0, 100).ok_or("invalid limits")?,
        flow: Flow::new(Classification::Public),
    })
}

#[test]
fn interval_substitution_agrees_with_membership() -> TestResult {
    assert!(Bounds::new(1, -1).is_none());
    let full = Bounds::new(i64::MIN, i64::MAX).ok_or("empty")?;
    for a in -3..=3 {
        for b in a..=3 {
            let outer = Bounds::new(a, b).ok_or("empty")?;
            assert!(full.covers(outer));
            for c in -3..=3 {
                for d in c..=3 {
                    let inner = Bounds::new(c, d).ok_or("empty")?;
                    assert_eq!(
                        outer.covers(inner),
                        (c..=d).all(|n| outer.contains(n))
                    );
                }
            }
        }
    }
    Ok(())
}

#[test]
fn direct_links_preserve_meaning_and_ambient_restrictions() -> TestResult {
    let contract = Connection {
        purpose: "Review".parse()?,
        destination: "Internal".parse()?,
    };
    let source = port()?;
    let mut sink = port()?;
    let public = &source.flow;
    let secret = Flow::new(Classification::Restricted);
    assert!(contract.accepts(&source, &sink, public));
    assert!(!contract.accepts(&source, &sink, &secret));
    sink.flow = secret;
    sink.bounds = Bounds::new(0, 99).ok_or("invalid")?;
    assert!(!contract.accepts(&source, &sink, public));
    sink.bounds = source.bounds;
    for field in ["meaning", "unit", "time", "encoding"] {
        let mut wrong = port()?;
        match field {
            "meaning" => wrong.meaning = symbol("Temperature", 2)?,
            "unit" => wrong.unit = symbol("Celsius", 1)?,
            "time" => wrong.time = symbol("RecordedAt", 1)?,
            _ => wrong.representation = symbol("Unsigned", 1)?,
        }
        assert!(!contract.accepts(&wrong, &sink, public));
    }
    sink.flow.purposes = Some(Default::default());
    assert!(!contract.accepts(&source, &sink, public));
    Ok(())
}

#[test]
fn empty_answers_and_failed_rechecks_cannot_be_laundered() -> TestResult {
    let scope = Scope::new([1; 32], [2; 32], 1)?;
    let snapshot = Snapshot::new(scope, &[], &[])?;
    let public = Flow::new(Classification::Public);
    let secret = Flow::new(Classification::Restricted);
    let connection = Connection {
        purpose: "Review".parse()?,
        destination: "Internal".parse()?,
    };
    let dict = Dictionary::new(
        scope,
        &[(
            Statement::new(symbol("Model", 1)?, NonZeroU64::MIN),
            Atom(0),
            Atom(1),
        )],
    )?;
    let mut query = Query {
        dictionary: &dict,
        snapshot: &snapshot,
        partition: &public,
        program: &public,
        control: &secret,
        sink: &secret,
        connection: &connection,
    };
    let fresh = || {
        Computation::from_inputs(
            Clearance::new(Classification::Restricted),
            public.clone(),
        )
    };
    let mut ctx = fresh()?;
    #[cfg(panic = "unwind")]
    {
        let mut interrupted = fresh()?;
        let failed =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                query.answer(
                    &mut interrupted,
                    Atom(0),
                    &Reference,
                    |stage, _| {
                        if stage == Stage::Release {
                            std::panic::resume_unwind(Box::new("interrupted"));
                        }
                        Some(scope)
                    },
                )
            }));
        assert!(failed.is_err());
        assert!(interrupted.current_label().is_err());
    }
    let calls = Cell::new(0);
    let result = query.answer(&mut ctx, Atom(0), &Reference, |_, _| {
        calls.set(calls.get() + 1);
        Some(scope)
    });
    assert_eq!(result, Ok(Answer::Undetermined));
    assert_eq!(calls.get(), 2);
    assert_eq!(ctx.current_label()?, &secret);
    for changed in [
        None,
        Some(Scope::new([1; 32], [2; 32], 2)?),
        Some(Scope::new([3; 32], [2; 32], 1)?),
    ] {
        let mut ctx = fresh()?;
        assert!(
            query
                .answer(
                    &mut ctx,
                    Atom(0),
                    &Reference,
                    |stage, _| match stage {
                        Stage::Read => Some(scope),
                        Stage::Release => changed,
                    }
                )
                .is_err()
        );
        assert!(ctx.current_label().is_err());
    }
    query.sink = &public;
    assert!(
        query
            .answer(&mut fresh()?, Atom(0), &Reference, |_, _| Some(scope))
            .is_err()
    );
    Ok(())
}

#[test]
fn forbidden_use_never_invokes_an_engine() -> TestResult {
    use galadril_ontology::deduction::{Certificate, Engine, Error};
    struct Probe(Cell<usize>);
    impl Engine for Probe {
        fn derive(&self, snapshot: &Snapshot) -> Result<Certificate, Error> {
            self.0.set(self.0.get() + 1);
            Reference.derive(snapshot)
        }
    }
    let engine = Probe(Cell::new(0));
    let scope = Scope::new([1; 32], [2; 32], 1)?;
    let snapshot = Snapshot::new(scope, &[Atom(0)], &[])?;
    let mut restricted = Flow::new(Classification::Public);
    restricted.purposes = Some(["Review".parse()?].into());
    let channel = Connection {
        purpose: "Training".parse()?,
        destination: "Internal".parse()?,
    };
    let allowed = Connection {
        purpose: "Review".parse()?,
        destination: "Internal".parse()?,
    };
    let dict = Dictionary::new(
        scope,
        &[(
            Statement::new(symbol("Model", 1)?, NonZeroU64::MIN),
            Atom(0),
            Atom(1),
        )],
    )?;
    let mut query = Query {
        dictionary: &dict,
        snapshot: &snapshot,
        partition: &restricted,
        program: &restricted,
        control: &restricted,
        sink: &restricted,
        connection: &channel,
    };
    let fresh = || {
        Computation::from_inputs(
            Clearance::new(Classification::Restricted),
            Flow::new(Classification::Public),
        )
    };
    assert!(
        query
            .answer(&mut fresh()?, Atom(0), &engine, |_, _| Some(scope))
            .is_err()
    );
    assert_eq!(engine.0.get(), 0);
    query.connection = &allowed;
    assert_eq!(
        query.answer(&mut fresh()?, Atom(0), &engine, |_, _| Some(scope)),
        Ok(Answer::Derived)
    );
    assert!(
        query
            .answer(&mut fresh()?, Atom(2), &engine, |_, _| Some(scope))
            .is_err()
    );
    let unknown = Snapshot::new(scope, &[Atom(2)], &[])?;
    query.snapshot = &unknown;
    assert!(
        query
            .answer(&mut fresh()?, Atom(0), &engine, |_, _| Some(scope))
            .is_err()
    );
    assert_eq!(engine.0.get(), 1);
    Ok(())
}
