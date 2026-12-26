//! Sealed contributions must be complete before matching any occurrence.

use super::*;
use crate::Classification;
use crate::authorization::{Clearance, Flow};
use crate::composition::{Plan, Route};
use crate::knowledge::RecordedAt;
use crate::shapes::Schema;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const TYPES: &str = r#"
    module sensors version "1.0.0";
    refine Sample = i64[0..100] @requires(sample.read);
    refine Other = i64[0..100];
    refine Temperature = i64[0..50] @requires(temp.read);
"#;
const LEFT: &str = r#"
    plugin weather version "1.0.0";
    port data.temp: Temperature version "1.0.0" label Internal requires data.read;
    action weather.capture uses camera at lab for quality label Internal requires weather.run;
    write weather.capture to data.temp as Temperature version "1.0.0";
"#;
const RIGHT: &str = r#"
    plugin station version "1.0.0";
    port data.alarm: bool version "1.0.0" label Internal requires alarm.read;
    action station.capture uses alarm at lab for quality label Internal requires station.run;
    write station.capture to data.alarm as bool version "1.0.0";
"#;
const JOIN: &str = r#"
    plugin review version "1.0.0";
    source data.temp: Temperature version "1.0.0" label Internal requires data.read;
    source data.alarm: bool version "1.0.0" label Internal requires alarm.read;
    action review.match uses check at lab for quality label Internal requires review.run;
    read review.match from data.temp as Temperature version "1.0.0";
    read review.match from data.alarm as bool version "1.0.0";
"#;

fn install(
    schema: &Schema,
    sources: &[&str],
) -> Result<InstalledPlan, Box<dyn std::error::Error>> {
    let plans = sources
        .iter()
        .map(|text| Plan::compile(text, Some(schema)))
        .collect::<Result<Vec<_>, _>>()?;
    let mut routes = plans
        .iter()
        .flat_map(|plan| plan.ports().keys())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|port| Route::Port(port.clone(), port.clone()))
        .collect::<Vec<_>>();
    for action in plans.iter().flat_map(|plan| plan.actions().keys()) {
        routes.push(Route::Action {
            installation: "lab.first".parse()?,
            action: action.clone(),
            emits: vec![],
            subscribes: vec![],
            dispatches: vec![],
        });
    }
    Ok(InstalledPlan::link(
        &plans.iter().collect::<Vec<_>>(),
        Some(schema),
        &routes,
    )?)
}

fn join() -> Result<InnerJoin, Box<dyn std::error::Error>> {
    Ok(InnerJoin {
        consumer: "review.match".parse()?,
        slots: vec![
            Slot {
                producer: "weather.capture".parse()?,
                port: "data.temp".parse()?,
                multiplicity: Multiplicity::Many,
            },
            Slot {
                producer: "station.capture".parse()?,
                port: "data.alarm".parse()?,
                multiplicity: Multiplicity::Many,
            },
        ],
        key_type: "Sample".parse()?,
        window: Interval::new(ValidAt(5), ValidAt(10))?,
        cut: Cut::at(RecordedAt(12)),
        row_limit: 64,
        product_limit: 32,
    })
}

fn inputs(
    join: &InnerJoin,
) -> Result<Vec<Contribution>, Box<dyn std::error::Error>> {
    let mut result = Vec::new();
    for (slot, (shape, value)) in join
        .slots
        .iter()
        .zip([("Temperature", "41"), ("bool", "true")])
    {
        let mut rows = Vec::new();
        for id in [3, 1, 2] {
            rows.push(Occurrence {
                id: NonZeroU64::new(id).ok_or("ordinal")?,
                key: 7,
                tick: ValidAt(6),
                value: value.as_bytes().to_vec(),
            });
        }
        let mut history = Requirements::default();
        history.obligations.insert("history.read".parse()?);
        result.push(Contribution {
            installation: "lab.first".parse()?,
            producer: slot.producer.clone(),
            port: slot.port.clone(),
            shape: shape.parse()?,
            key_type: join.key_type.clone(),
            window: join.window,
            cut: join.cut,
            frontier: ValidAt(10),
            count: rows.len(),
            history,
            rows,
        });
    }
    Ok(result)
}

fn context() -> Result<Computation, Box<dyn std::error::Error>> {
    Ok(Computation::from_inputs(
        Clearance::new(Classification::Restricted),
        Flow::new(Classification::Public),
    )?)
}

#[test]
fn required_producer_cannot_be_an_unresolved_import() -> TestResult {
    let schema = Schema::compile(TYPES)?;
    let join = join()?;
    let inputs = inputs(&join)?;
    let installed = install(&schema, &[LEFT, RIGHT, JOIN])?;
    join.evaluate(
        &installed,
        &schema,
        &inputs,
        &mut context()?,
        |_, _, _, _| true,
    )?;
    let incomplete = install(&schema, &[LEFT, JOIN])?;
    assert_eq!(
        join.bind(&incomplete, &schema, &inputs).err(),
        Some(Error::Binding)
    );
    Ok(())
}

#[test]
fn all_binary_key_assignments_match_nested_loop_with_permuted_inputs()
-> TestResult {
    let schema = Schema::compile(TYPES)?;
    let installed = install(&schema, &[RIGHT, JOIN, LEFT])?;
    let join = join()?;
    for mask in 0..64_u8 {
        let mut inputs = inputs(&join)?;
        for (i, row) in inputs
            .iter_mut()
            .flat_map(|input| &mut input.rows)
            .enumerate()
        {
            row.key = i64::from((mask >> i) & 1);
            if row.id.get() == 3 {
                row.tick = ValidAt(5);
            }
        }
        let [left, right] = inputs.as_slice() else {
            return Err("inputs".into());
        };
        let mut expected = Vec::new();
        for a in &left.rows {
            for b in &right.rows {
                if a.key == b.key && a.tick == b.tick {
                    expected.push((a.key, a.tick, a.id, b.id));
                }
            }
        }
        expected.sort_unstable();
        inputs.reverse();
        let result = join.evaluate(
            &installed,
            &schema,
            &inputs,
            &mut context()?,
            |_, _, _, _| true,
        )?;
        let mut actual = Vec::new();
        for product in result.products() {
            let [a, b] = product.as_slice() else {
                return Err("tuple".into());
            };
            actual.push((a.key, a.tick, a.id, b.id));
        }
        assert_eq!(actual, expected);
        assert!(
            result
                .columns()
                .iter()
                .map(|column| &column.port)
                .eq(join.slots.iter().map(|slot| &slot.port))
        );
    }
    Ok(())
}

#[test]
fn independent_checker_rejects_missing_repeated_reordered_and_foreign_occurrences()
-> TestResult {
    let schema = Schema::compile(TYPES)?;
    let installed = install(&schema, &[LEFT, RIGHT, JOIN])?;
    let join = join()?;
    let inputs = inputs(&join)?;
    let result = join.evaluate(
        &installed,
        &schema,
        &inputs,
        &mut context()?,
        |_, _, _, _| true,
    )?;
    assert_eq!(result.products().len(), 9);
    let verify = |rows: &[Vec<&Occurrence>]| {
        product::verify(&join, result.columns(), rows)
    };
    let mut rows = result.products().to_vec();
    let last = rows.pop().ok_or("missing")?;
    assert_eq!(verify(&rows), Err(Error::Encoding));
    rows.push(rows.last().ok_or("missing")?.clone());
    assert_eq!(verify(&rows), Err(Error::Encoding));
    *rows.last_mut().ok_or("missing")? = last;
    rows.reverse();
    assert_eq!(verify(&rows), Err(Error::Encoding));
    rows.reverse();
    let source = rows
        .first_mut()
        .and_then(|row| row.first_mut())
        .ok_or("missing")?;
    let mut forged = (*source).clone();
    forged.value = b"42".to_vec();
    *source = &forged;
    assert_eq!(verify(&rows), Err(Error::Encoding));
    Ok(())
}

#[test]
fn sealed_empty_result_still_requires_all_guards_and_live_authority()
-> TestResult {
    let schema = Schema::compile(TYPES)?;
    let installed = install(&schema, &[LEFT, RIGHT, JOIN])?;
    let join = join()?;
    let mut inputs = inputs(&join)?;
    let empty = inputs.last_mut().ok_or("missing")?;
    empty.rows.clear();
    empty.count = 0;
    empty.history.flow = Flow::new(Classification::Restricted);
    empty.history.obligations.insert("empty.seal".parse()?);
    let mut context = context()?;
    let result = join.evaluate(
        &installed,
        &schema,
        &inputs,
        &mut context,
        |_, _, _, _| true,
    )?;
    assert!(result.products().is_empty());
    assert_eq!(
        context.current_label()?.classification,
        Classification::Restricted
    );
    for guard in [
        "sample.read",
        "temp.read",
        "alarm.read",
        "weather.run",
        "station.run",
        "review.run",
        "history.read",
        "empty.seal",
    ] {
        assert!(result.requirements().obligations.contains(&guard.parse()?));
    }
    let mut calls = 0;
    let revoked = join.evaluate(
        &installed,
        &schema,
        &inputs,
        &mut context,
        |_, _, _, _| {
            calls += 1;
            calls == 1
        },
    );
    assert_eq!(revoked.err(), Some(Unavailable));
    assert_eq!(calls, 2);
    assert!(context.current_label().is_err());
    Ok(())
}

#[test]
fn fail_closed_on_unsealed_malformed_or_wrongly_bound_inputs() -> TestResult {
    let schema = Schema::compile(TYPES)?;
    let installed = install(&schema, &[LEFT, RIGHT, JOIN])?;
    let join = join()?;
    for case in 0..15 {
        let mut inputs = inputs(&join)?;
        let first = inputs.first_mut().ok_or("missing")?;
        let row = first.rows.first_mut().ok_or("missing")?;
        match case {
            0 => first.frontier = ValidAt(9),
            1 => first.count = 0,
            2 => first.cut = Cut::at(RecordedAt(13)),
            3 => first.window = Interval::new(ValidAt(4), ValidAt(10))?,
            4 => first.key_type = "Other".parse()?,
            5 => first.shape = "i64".parse()?,
            6 => first.producer = "station.capture".parse()?,
            7 => first.port = "data.alarm".parse()?,
            8 => row.value = b"51".to_vec(),
            9 => row.tick = ValidAt(10),
            10 => row.key = 101,
            11 => row.id = NonZeroU64::MIN,
            13 => first.installation = "lab.other".parse()?,
            12 => first.history.flow.destinations = Some(BTreeSet::new()),
            _ => {
                inputs.pop();
            },
        }
        let mut context = context()?;
        assert_eq!(
            join.evaluate(
                &installed,
                &schema,
                &inputs,
                &mut context,
                |_, _, _, _| true
            )
            .err(),
            Some(Unavailable),
            "case {case}"
        );
        assert!(context.current_label().is_err());
    }
    Ok(())
}

#[test]
fn quotas_and_functional_constraints_include_unmatched_inputs() -> TestResult {
    let schema = Schema::compile(TYPES)?;
    let installed = install(&schema, &[LEFT, RIGHT, JOIN])?;
    let mut join = join()?;
    let mut inputs = inputs(&join)?;
    join.product_limit = 8;
    assert!(
        join.evaluate(
            &installed,
            &schema,
            &inputs,
            &mut context()?,
            |_, _, _, _| true
        )
        .is_err()
    );
    for row in &mut inputs.last_mut().ok_or("missing")?.rows {
        row.key = 9;
    }
    assert!(
        join.evaluate(
            &installed,
            &schema,
            &inputs,
            &mut context()?,
            |_, _, _, _| true
        )?
        .products()
        .is_empty()
    );
    join.row_limit = 5;
    assert!(
        join.evaluate(
            &installed,
            &schema,
            &inputs,
            &mut context()?,
            |_, _, _, _| true
        )
        .is_err()
    );
    join.row_limit = 6;
    join.slots.first_mut().ok_or("slot")?.multiplicity =
        Multiplicity::Functional;
    assert!(
        join.evaluate(
            &installed,
            &schema,
            &inputs,
            &mut context()?,
            |_, _, _, _| true
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn three_typed_producers_require_one_common_group_and_preserve_column_order()
-> TestResult {
    let schema = Schema::compile(TYPES)?;
    let auxiliary = r#"
        plugin clock version "1.0.0";
        port data.time: i64 version "1.0.0" label Internal requires time.read;
        action clock.sample uses time at lab for quality label Internal requires clock.run;
        write clock.sample to data.time as i64 version "1.0.0";
    "#;
    let consumer = format!(
        r#"{JOIN}
        source data.time: i64 version "1.0.0" label Internal requires time.read;
        read review.match from data.time as i64 version "1.0.0";
    "#
    );
    let installed = install(&schema, &[auxiliary, LEFT, &consumer, RIGHT])?;
    let mut join = join()?;
    let mut inputs = inputs(&join)?;
    let mut extra = inputs.first().ok_or("missing")?.clone();
    extra.shape = "i64".parse()?;
    extra.producer = "clock.sample".parse()?;
    extra.port = "data.time".parse()?;
    for (tick, row) in (5..8).zip(&mut extra.rows) {
        row.tick = ValidAt(tick);
    }
    join.slots.insert(
        1,
        Slot {
            producer: extra.producer.clone(),
            port: extra.port.clone(),
            multiplicity: Multiplicity::Functional,
        },
    );
    inputs.push(extra);
    let joined = join.evaluate(
        &installed,
        &schema,
        &inputs,
        &mut context()?,
        |_, _, _, _| true,
    )?;
    assert_eq!(joined.products().len(), 9);
    assert!(
        joined
            .requirements()
            .obligations
            .contains(&"clock.run".parse()?)
    );
    for tuple in joined.products() {
        let [left, middle, right] = tuple.as_slice() else {
            return Err("tuple".into());
        };
        assert_eq!(
            (left.tick, middle.tick, right.tick),
            (ValidAt(6), ValidAt(6), ValidAt(6))
        );
        assert_eq!(middle.id, NonZeroU64::MIN);
    }
    Ok(())
}

#[test]
fn matching_product_overflow_is_refused_before_materialization() -> TestResult
{
    let join = join()?;
    let mut inputs = inputs(&join)?;
    let first = inputs.first_mut().ok_or("missing")?;
    let prototype = first.rows.first().ok_or("missing")?.clone();
    first.rows.clear();
    for id in 1..=64 {
        let mut row = prototype.clone();
        row.id = NonZeroU64::new(id).ok_or("ordinal")?;
        first.rows.push(row);
    }
    first.count = first.rows.len();
    let mut columns = vec![&*first; MAX_COLUMNS];
    assert_eq!(product::build(&columns, MAX_PRODUCTS), Err(Error::Limit));
    let mut absent = first.clone();
    absent.rows.clear();
    absent.count = 0;
    *columns.last_mut().ok_or("column")? = &absent;
    assert!(product::build(&columns, MAX_PRODUCTS)?.is_empty());
    Ok(())
}

#[test]
fn over_budget_manifests_do_not_reach_authentication_or_matching() -> TestResult
{
    let schema = Schema::compile(TYPES)?;
    let installed = install(&schema, &[LEFT, RIGHT, JOIN])?;
    let join = join()?;
    for case in 0..2 {
        let mut inputs = inputs(&join)?;
        let first = inputs.first_mut().ok_or("column")?;
        if case == 0 {
            first
                .rows
                .first_mut()
                .ok_or("row")?
                .value
                .resize(MAX_PAYLOAD_BYTES, 0);
        } else {
            first.history.obligations.insert("x".repeat(129).parse()?);
        }
        let mut calls = 0;
        let mut context = context()?;
        let result = join.evaluate(
            &installed,
            &schema,
            &inputs,
            &mut context,
            |_, _, _, _| {
                calls += 1;
                true
            },
        );
        assert_eq!(calls, 0);
        assert!(result.is_err());
        assert!(context.current_label().is_err());
    }
    Ok(())
}

mod record_transform;

#[test]
fn additive_union_preserves_distinct_equal_values_without_matching()
-> TestResult {
    let schema = Schema::compile(TYPES)?;
    let right = RIGHT.replace("bool", "Temperature");
    let consumer = JOIN.replace("bool", "Temperature");
    let installed = install(&schema, &[LEFT, &right, &consumer])?;
    let roster = join()?;
    let mut inputs = inputs(&roster)?;
    let second = inputs.last_mut().ok_or("column")?;
    second.shape = "Temperature".parse()?;
    for row in &mut second.rows {
        row.key = 9;
        row.value = b"41".to_vec();
    }
    let mode = AdditiveUnion {
        roster,
        element: "Temperature".parse()?,
    };
    let result = mode.evaluate(
        &installed,
        &schema,
        &inputs,
        &mut context()?,
        |_, _, _, _| true,
    )?;
    assert_eq!(result.rows().len(), 6);
    assert_eq!(result.binding(), (&mode, &installed));
    assert!(result.rows().iter().all(|(_, row)| row.value == b"41"));
    let identities = result
        .rows()
        .iter()
        .map(|(column, row)| {
            (column.producer.as_str().to_owned(), row.id.get())
        })
        .collect::<Vec<_>>();
    assert_eq!(
        identities,
        [
            ("station.capture", 1),
            ("station.capture", 2),
            ("station.capture", 3),
            ("weather.capture", 1),
            ("weather.capture", 2),
            ("weather.capture", 3)
        ]
        .map(|(name, id)| (name.to_owned(), id))
    );
    let mut forged = result.rows().to_vec();
    forged.reverse();
    assert!(additive::replay(result.columns(), &forged).is_err());
    forged.pop();
    assert!(additive::replay(result.columns(), &forged).is_err());
    inputs.reverse();
    for input in &mut inputs {
        input.rows.reverse();
    }
    let next = mode.evaluate(
        &installed,
        &schema,
        &inputs,
        &mut context()?,
        |_, _, _, _| true,
    )?;
    assert_eq!(
        next.rows()
            .iter()
            .map(|(column, row)| (
                column.producer.as_str().to_owned(),
                row.id.get()
            ))
            .collect::<Vec<_>>(),
        identities
    );
    Ok(())
}

#[test]
fn additive_union_requires_every_seal_and_counts_even_unmatched_rows()
-> TestResult {
    let schema = Schema::compile(TYPES)?;
    let right = RIGHT.replace("bool", "Temperature");
    let consumer = JOIN.replace("bool", "Temperature");
    let installed = install(&schema, &[LEFT, &right, &consumer])?;
    let mut mode = AdditiveUnion {
        roster: join()?,
        element: "Temperature".parse()?,
    };
    let mut inputs = inputs(&mode.roster)?;
    let empty = inputs.last_mut().ok_or("column")?;
    empty.shape = "Temperature".parse()?;
    empty.rows.clear();
    empty.count = 0;
    empty.history.flow = Flow::new(Classification::Restricted);
    empty.history.obligations.insert("empty.seal".parse()?);
    mode.roster.product_limit = 3;
    let result = mode.evaluate(
        &installed,
        &schema,
        &inputs,
        &mut context()?,
        |_, _, _, _| true,
    )?;
    assert_eq!(result.rows().len(), 3);
    assert_eq!(result.columns().len(), 2);
    assert_eq!(
        result.requirements().flow.classification,
        Classification::Restricted
    );
    assert!(
        result
            .requirements()
            .obligations
            .contains(&"empty.seal".parse()?)
    );
    for case in 0..6 {
        let mut changed = mode.clone();
        let mut claims = inputs.clone();
        match case {
            0 => changed.roster.product_limit = 2,
            1 => changed.element = "Other".parse()?,
            2 => {
                claims.pop();
            },
            3 => claims.last_mut().ok_or("column")?.frontier = ValidAt(9),
            4 => {
                claims
                    .first_mut()
                    .ok_or("column")?
                    .rows
                    .first_mut()
                    .ok_or("row")?
                    .id = NonZeroU64::MIN
            },
            _ => {},
        }
        let mut ctx = context()?;
        let mut calls = 0;
        assert!(
            changed
                .evaluate(
                    &installed,
                    &schema,
                    &claims,
                    &mut ctx,
                    |_, _, _, _| {
                        calls += 1;
                        case != 5 || calls < 2
                    }
                )
                .is_err()
        );
        assert!(ctx.current_label().is_err());
    }
    Ok(())
}
