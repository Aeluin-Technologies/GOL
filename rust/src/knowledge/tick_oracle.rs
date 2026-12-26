//! Independent point replay and adversarial boundary checks for metric
//! evidence.

use std::num::{NonZeroU32, NonZeroU64};

use super::{
    Attitude, Basis, Cut, Dependency, Gate, Interval, MetricQuery, MetricRow,
    MetricSource, Partition, ProducedAt, RecordedAt, Statement, Status,
    TickDirection, TickExtent, TickPosition, TickQuantifier, TickWindow,
    ValidAt,
};
use crate::authorization::{Clearance, Computation, Flow};
use crate::connection::{Connection, Stage};
use crate::{Classification, ModuleVersion, Version};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn context() -> Result<Computation, Box<dyn std::error::Error>> {
    Ok(Computation::from_inputs(
        Clearance::new(Classification::Restricted),
        Flow::new(Classification::Public),
    )?)
}

fn statement() -> Result<Statement, Box<dyn std::error::Error>> {
    let module = ModuleVersion::new("sensor".parse()?, Version::new(1, 0, 0));
    Ok(Statement::new(
        module.reference("Reading".parse()?),
        NonZeroU64::MIN,
    ))
}

fn row(
    extent: TickExtent,
    attitude: Attitude,
    replaces: Option<NonZeroU32>,
    dependency: &Dependency,
) -> MetricRow<'_> {
    MetricRow {
        extent,
        produced: ProducedAt(7),
        recorded: RecordedAt(7),
        attitude,
        replaces,
        basis: match attitude {
            Attitude::Withdraw => Basis::Retraction,
            Attitude::Hypothesis => Basis::Hypothesis,
            _ => Basis::Assertion,
        },
        dependency,
    }
}

fn route() -> Result<Connection, Box<dyn std::error::Error>> {
    Ok(Connection {
        purpose: "audit".parse()?,
        destination: "lab".parse()?,
    })
}

#[test]
fn existential_hit_does_not_cover_a_missing_tick() -> TestResult {
    let partition = Partition::new([1; 32], [2; 32])?;
    let sink = Flow::new(Classification::Public);
    let auth = Dependency::new(partition, [3; 32], sink.clone())?;
    let gate = Gate {
        control: &auth,
        sink: &sink,
        route: &route()?,
    };
    let claim = statement()?;
    let cut = Cut::at(RecordedAt(7));
    let query = MetricQuery {
        statement: &claim,
        cut,
        window: TickWindow::new(
            ValidAt(0),
            TickDirection::Past,
            1,
            2,
            TickPosition::Predecessor,
        )?,
    };
    let rows = [row(
        TickExtent::Point(ValidAt(-1)),
        Attitude::Support,
        None,
        &auth,
    )];
    let partial = MetricSource {
        statement: &claim,
        cut,
        expected: 1,
        coverage: &[ValidAt(-1)],
        seal: &auth,
        rows: &rows,
    };
    let mut failed = context()?;
    assert!(
        gate.evaluate_window(&mut failed, &query, &partial, |_, _| Some(
            partition
        ))
        .is_err()
    );
    assert!(failed.current_label().is_err());
    let complete = MetricSource {
        coverage: &[ValidAt(-2), ValidAt(-1)],
        ..partial
    };
    let reviewed =
        gate.evaluate_window(&mut context()?, &query, &complete, |_, _| {
            Some(partition)
        })?;
    assert_eq!(
        reviewed.value().status(TickQuantifier::Any),
        Status::Supported
    );
    assert_eq!(
        reviewed.value().status(TickQuantifier::Every),
        Status::Unknown
    );
    Ok(())
}

fn period(start: i64, end: i64) -> Result<TickExtent, super::HistoryError> {
    Ok(TickExtent::Period(Interval::new(
        ValidAt(start),
        ValidAt(end),
    )?))
}

fn revision(i: u32) -> Result<NonZeroU32, super::Unavailable> {
    NonZeroU32::new(i).ok_or(super::Unavailable)
}

fn replay<'a>(
    claim: &'a Statement,
    auth: &Dependency,
    rows: &[MetricRow<'_>],
    cut: Cut,
    window: TickWindow,
) -> Result<
    super::Reviewed<super::MetricEvidence<'a>>,
    Box<dyn std::error::Error>,
> {
    let sink = Flow::new(Classification::Restricted);
    let gate = Gate {
        control: auth,
        sink: &sink,
        route: &route()?,
    };
    let query = MetricQuery {
        statement: claim,
        cut,
        window,
    };
    let coverage = window.ticks().collect::<Vec<_>>();
    let source = MetricSource {
        statement: claim,
        cut,
        expected: u32::try_from(rows.len())?,
        coverage: &coverage,
        seal: auth,
        rows,
    };
    Ok(
        gate.evaluate_window(&mut context()?, &query, &source, |_, _| {
            Some(auth.partition())
        })?,
    )
}

#[test]
fn tied_corrections_never_resurrect_replaced_periods() -> TestResult {
    let partition = Partition::new([1; 32], [2; 32])?;
    let auth = Dependency::new(
        partition,
        [3; 32],
        Flow::new(Classification::Public),
    )?;
    let retired = Dependency::new(
        partition,
        [4; 32],
        Flow::new(Classification::Restricted),
    )?;
    let claim = statement()?;
    let rows = [
        row(period(1, 5)?, Attitude::Support, None, &retired),
        row(period(2, 3)?, Attitude::Refute, None, &auth),
        row(period(6, 8)?, Attitude::Support, Some(revision(1)?), &auth),
        row(period(2, 3)?, Attitude::Withdraw, Some(revision(2)?), &auth),
    ];
    let window = TickWindow::new(
        ValidAt(2),
        TickDirection::Past,
        0,
        0,
        TickPosition::Local,
    )?;
    for (n, expected) in [
        (1, Status::Supported),
        (2, Status::Conflicting),
        (3, Status::Refuted),
        (4, Status::Unknown),
    ] {
        let cut = Cut::through(RecordedAt(7), revision(n)?);
        let receipt = replay(&claim, &auth, &rows, cut, window)?;
        assert_eq!(receipt.value().query().cut, cut);
        assert_eq!(receipt.value().status(TickQuantifier::Any), expected);
        assert_eq!(receipt.value().status(TickQuantifier::Every), expected);
        assert_eq!(receipt.label().classification, Classification::Restricted);
        assert!(receipt.obligations().contains(&[4; 32]));
    }
    let cut = Cut::at(RecordedAt(7));
    assert_eq!(
        replay(&claim, &auth, &rows, cut, window)?
            .value()
            .status(TickQuantifier::Any),
        Status::Unknown
    );
    let gate = Gate {
        control: &auth,
        sink: &Flow::new(Classification::Restricted),
        route: &route()?,
    };
    let query = MetricQuery {
        statement: &claim,
        cut,
        window,
    };
    let source = MetricSource {
        statement: &claim,
        cut,
        expected: 4,
        coverage: &[ValidAt(2)],
        seal: &auth,
        rows: &rows,
    };
    for denied in [Stage::Read, Stage::Release] {
        let mut failed = context()?;
        let mut visited = Vec::new();
        assert!(
            gate.evaluate_window(
                &mut failed,
                &query,
                &source,
                |stage, obligations| {
                    assert!(obligations.contains(&[4; 32]));
                    visited.push(stage);
                    (stage != denied).then_some(partition)
                }
            )
            .is_err()
        );
        assert_eq!(visited.last(), Some(&denied));
        assert!(failed.current_label().is_err());
    }
    Ok(())
}

#[test]
fn maximum_tick_is_a_real_instant_and_offsets_do_not_wrap() -> TestResult {
    let auth = Dependency::new(
        Partition::new([1; 32], [2; 32])?,
        [3; 32],
        Flow::new(Classification::Public),
    )?;
    let claim = statement()?;
    let min = ValidAt(i64::MIN);
    let max = ValidAt(i64::MAX);
    let cut = Cut::at(RecordedAt(7));
    let rows = [
        row(TickExtent::From(max), Attitude::Support, None, &auth),
        row(TickExtent::Point(max), Attitude::Refute, None, &auth),
        row(
            period(i64::MIN, i64::MAX)?,
            Attitude::Hypothesis,
            None,
            &auth,
        ),
    ];
    let predecessor = TickPosition::Predecessor;
    let future = TickDirection::Future;
    let past = TickDirection::Past;
    let at_max =
        TickWindow::new(min, future, u64::MAX, u64::MAX, predecessor)?;
    let receipt = replay(&claim, &auth, &rows, cut, at_max)?;
    assert_eq!(
        receipt.value().status(TickQuantifier::Every),
        Status::Conflicting
    );
    assert_eq!(
        receipt.value().points().first().map(|(tick, _)| *tick),
        Some(max)
    );
    let at_min = TickWindow::new(max, past, u64::MAX, u64::MAX, predecessor)?;
    let receipt = replay(&claim, &auth, &rows, cut, at_min)?;
    assert_eq!(receipt.value().status(TickQuantifier::Any), Status::Unknown);
    assert_eq!(
        receipt
            .value()
            .points()
            .first()
            .ok_or("missing tick")?
            .1
            .hypotheses(),
        &[3]
    );
    assert!(TickWindow::new(max, future, 0, 1, predecessor).is_err());
    assert!(TickWindow::new(min, past, 1, 1, predecessor).is_err());
    assert!(TickWindow::new(min, future, 0, u64::MAX, predecessor).is_err());
    assert!(TickWindow::new(max, past, 0, 4096, predecessor).is_err());
    assert!(TickWindow::new(max, past, 2, 1, predecessor).is_err());
    assert!(TickWindow::new(max, past, 0, 1, TickPosition::Local).is_err());
    let large = TickWindow::new(max, past, 0, 4095, predecessor)?;
    assert_eq!(large.ticks().count(), 4096);
    let excessive = (0..17)
        .map(|_| row(TickExtent::Point(max), Attitude::Support, None, &auth))
        .collect::<Vec<_>>();
    assert!(replay(&claim, &auth, &excessive, cut, large).is_err());
    Ok(())
}

// Direct time comparisons and a scan of all replacement edges deliberately
// avoid the rank projection, History selector and production interval test.
fn witnesses(rows: &[MetricRow<'_>], t: i64, sign: Attitude) -> Vec<u32> {
    (1u32..)
        .zip(rows)
        .filter_map(|(id, record)| {
            let retired = rows
                .iter()
                .any(|r| r.replaces.map(NonZeroU32::get) == Some(id));
            let active = match record.extent {
                TickExtent::Point(at) => at.0 == t,
                TickExtent::Period(interval) => {
                    let (left, right) = interval.bounds();
                    left.0 <= t && t < right.0
                },
                TickExtent::From(start) => start.0 <= t,
            };
            (record.attitude == sign && active && !retired).then_some(id)
        })
        .collect()
}

fn compare_points(
    evidence: &super::MetricEvidence<'_>,
    rows: &[MetricRow<'_>],
    expected: &[i64],
) {
    assert_eq!(evidence.points().len(), expected.len());
    let mut positive = 0;
    let mut negative = 0;
    for ((tick, assessment), &t) in evidence.points().iter().zip(expected) {
        assert_eq!(tick.0, t);
        let plus = witnesses(rows, t, Attitude::Support);
        let minus = witnesses(rows, t, Attitude::Refute);
        assert_eq!(assessment.supports(), plus);
        assert_eq!(assessment.refutations(), minus);
        assert_eq!(
            assessment.hypotheses(),
            witnesses(rows, t, Attitude::Hypothesis)
        );
        positive += usize::from(!plus.is_empty());
        negative += usize::from(!minus.is_empty());
    }
    assert_eq!(
        evidence.status(TickQuantifier::Any),
        Status::from_bits(positive > 0, negative > 0)
    );
    assert_eq!(
        evidence.status(TickQuantifier::Every),
        Status::from_bits(
            positive == expected.len(),
            negative == expected.len()
        )
    );
}

#[test]
fn every_edit_prefix_matches_direct_point_replay() -> TestResult {
    let claim = statement()?;
    let auth = Dependency::new(
        Partition::new([1; 32], [2; 32])?,
        [3; 32],
        Flow::new(Classification::Public),
    )?;
    let rows = [
        row(period(0, 2)?, Attitude::Support, None, &auth),
        row(period(2, 4)?, Attitude::Support, None, &auth),
        row(TickExtent::Point(ValidAt(2)), Attitude::Refute, None, &auth),
        row(
            TickExtent::From(ValidAt(0)),
            Attitude::Hypothesis,
            None,
            &auth,
        ),
        row(period(2, 4)?, Attitude::Support, Some(revision(2)?), &auth),
        row(
            TickExtent::Point(ValidAt(1)),
            Attitude::Support,
            Some(revision(1)?),
            &auth,
        ),
        row(
            TickExtent::Point(ValidAt(1)),
            Attitude::Withdraw,
            Some(revision(6)?),
            &auth,
        ),
        row(
            TickExtent::From(ValidAt(3)),
            Attitude::Refute,
            Some(revision(3)?),
            &auth,
        ),
        row(TickExtent::From(ValidAt(2)), Attitude::Support, None, &auth),
    ];
    for n in 0..=rows.len() {
        let prefix = rows.get(..n).ok_or("missing prefix")?;
        for head in -2..=5 {
            for direction in [TickDirection::Past, TickDirection::Future] {
                for (lo, hi) in [(0, 0), (0, 2), (1, 3), (2, 2)] {
                    let window = TickWindow::new(
                        ValidAt(head),
                        direction,
                        lo,
                        hi,
                        TickPosition::Predecessor,
                    )?;
                    let mut ticks = Vec::new();
                    for d in lo..=hi {
                        let shift = i64::try_from(d)?;
                        ticks.push(if direction == TickDirection::Past {
                            head - shift
                        } else {
                            head + shift
                        });
                    }
                    ticks.sort_unstable();
                    for t in -6..=9 {
                        assert_eq!(
                            window.affected_by(ValidAt(t)),
                            ticks.contains(&t)
                        );
                    }
                    let reviewed = replay(
                        &claim,
                        &auth,
                        prefix,
                        Cut::at(RecordedAt(7)),
                        window,
                    )?;
                    compare_points(reviewed.value(), prefix, &ticks);
                    if direction == TickDirection::Past &&
                        (lo, hi) == (0, 2) &&
                        (2..=3).contains(&head)
                    {
                        let universal =
                            reviewed.value().status(TickQuantifier::Every);
                        if n == 2 || n == 5 || (n == 6 && head == 3) {
                            assert_eq!(universal, Status::Supported);
                        }
                        if n == 7 || (n == 6 && head == 2) {
                            assert_eq!(universal, Status::Unknown);
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
fn rejects_stale_seals_malformed_history_and_wrong_coverage() -> TestResult {
    let partition = Partition::new([1; 32], [2; 32])?;
    let auth = Dependency::new(
        partition,
        [3; 32],
        Flow::new(Classification::Public),
    )?;
    let claim = statement()?;
    let gate = Gate {
        control: &auth,
        sink: &Flow::new(Classification::Restricted),
        route: &route()?,
    };
    let cut = Cut::at(RecordedAt(7));
    let window = TickWindow::new(
        ValidAt(0),
        TickDirection::Future,
        0,
        1,
        TickPosition::Predecessor,
    )?;
    let query = MetricQuery {
        statement: &claim,
        cut,
        window,
    };
    let source = MetricSource {
        statement: &claim,
        cut,
        expected: 0,
        coverage: &[ValidAt(0), ValidAt(1)],
        seal: &auth,
        rows: &[],
    };
    let other = Dependency::new(
        Partition::new([1; 32], [9; 32])?,
        [3; 32],
        Flow::new(Classification::Public),
    )?;
    for invalid in [
        MetricSource {
            expected: 1,
            ..source
        },
        MetricSource {
            cut: Cut::through(RecordedAt(7), revision(1)?),
            ..source
        },
        MetricSource {
            coverage: &[ValidAt(0), ValidAt(0)],
            ..source
        },
        MetricSource {
            coverage: &[ValidAt(1), ValidAt(0)],
            ..source
        },
        MetricSource {
            seal: &other,
            ..source
        },
    ] {
        let mut failed = context()?;
        assert!(
            gate.evaluate_window(&mut failed, &query, &invalid, |_, _| Some(
                partition
            ))
            .is_err()
        );
        assert!(failed.current_label().is_err());
    }
    let extent = TickExtent::Point(ValidAt(0));
    let sample = || row(extent, Attitude::Support, None, &auth);
    for invalid in [
        MetricRow {
            produced: ProducedAt(8),
            ..sample()
        },
        MetricRow {
            basis: Basis::Prediction,
            ..sample()
        },
        row(extent, Attitude::Withdraw, None, &auth),
        row(extent, Attitude::Refute, Some(revision(1)?), &auth),
    ] {
        assert!(replay(&claim, &auth, &[invalid], cut, window).is_err());
    }
    Ok(())
}
