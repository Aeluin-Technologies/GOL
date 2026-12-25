//! Contracts for the standard vocabulary and its bounded operations.

use std::error::Error;
use std::num::{NonZeroU32, NonZeroU64};

use galadril_ontology::knowledge::{
    Assertion, Attitude, Dimension, History, Interval, Magnitude, ProducedAt,
    Quantity, Rational, RecordedAt, Statement, Status, Unavailable, Unit,
    ValidAt,
};
use galadril_ontology::{ModuleVersion, SymbolRef, Version};

type TestResult = Result<(), Box<dyn Error>>;

fn symbol(name: &str, major: u64) -> Result<SymbolRef, Box<dyn Error>> {
    Ok(
        ModuleVersion::new("test.catalog".parse()?, Version::new(major, 0, 0))
            .reference(name.parse()?),
    )
}

#[cfg(feature = "parser")]
#[test]
fn standard_modules_resolve_as_one_exact_project() -> TestResult {
    use galadril_ontology::semantic::{Environment, analyze_project};
    use galadril_ontology::syntax::parse_source;
    use galadril_ontology::{ExternalTypeRegistry, OntologyId};

    let foundation = parse_source(
        "foundation.gol",
        include_str!("../../std/foundation.gol"),
    )?;
    let measurement = parse_source(
        "measurement.gol",
        include_str!("../../std/measurement.gol"),
    )?;
    let evidence =
        parse_source("evidence.gol", include_str!("../../std/evidence.gol"))?;
    let registry = ExternalTypeRegistry::default();
    let env = Environment::new(&registry);
    let project = analyze_project(&[foundation, measurement, evidence], &env)?;
    assert_eq!(project.modules().len(), 3);
    let contracts: [(&str, &[&str]); 3] = [
        (
            "gol.foundation",
            &[
                "Identity",
                "Individual",
                "Quality",
                "Event",
                "Situation",
                "Participation",
                "Association",
            ],
        ),
        (
            "gol.measurement",
            &[
                "Observation",
                "Dimension",
                "QuantityKind",
                "MeasurementUnit",
                "Measurement",
                "Procedure",
            ],
        ),
        (
            "gol.evidence",
            &[
                "Assertion",
                "Hypothesis",
                "Proof",
                "Refutation",
                "Prediction",
                "Intervention",
                "Statement",
                "Snapshot",
                "Model",
            ],
        ),
    ];
    for (name, declarations) in contracts {
        let module = project
            .modules()
            .get(&name.parse::<OntologyId>()?)
            .ok_or("missing standard module")?;
        assert_eq!(module.module().version(), &Version::new(1, 0, 0));
        for declaration in declarations {
            assert!(
                module.declarations().get(declaration).is_some(),
                "{name}.{declaration}"
            );
        }
        for import in module.imports().values() {
            assert_eq!(import.version, Version::new(1, 0, 0));
        }
    }
    Ok(())
}

#[test]
fn points_include_offsets_but_differences_do_not() -> TestResult {
    let thermal = Dimension::new([0, 0, 0, 0, 1, 0, 0]);
    let celsius = Unit::new(
        symbol("Temperature", 1)?,
        thermal,
        Rational::from(1),
        Rational::new(27_315, 100)?,
    )?;
    let fahrenheit = Unit::new(
        symbol("Temperature", 1)?,
        thermal,
        Rational::new(5, 9)?,
        Rational::new(45_967, 180)?,
    )?;
    let kelvin = Unit::new(
        symbol("Temperature", 1)?,
        thermal,
        Rational::from(1),
        Rational::from(0),
    )?;
    let freezing =
        Quantity::new(&fahrenheit, Rational::from(32), Magnitude::Point);
    assert_eq!(freezing.convert(&celsius)?.value(), Rational::from(0));
    assert_eq!(freezing.convert(&kelvin)?.value(), Rational::new(5463, 20)?);
    assert_eq!(freezing.unit().kind(), &symbol("Temperature", 1)?);
    assert_eq!(
        freezing.unit().dimension().exponents(),
        [0, 0, 0, 0, 1, 0, 0]
    );
    assert_eq!(freezing.convert(&kelvin)?.value().parts(), (5463, 20));
    assert_eq!(freezing.magnitude(), Magnitude::Point);
    let difference =
        Quantity::new(&fahrenheit, Rational::from(18), Magnitude::Difference);
    assert_eq!(difference.convert(&celsius)?.value(), Rational::from(10));
    for n in -256..=256 {
        for tag in [Magnitude::Point, Magnitude::Difference] {
            let input = Quantity::new(&celsius, Rational::new(n, 7)?, tag);
            let result = input
                .convert(&fahrenheit)?
                .convert(&kelvin)?
                .convert(&celsius)?;
            assert_eq!(result, input);
        }
    }
    Ok(())
}

#[test]
fn reject_incompatible_units_and_unrepresentable_arithmetic() -> TestResult {
    let length = Dimension::new([1, 0, 0, 0, 0, 0, 0]);
    let time = Dimension::new([0, 0, 1, 0, 0, 0, 0]);
    let velocity = length.quotient(time)?;
    assert_eq!(velocity, Dimension::new([1, 0, -1, 0, 0, 0, 0]));
    assert_eq!(velocity.product(time)?, length);
    assert!(Dimension::new([i8::MAX; 7]).product(time).is_err());
    assert!(Dimension::new([i8::MIN; 7]).quotient(time).is_err());
    let zero = Rational::from(0);
    let one = Rational::from(1);
    assert_eq!(Rational::new(i64::MIN, 2)?, Rational::from(i64::MIN / 2));
    assert_eq!(Rational::new(0, u32::MAX)?, zero);
    assert!(Rational::new(1, 0).is_err());
    assert!(Unit::new(symbol("Speed", 1)?, velocity, zero, zero).is_err());
    assert!(
        Unit::new(symbol("Speed", 1)?, velocity, Rational::from(-1), zero)
            .is_err()
    );
    let speed = Unit::new(symbol("Speed", 1)?, velocity, one, zero)?;
    let value = Quantity::new(&speed, one, Magnitude::Point);
    for target in [
        Unit::new(symbol("Speed", 2)?, velocity, one, zero)?,
        Unit::new(symbol("Speed", 1)?, time, one, zero)?,
        Unit::new(symbol("WindSpeed", 1)?, velocity, one, zero)?,
    ] {
        assert!(value.convert(&target).is_err());
    }
    let doubled =
        Unit::new(symbol("Speed", 1)?, velocity, Rational::from(2), zero)?;
    let huge = Quantity::new(
        &doubled,
        Rational::from(i64::MAX),
        Magnitude::Difference,
    );
    assert!(huge.convert(&speed).is_err());
    let tiny = Quantity::new(
        &speed,
        Rational::new(1, u32::MAX)?,
        Magnitude::Difference,
    );
    assert!(tiny.convert(&doubled).is_err());
    Ok(())
}

fn history() -> Result<History, Box<dyn Error>> {
    Ok(History::new(Statement::new(
        symbol("Climate", 1)?,
        NonZeroU64::MIN,
    )))
}

fn allow(_: &Statement, _: RecordedAt) -> Result<(), Unavailable> {
    Ok(())
}

fn row(
    kind: Attitude,
    recorded: i64,
    replaces: Option<NonZeroU32>,
) -> Result<Assertion, Box<dyn Error>> {
    Ok(Assertion::new(
        Interval::new(ValidAt(5), ValidAt(9))?,
        ProducedAt(0),
        RecordedAt(recorded),
        kind,
        replaces,
    )?)
}

#[test]
fn recording_cuts_keep_corrections_without_resurrecting_old_support()
-> TestResult {
    let mut log = history()?;
    log.append(row(Attitude::Hypothesis, 0, None)?)?;
    let supported = log.append(row(Attitude::Support, 2, None)?)?;
    let refuted = log.append(row(Attitude::Refute, 3, None)?)?;
    let correction = log.append(Assertion::new(
        Interval::new(ValidAt(10), ValidAt(12))?,
        ProducedAt(8),
        RecordedAt(11),
        Attitude::Support,
        Some(supported),
    )?)?;
    log.append(row(Attitude::Withdraw, 12, Some(correction))?)?;
    log.append(row(Attitude::Withdraw, 12, Some(refuted))?)?;
    for (cut, expected) in [
        (-1, Status::Unknown),
        (0, Status::Unknown),
        (2, Status::Supported),
        (3, Status::Conflicting),
        (11, Status::Refuted),
        (12, Status::Unknown),
    ] {
        assert_eq!(
            log.snapshot(RecordedAt(cut), allow)?.status(ValidAt(5)),
            expected
        );
    }
    let early = log.snapshot(RecordedAt(2), allow)?;
    assert_eq!(early.records().len(), 2);
    let observed = early.records().last().ok_or("missing observation")?;
    assert_eq!(observed.produced(), ProducedAt(0));
    assert_eq!(observed.recorded(), RecordedAt(2));
    assert_eq!(observed.validity().bounds(), (ValidAt(5), ValidAt(9)));
    assert_eq!(observed.attitude(), Attitude::Support);
    assert_eq!(observed.replaces(), None);
    assert_eq!(early.status(ValidAt(9)), Status::Unknown);
    assert_eq!(early.status(ValidAt(4)), Status::Unknown);
    let later = log.snapshot(RecordedAt(11), allow)?;
    assert_eq!(later.status(ValidAt(11)), Status::Supported);
    assert_eq!(
        log.snapshot(RecordedAt(12), allow)?.status(ValidAt(11)),
        Status::Unknown
    );
    Ok(())
}

#[test]
fn denial_is_never_an_empty_answer_even_for_an_empty_prefix() -> TestResult {
    let mut log = history()?;
    log.append(row(Attitude::Support, 2, None)?)?;
    let expected = symbol("Climate", 1)?;
    for tick in [0, 2] {
        let result = log.snapshot(RecordedAt(tick), |statement, cut| {
            assert_eq!(cut, RecordedAt(tick));
            assert_eq!(statement.model(), &expected);
            assert_eq!(statement.id(), NonZeroU64::MIN);
            Err(Unavailable)
        });
        assert!(matches!(result, Err(Unavailable)));
    }
    Ok(())
}

#[test]
fn invalid_histories_fail_atomically() -> TestResult {
    assert!(Interval::new(ValidAt(5), ValidAt(5)).is_err());
    assert!(Interval::new(ValidAt(6), ValidAt(5)).is_err());
    assert!(row(Attitude::Support, -1, None).is_err());
    assert!(row(Attitude::Withdraw, 0, None).is_err());
    let mut log = history()?;
    assert!(
        log.append(row(Attitude::Support, 0, Some(NonZeroU32::MIN))?)
            .is_err()
    );
    let first = log.append(row(Attitude::Support, 2, None)?)?;
    assert_eq!(first, NonZeroU32::MIN);
    assert!(log.append(row(Attitude::Support, 1, None)?).is_err());
    log.append(row(Attitude::Refute, 3, Some(first))?)?;
    assert!(
        log.append(row(Attitude::Withdraw, 4, Some(first))?)
            .is_err()
    );
    for _ in 2..4096 {
        log.append(row(Attitude::Hypothesis, 4, None)?)?;
    }
    assert!(log.append(row(Attitude::Support, 5, None)?).is_err());
    let complete = log.snapshot(RecordedAt(5), allow)?;
    assert_eq!(complete.records().len(), 4096);
    assert_eq!(complete.status(ValidAt(7)), Status::Refuted);
    Ok(())
}

#[test]
fn conflicting_chains_match_an_independent_last_value_oracle() -> TestResult {
    let choices = [
        Attitude::Hypothesis,
        Attitude::Support,
        Attitude::Refute,
        Attitude::Withdraw,
    ];
    for first in choices {
        for second in choices {
            for third in choices {
                let mut log = history()?;
                let a = log.append(row(Attitude::Support, 0, None)?)?;
                let b = log.append(row(Attitude::Refute, 1, None)?)?;
                let next_a = log.append(row(first, 2, Some(a))?)?;
                log.append(row(second, 3, Some(b))?)?;
                log.append(row(third, 4, Some(next_a))?)?;
                for (cut, left, right) in [
                    (1, Attitude::Support, Attitude::Refute),
                    (2, first, Attitude::Refute),
                    (3, first, second),
                    (4, third, second),
                ] {
                    let expected = match (left, right) {
                        (Attitude::Support, Attitude::Refute) |
                        (Attitude::Refute, Attitude::Support) => {
                            Status::Conflicting
                        },
                        (Attitude::Support, _) | (_, Attitude::Support) => {
                            Status::Supported
                        },
                        (Attitude::Refute, _) | (_, Attitude::Refute) => {
                            Status::Refuted
                        },
                        _ => Status::Unknown,
                    };
                    let snapshot = log.snapshot(RecordedAt(cut), allow)?;
                    assert_eq!(snapshot.status(ValidAt(6)), expected);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn diagnostics_have_bounded_distinct_categories() {
    use galadril_ontology::deduction::Error as D;
    use galadril_ontology::knowledge::{
        HistoryError as H, MeasurementError as M,
    };
    let errors: &[&dyn Error] = &[
        &H::EmptyInterval,
        &H::FutureProduction,
        &H::MissingPredecessor,
        &H::StalePredecessor,
        &H::OutOfOrder,
        &H::Capacity,
        &M::Exponent,
        &M::Denominator,
        &M::Precision,
        &M::Scale,
        &M::Incompatible,
        &D::Limit,
        &D::Duplicate,
        &D::Scope,
        &D::Proof,
        &Unavailable,
    ];
    let mut messages = std::collections::BTreeSet::new();
    for error in errors {
        let message = error.to_string();
        assert!((1..=64).contains(&message.len()));
        assert!(message.bytes().all(|c| c.is_ascii_lowercase() || c == b' '));
        assert!(messages.insert(message));
    }
}

#[test]
fn only_authorized_evidence_can_be_grounded() -> TestResult {
    use galadril_ontology::deduction::{Atom, Scope};
    use galadril_ontology::grounding::Dictionary;
    let a = Statement::new(symbol("Model", 1)?, NonZeroU64::MIN);
    let b = Statement::new(symbol("Model", 2)?, NonZeroU64::MIN);
    let scope = Scope::new([1; 32], [2; 32], 1)?;
    let entry = (a.clone(), Atom(0), Atom(1));
    for pair in [
        (a.clone(), Atom(2), Atom(3)),
        (b.clone(), Atom(1), Atom(3)),
        (b.clone(), Atom(2), Atom(2)),
    ] {
        assert!(Dictionary::new(scope, &[entry.clone(), pair]).is_err());
    }
    let dict = Dictionary::new(scope, &[entry])?;
    let mut history = History::new(a);
    let interval = Interval::new(ValidAt(1), ValidAt(4))?;
    for (n, attitude) in [
        (1, Attitude::Hypothesis),
        (2, Attitude::Support),
        (3, Attitude::Refute),
    ] {
        history.append(Assertion::new(
            interval,
            ProducedAt(0),
            RecordedAt(n),
            attitude,
            None,
        )?)?;
    }
    for (cut, expected) in
        [(1, vec![]), (2, vec![Atom(0)]), (3, vec![Atom(0), Atom(1)])]
    {
        let snapshot = history.snapshot(RecordedAt(cut), |_, _| Ok(()))?;
        assert_eq!(dict.facts(&snapshot, ValidAt(2))?, expected);
    }
    assert!(
        dict.facts(
            &History::new(b).snapshot(RecordedAt(1), |_, _| Ok(()))?,
            ValidAt(1)
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn dictionary_covers_every_premise_and_head_at_the_pinned_program()
-> TestResult {
    use galadril_ontology::deduction::{Atom, Rule, RuleId, Scope, Snapshot};
    use galadril_ontology::grounding::Dictionary;
    let scope = Scope::new([1; 32], [2; 32], 1)?;
    let claim = Statement::new(symbol("Model", 1)?, NonZeroU64::MIN);
    let dict = Dictionary::new(scope, &[(claim, Atom(0), Atom(1))])?;
    for (body, head, expected) in [(0, 1, true), (2, 0, false), (0, 2, false)]
    {
        let rule = Rule::new(RuleId(7), &[Atom(body)], Atom(head))?;
        let db = Snapshot::new(scope, &[Atom(0)], &[rule])?;
        assert_eq!(dict.covers(&db, Atom(1)), expected);
    }
    for (tenant, program, expected) in
        [(1, 2, true), (3, 2, false), (1, 3, false)]
    {
        let next = Scope::new([tenant; 32], [program; 32], 2)?;
        assert_eq!(
            dict.covers(&Snapshot::new(next, &[], &[])?, Atom(1)),
            expected
        );
    }
    Ok(())
}
