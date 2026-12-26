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
    use galadril_ontology::knowledge::standard_sources;
    use galadril_ontology::semantic::{Environment, analyze_project};
    use galadril_ontology::syntax::parse_sources;
    use galadril_ontology::{ExternalTypeRegistry, OntologyId};

    let sources = parse_sources(standard_sources().into_iter().take(3))
        .collect::<Result<Vec<_>, _>>()?;
    let registry = ExternalTypeRegistry::default();
    let env = Environment::new(&registry);
    let project = analyze_project(&sources, &env)?;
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

#[cfg(feature = "parser")]
#[test]
fn applications_import_the_packaged_operational_profile() -> TestResult {
    use galadril_ontology::knowledge::standard_sources;
    use galadril_ontology::semantic::{Environment, analyze_project};
    use galadril_ontology::syntax::{parse_source, parse_sources};
    use galadril_ontology::{ExternalTypeRegistry, OntologyId};
    let mut modules =
        parse_sources(standard_sources()).collect::<Result<Vec<_>, _>>()?;
    modules.push(parse_source(
        "weather.gol",
        r#"
        ontology example.weather version "1.0.0" {
            import gol.operations version "1.0.0" as ops;
            entity Bulletin {
                key number: u64;
                field basis: Ref<ops.ObservationRecord>;
                field assertion: Ref<ops.EvidenceRevision>;
            }
        }
    "#,
    )?);
    let registry = ExternalTypeRegistry::default();
    let project = analyze_project(&modules, &Environment::new(&registry))?;
    assert_eq!(project.modules().len(), 5);
    let operations = project
        .modules()
        .get(&"gol.operations".parse::<OntologyId>()?)
        .ok_or("missing operations")?;
    for name in [
        "UnitDefinition",
        "ObservationRecord",
        "EvidenceRevision",
        "Assess",
        "Convert",
    ] {
        assert!(operations.declarations().get(name).is_some());
    }
    Ok(())
}

#[test]
fn roles_are_scoped_by_situation_and_never_rename_their_bearer() -> TestResult
{
    use galadril_ontology::knowledge::{
        Event, Identity, Individual, Participation, Quality, Situation,
    };
    let id = |kind, local| -> Result<Identity, Box<dyn Error>> {
        Ok(Identity::new(
            "source.one".parse()?,
            symbol(kind, 1)?,
            local,
        )?)
    };
    assert!(id("Person", "").is_err());
    assert!(id("Person", " x").is_err());
    assert_ne!(id("Person", "x")?, id("Context", "x")?);
    let bearer = Individual::new(id("Person", "a")?);
    let whole = Interval::new(ValidAt(0), ValidAt(20))?;
    let situation = Situation::new(id("Context", "b")?, whole);
    let first = Interval::new(ValidAt(1), ValidAt(10))?;
    let next = Interval::new(ValidAt(10), ValidAt(20))?;
    let learner =
        Participation::new(&bearer, &situation, symbol("Student", 1)?, first)?;
    let mentor =
        Participation::new(&bearer, &situation, symbol("Teacher", 1)?, next)?;
    assert_eq!(learner.bearer(), mentor.bearer());
    assert!(!learner.active(ValidAt(10)));
    assert!(mentor.active(ValidAt(10)));
    assert_eq!(learner.setting().identity(), situation.identity());
    assert_ne!(learner.role(), mentor.role());
    let outside = Interval::new(ValidAt(-1), ValidAt(8))?;
    assert!(
        Participation::new(
            &bearer,
            &situation,
            symbol("Student", 1)?,
            outside
        )
        .is_err()
    );
    assert_eq!(whole.intersection(next), Some(next));
    assert_eq!(next.intersection(first), None);
    let event = Event::new(id("Occurrence", "c")?, outside);
    assert_eq!(
        event.occurrence().intersection(first),
        Some(Interval::new(ValidAt(1), ValidAt(8))?)
    );
    let quality =
        Quality::new(id("Property", "d")?, &bearer, symbol("Temperature", 1)?);
    assert_eq!(quality.bearer().identity(), bearer.identity());
    Ok(())
}

#[test]
fn exact_recording_cuts_disambiguate_tied_corrections() -> TestResult {
    use galadril_ontology::knowledge::Cut;
    let mut h = history()?;
    let initial = h.append(row(Attitude::Support, 2, None)?)?;
    let removed = h.append(row(Attitude::Withdraw, 2, Some(initial))?)?;
    h.append(row(Attitude::Hypothesis, 2, Some(removed))?)?;
    h.append(row(Attitude::Refute, 3, None)?)?;
    for (revision, status, hypotheses) in [
        (1, Status::Supported, 0),
        (2, Status::Unknown, 0),
        (3, Status::Unknown, 1),
    ] {
        let cut = Cut::through(
            RecordedAt(2),
            NonZeroU32::new(revision).ok_or("nonzero")?,
        );
        let snap = h.snapshot_at(cut, |_, expected| {
            assert_eq!(expected, cut);
            Ok(())
        })?;
        let assessment = snap.assessment(ValidAt(5));
        assert_eq!(assessment.status(), status);
        assert_eq!(assessment.hypotheses().len(), hypotheses);
        assert_eq!(snap.records().len(), usize::try_from(revision)?);
    }
    let invalid =
        Cut::through(RecordedAt(2), NonZeroU32::new(4).ok_or("nonzero")?);
    assert!(h.snapshot_at(invalid, |_, _| Ok(())).is_err());
    let shifted = Cut::through(RecordedAt(3), initial);
    assert!(h.snapshot_at(shifted, |_, _| Ok(())).is_err());
    assert!(
        h.snapshot_at(Cut::at(RecordedAt(1)), |_, _| Err(Unavailable))
            .is_err()
    );
    let current = h.snapshot(RecordedAt(3), allow)?.assessment(ValidAt(6));
    assert!(current.supports().is_empty());
    assert_eq!(current.refutations().len(), 1);
    assert_eq!(current.hypotheses().len(), 1);
    Ok(())
}

#[test]
fn every_half_open_intersection_matches_pointwise_membership() -> TestResult {
    for lo in -3..3 {
        for hi in lo + 1..=3 {
            let a = Interval::new(ValidAt(lo), ValidAt(hi))?;
            for start in -3..3 {
                for end in start + 1..=3 {
                    let b = Interval::new(ValidAt(start), ValidAt(end))?;
                    let overlap = a.intersection(b);
                    assert_eq!(overlap, b.intersection(a));
                    assert_eq!(a.encloses(b), overlap == Some(b));
                    for time in -4..=4 {
                        let t = ValidAt(time);
                        assert_eq!(
                            overlap.is_some_and(|v| v.contains(t)),
                            a.contains(t) && b.contains(t)
                        );
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
fn catalog_rejects_redefinitions_and_kind_dimension_drift() -> TestResult {
    use galadril_ontology::knowledge::Catalog;
    let m = symbol("Metre", 1)?;
    let cm = symbol("Centimetre", 1)?;
    let dim = Dimension::new([1, 0, 0, 0, 0, 0, 0]);
    let unit = Unit::new(symbol("Length", 1)?, dim, 1.into(), 0.into())?;
    let sub = Unit::new(
        symbol("Length", 1)?,
        dim,
        Rational::new(1, 100)?,
        0.into(),
    )?;
    let bad = Unit::new(
        symbol("Length", 1)?,
        Dimension::new([0; 7]),
        1.into(),
        0.into(),
    )?;
    assert!(
        Catalog::new([(m.clone(), unit.clone()), (m.clone(), unit.clone())])
            .is_err()
    );
    assert!(
        Catalog::new([(m.clone(), unit.clone()), (cm.clone(), bad)]).is_err()
    );
    let catalog = Catalog::new([(m.clone(), unit), (cm.clone(), sub)])?;
    assert!(catalog.resolve(&symbol("Metre", 2)?).is_err());
    let q =
        Quantity::new(catalog.resolve(&m)?, 1.into(), Magnitude::Difference);
    assert_eq!(q.convert(catalog.resolve(&cm)?)?.value(), 100.into());
    Ok(())
}

#[cfg(feature = "authorization")]
mod protected {
    use galadril_ontology::Classification;
    use galadril_ontology::authorization::{Clearance, Computation, Flow};
    use galadril_ontology::connection::{Connection, Stage};
    use galadril_ontology::knowledge::{
        Basis, Cut, Dependency, Gate, Partition, SecuredHistory,
    };

    use super::*;

    fn context() -> Result<Computation, Box<dyn Error>> {
        Ok(Computation::from_inputs(
            Clearance::new(Classification::Restricted),
            Flow::new(Classification::Public),
        )?)
    }

    #[test]
    fn retractions_never_drop_obligations_and_stale_grants_poison()
    -> TestResult {
        let partition = Partition::new([1; 32], [2; 32])?;
        let other = Partition::new([2; 32], [2; 32])?;
        let public = Flow::new(Classification::Public);
        let secret = Flow::new(Classification::Restricted);
        let source =
            |key| Dependency::new(partition, [key; 32], public.clone());
        let route = Connection {
            purpose: "Review".parse()?,
            destination: "Internal".parse()?,
        };
        let request = source(4)?;
        let gate = Gate {
            control: &request,
            sink: &secret,
            route: &route,
        };
        let mut history = SecuredHistory::new(
            Statement::new(symbol("Model", 1)?, NonZeroU64::MIN),
            source(1)?,
            2,
        )?;
        let statement = row(Attitude::Support, 1, None)?;
        assert!(
            history
                .append(statement, Basis::Prediction, source(2)?)
                .is_err()
        );
        assert!(
            history
                .append(
                    statement,
                    Basis::Assertion,
                    Dependency::new(other, [2; 32], public.clone())?
                )
                .is_err()
        );
        let first = history.append(
            statement,
            Basis::Assertion,
            Dependency::new(partition, [2; 32], secret.clone())?,
        )?;
        assert_eq!(first, NonZeroU32::MIN);
        let mut incomplete = context()?;
        assert!(
            history
                .assess(
                    &gate,
                    &mut incomplete,
                    Cut::at(RecordedAt(1)),
                    ValidAt(5),
                    |_, _| Some(partition)
                )
                .is_err()
        );
        assert!(incomplete.current_label().is_err());
        history.append(
            row(Attitude::Withdraw, 2, Some(first))?,
            Basis::Retraction,
            source(3)?,
        )?;
        assert!(
            history
                .append(
                    row(Attitude::Support, 3, None)?,
                    Basis::Assertion,
                    source(5)?
                )
                .is_err()
        );
        let cut = Cut::at(RecordedAt(2));
        let mut calls = Vec::new();
        let mut ctx = context()?;
        let result = history.assess(
            &gate,
            &mut ctx,
            cut,
            ValidAt(5),
            |stage, obligations| {
                assert_eq!(obligations.len(), 4);
                assert!(obligations.contains(&[2; 32]));
                calls.push(stage);
                Some(partition)
            },
        )?;
        assert_eq!(result.value().status(), Status::Unknown);
        assert_eq!(result.label(), &secret);
        assert_eq!(result.obligations().len(), 4);
        assert_eq!(ctx.current_label()?, &secret);
        assert_eq!(calls, [Stage::Read, Stage::Release]);
        for release in
            [None, Some(other), Some(Partition::new([1; 32], [3; 32])?)]
        {
            let mut denied = context()?;
            assert!(
                history
                    .assess(&gate, &mut denied, cut, ValidAt(5), |stage, _| {
                        match stage {
                            Stage::Read => Some(partition),
                            Stage::Release => release,
                        }
                    })
                    .is_err()
            );
            assert!(denied.current_label().is_err());
        }
        let lower = Gate {
            control: &request,
            sink: &public,
            route: &route,
        };
        let mut attempts = 0;
        assert!(
            history
                .assess(&lower, &mut context()?, cut, ValidAt(5), |_, _| {
                    attempts += 1;
                    Some(partition)
                })
                .is_err()
        );
        assert_eq!(attempts, 0);
        Ok(())
    }

    #[test]
    fn conversion_retains_both_catalog_entries_and_control() -> TestResult {
        let partition = Partition::new([1; 32], [2; 32])?;
        let public = Flow::new(Classification::Public);
        let secret = Flow::new(Classification::Restricted);
        let route = Connection {
            purpose: "Review".parse()?,
            destination: "Internal".parse()?,
        };
        let request = Dependency::new(partition, [1; 32], public.clone())?;
        let source = Dependency::new(partition, [2; 32], public.clone())?;
        let target = Dependency::new(partition, [3; 32], secret.clone())?;
        let value = Dependency::new(partition, [4; 32], public)?;
        let gate = Gate {
            control: &request,
            sink: &secret,
            route: &route,
        };
        let length = symbol("Length", 1)?;
        let dim = Dimension::new([1, 0, 0, 0, 0, 0, 0]);
        let m = Unit::new(length.clone(), dim, 1.into(), 0.into())?;
        let km = Unit::new(length, dim, 1000.into(), 0.into())?;
        let q = Quantity::new(&km, 2.into(), Magnitude::Difference);
        let result = gate.convert(
            &mut context()?,
            q,
            &m,
            [&value, &source, &target],
            |_, _| Some(partition),
        )?;
        assert_eq!(result.value().value(), 2000.into());
        assert_eq!(result.obligations().len(), 4);
        assert_eq!(result.label(), &secret);
        let mut denied = context()?;
        assert!(
            gate.convert(
                &mut denied,
                q,
                &m,
                [&value, &source, &target],
                |stage, _| (stage == Stage::Read).then_some(partition)
            )
            .is_err()
        );
        assert!(denied.current_label().is_err());
        Ok(())
    }
}

#[cfg(feature = "archive")]
#[test]
fn operational_rows_reject_surrogate_keys_and_ambiguous_values() -> TestResult
{
    use galadril_ontology::instance::InstanceBody;
    use galadril_ontology::knowledge::{
        Basis, ObservationRecord, Revision, UnitDefinition,
    };
    use serde_json::json;
    let mut revision = serde_json::from_value::<InstanceBody>(
        json!({"fields":{
            "modelModule":"test.catalog","modelVersion":"1.0.0","modelName":"Climate",
            "statementId":"2","revision":"1","startMicros":"5","endMicros":"10","producedMicros":"8",
            "recordedMicros":"9","basis":"Assertion","attitude":"Support"
        }}),
    )?;
    let parsed = Revision::decode(&revision)?;
    assert_eq!(parsed.statement().model(), &symbol("Climate", 1)?);
    assert_eq!(parsed.index(), NonZeroU32::MIN);
    assert_eq!(parsed.basis(), Basis::Assertion);
    assert_eq!(parsed.assertion().recorded(), RecordedAt(9));
    for (field, invalid) in [
        ("revision", json!("01")),
        ("revision", json!(1)),
        ("startMicros", json!("10")),
        ("basis", json!("Hypothesis")),
        ("modelName", json!("Invalid name")),
        ("replaces", json!("1")),
        ("extra", json!("x")),
    ] {
        let mut hostile = revision.clone();
        hostile.fields.insert(field.to_owned(), invalid);
        assert!(Revision::decode(&hostile).is_err(), "{field}");
    }
    revision
        .fields
        .insert("attitude".to_owned(), json!("Withdraw"));
    assert!(Revision::decode(&revision).is_err());
    let definition = serde_json::from_value::<InstanceBody>(
        json!({"fields":{
            "unitModule":"test.catalog","unitVersion":"1.0.0","unitName":"Kelvin",
            "kindModule":"test.catalog","kindVersion":"1.0.0","kindName":"Temperature",
            "length":"0","mass":"0","time":"0","current":"0","temperature":"1","amount":"0","luminousIntensity":"0",
            "scaleNumerator":"1","scaleDenominator":"1","offsetNumerator":"0","offsetDenominator":"1"
        }}),
    )?;
    let unit = UnitDefinition::decode(&definition)?;
    let mut observation = serde_json::from_value::<InstanceBody>(
        json!({"fields":{
            "issuer":"station.one","observationId":"reading_2","qualityId":"sensor_5","procedureId":"sensor_profile",
            "unitModule":"test.catalog","unitVersion":"1.0.0","unitName":"Kelvin",
            "numerator":"5463","denominator":"20","magnitude":"Point",
            "startMicros":"0","endMicros":"2","producedMicros":"2","recordedMicros":"3"
        }}),
    )?;
    let sample = ObservationRecord::decode(&observation)?;
    assert_eq!(sample.quantity(&unit)?.value(), Rational::new(5463, 20)?);
    observation
        .fields
        .insert("unitVersion".to_owned(), json!("2.0.0"));
    assert!(
        ObservationRecord::decode(&observation)?
            .quantity(&unit)
            .is_err()
    );
    observation
        .fields
        .insert("denominator".to_owned(), json!("0"));
    assert!(ObservationRecord::decode(&observation).is_err());
    Ok(())
}

#[cfg(feature = "archive")]
#[test]
fn pinned_history_cannot_skip_or_substitute_an_instance_revision() -> TestResult
{
    use galadril_ontology::Classification;
    use galadril_ontology::authorization::{Clearance, Computation, Flow};
    use galadril_ontology::connection::Connection;
    use galadril_ontology::instance::InstanceBody;
    use galadril_ontology::knowledge::{
        Cut, Dependency, Gate, Partition, Revision, SecuredHistory,
    };
    use serde_json::json;
    let partition = Partition::new([1; 32], [2; 32])?;
    let public = Flow::new(Classification::Public);
    let source = |key| Dependency::new(partition, [key; 32], public.clone());
    let mut snapshot = serde_json::from_value::<InstanceBody>(
        json!({"fields":{
            "modelModule":"test.catalog","modelVersion":"1.0.0","modelName":"Climate",
            "statementId":"2","revisionCount":"1","commitment":"03".repeat(32)
        }}),
    )?;
    assert!(SecuredHistory::from_manifest(&snapshot, source(1)?).is_err());
    snapshot
        .fields
        .insert("commitment".to_owned(), json!("02".repeat(32)));
    let mut history = SecuredHistory::from_manifest(&snapshot, source(1)?)?;
    let mut record = serde_json::from_value::<InstanceBody>(
        json!({"fields":{
            "modelModule":"test.catalog","modelVersion":"1.0.0","modelName":"Climate",
            "statementId":"2","revision":"1","startMicros":"5","endMicros":"10","producedMicros":"8",
            "recordedMicros":"9","basis":"Observation","attitude":"Support"
        }}),
    )?;
    let row = Revision::decode(&record)?;
    record.fields.insert("revision".to_owned(), json!("2"));
    assert!(
        history
            .append_revision(&Revision::decode(&record)?, source(2)?)
            .is_err()
    );
    record.fields.insert("revision".to_owned(), json!("1"));
    record
        .fields
        .insert("modelVersion".to_owned(), json!("2.0.0"));
    assert!(
        history
            .append_revision(&Revision::decode(&record)?, source(2)?)
            .is_err()
    );
    assert_eq!(history.append_revision(&row, source(2)?)?, NonZeroU32::MIN);
    assert!(history.append_revision(&row, source(2)?).is_err());
    let route = Connection {
        purpose: "Review".parse()?,
        destination: "Internal".parse()?,
    };
    let request = source(3)?;
    let gate = Gate {
        control: &request,
        sink: &public,
        route: &route,
    };
    let mut context = Computation::from_inputs(
        Clearance::new(Classification::Public),
        public.clone(),
    )?;
    let result = history.assess(
        &gate,
        &mut context,
        Cut::at(RecordedAt(9)),
        ValidAt(5),
        |_, _| Some(partition),
    )?;
    assert_eq!(result.value().supports(), &[1]);
    assert_eq!(result.partition().commitments(), ([1; 32], [2; 32]));
    Ok(())
}

#[cfg(all(feature = "archive", feature = "parser"))]
#[test]
fn standard_actions_compile_with_explicit_read_effects_and_closed_routes()
-> TestResult {
    use galadril_ontology::archive::{ArchiveReader, compile_archive};
    use galadril_ontology::authorization::{
        AuthorityRevision, CedarInput, Flow, RelationshipInput,
        SecurityEnvironment,
    };
    use galadril_ontology::knowledge::standard_sources;
    use galadril_ontology::semantic::{Environment, analyze_project};
    use galadril_ontology::syntax::parse_sources;
    use galadril_ontology::{
        Classification, ExternalTypeRegistry, VersionedName,
    };

    let modules =
        parse_sources(standard_sources()).collect::<Result<Vec<_>, _>>()?;
    let registry = ExternalTypeRegistry::default();
    let project = analyze_project(&modules, &Environment::new(&registry))?;
    let operations =
        ModuleVersion::new("gol.operations".parse()?, Version::new(1, 0, 0));
    for (name, expected) in [("Convert", 3), ("Assess", 1)] {
        let target = operations.reference(name.parse()?);
        assert_eq!(
            project
                .effects()
                .get(&target)
                .ok_or("missing read effects")?
                .len(),
            expected
        );
    }
    let authority =
        |name: &str, pin| -> Result<AuthorityRevision, Box<dyn Error>> {
            Ok(AuthorityRevision::new(
                VersionedName::new(name.parse()?, Version::new(1, 0, 0)),
                [pin; 32],
            ))
        };
    let mut profile = SecurityEnvironment::new(
        authority("test.profile", 1)?,
        Flow::new(Classification::Restricted),
    );
    assert!(compile_archive(&project, &profile).is_err());
    profile.relationship = Some(RelationshipInput::new(
        authority("test.relationship", 2)?,
        authority("test.bridge", 3)?,
    ));
    let mut cedar = CedarInput::new(
        authority("test.cedar", 4)?,
        "IAM::Actor".parse()?,
        "",
    );
    cedar.schemas.push("namespace IAM { entity Actor; }".into());
    profile.cedar = Some(cedar);
    let archive = compile_archive(&project, &profile)?;
    let reader = ArchiveReader::open(archive.bytes(), archive.pin())?;
    assert_eq!(reader.versions().ontologies.len(), 4);
    assert!(reader.versions().ontologies.contains(&operations));
    assert_eq!(reader.versions(), archive.versions());
    Ok(())
}
