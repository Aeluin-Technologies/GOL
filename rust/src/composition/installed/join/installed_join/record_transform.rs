//! Product construction preserves typed fields, guards and source positions.

use super::*;

#[test]
fn record_transform_rejects_unrelated_nominal_field_even_when_value_fits()
-> TestResult {
    let schema = Schema::compile(&format!(
        r#"{TYPES}
        record Report @requires(report.create) {{
            reading: Other;
            alert: bool;
        }}"#
    ))?;
    let installed = install(&schema, &[LEFT, RIGHT, JOIN])?;
    let join = join()?;
    let inputs = inputs(&join)?;
    let joined = join.evaluate(
        &installed,
        &schema,
        &inputs,
        &mut context()?,
        |_, _, _, _| true,
    )?;
    let record = br#"{"fields":{"alert":true,"reading":41},"type":"Report"}"#;
    schema.validate("Report", record)?;
    let transform = report()?;
    assert!(
        transform
            .apply(&joined, &schema, &mut context()?, |_, _, _| true)
            .is_err()
    );
    Ok(())
}

fn report() -> Result<RecordTransform, Box<dyn std::error::Error>> {
    Ok(RecordTransform {
        installation: "lab.first".parse()?,
        consumer: "review.match".parse()?,
        output: "Report".parse()?,
        obligation: "report.build".parse()?,
        fields: vec![
            ("reading".parse()?, "data.temp".parse()?),
            ("alert".parse()?, "data.alarm".parse()?),
        ],
    })
}

fn report_schema() -> Result<Schema, Box<dyn std::error::Error>> {
    Ok(Schema::compile(&format!(
        r#"{TYPES}
        record Report @label(Restricted) @requires(report.create) {{
            reading: Temperature;
            alert: bool;
        }}"#
    ))?)
}

#[test]
fn record_construction_preserves_all_sites_and_guards_and_replays_fields()
-> TestResult {
    let schema = report_schema()?;
    let installed = install(&schema, &[LEFT, RIGHT, JOIN])?;
    let join = join()?;
    let inputs = inputs(&join)?;
    let joined = join.evaluate(
        &installed,
        &schema,
        &inputs,
        &mut context()?,
        |_, _, _, _| true,
    )?;
    let transform = report()?;
    let mut context = context()?;
    let batch =
        transform.apply(&joined, &schema, &mut context, |_, _, _| true)?;
    assert_eq!(batch.binding().0, &transform);
    assert_eq!(batch.records().len(), 9);
    assert_eq!(
        batch.requirements().flow.classification,
        Classification::Restricted
    );
    assert_eq!(context.current_label()?, &batch.requirements().flow);
    assert!(
        joined
            .requirements()
            .obligations
            .is_subset(&batch.requirements().obligations)
    );
    for name in ["report.create", "report.build"] {
        assert!(batch.requirements().obligations.contains(&name.parse()?));
    }
    let mut evidence = Vec::new();
    for ((value, origins), tuple) in batch.records().zip(joined.products()) {
        assert_eq!(
            value,
            br#"{"fields":{"alert":true,"reading":41},"type":"Report"}"#
        );
        assert_eq!(origins, tuple);
        evidence.push(value.to_vec());
    }
    *evidence.first_mut().ok_or("missing")? =
        br#"{"fields":{"alert":true,"reading":42},"type":"Report"}"#.to_vec();
    schema.validate("Report", evidence.first().ok_or("missing")?)?;
    assert_eq!(
        transform.replay(&joined, &schema, &evidence),
        Err(Error::Encoding)
    );
    evidence.pop();
    assert_eq!(
        transform.replay(&joined, &schema, &evidence),
        Err(Error::Encoding)
    );
    Ok(())
}

#[test]
fn empty_join_rejects_malformed_maps_downcasts_and_stale_installations()
-> TestResult {
    let schema = report_schema()?;
    let installed = install(&schema, &[LEFT, RIGHT, JOIN])?;
    let join = join()?;
    let mut inputs = inputs(&join)?;
    let first = inputs.first_mut().ok_or("column")?;
    first.rows.clear();
    first.count = 0;
    let joined = join.evaluate(
        &installed,
        &schema,
        &inputs,
        &mut context()?,
        |_, _, _, _| true,
    )?;
    for case in 0..6 {
        let mut transform = report()?;
        match case {
            0 => transform.installation = "lab.second".parse()?,
            1 => transform.consumer = "station.capture".parse()?,
            2 => transform.output = "Other".parse()?,
            3 => {
                transform.fields.pop();
            },
            4 => {
                transform.fields.first_mut().ok_or("field")?.0 =
                    "alert".parse()?
            },
            _ => {
                transform.fields.last_mut().ok_or("field")?.1 =
                    "data.temp".parse()?
            },
        }
        let mut ctx = context()?;
        assert!(
            transform
                .apply(&joined, &schema, &mut ctx, |_, _, _| true)
                .is_err()
        );
        assert!(ctx.current_label().is_err());
    }
    let wider = JOIN.replace("as Temperature", "as i64");
    let other = install(&schema, &[LEFT, RIGHT, &wider])?;
    let joined = join.evaluate(
        &other,
        &schema,
        &inputs,
        &mut context()?,
        |_, _, _, _| true,
    )?;
    assert!(
        report()?
            .apply(&joined, &schema, &mut context()?, |_, _, _| true)
            .is_err()
    );
    Ok(())
}

#[test]
fn transform_fails_on_revocation_clearance_and_forbidden_route() -> TestResult
{
    let schema = report_schema()?;
    let installed = install(&schema, &[LEFT, RIGHT, JOIN])?;
    let join = join()?;
    let inputs = inputs(&join)?;
    let joined = join.evaluate(
        &installed,
        &schema,
        &inputs,
        &mut context()?,
        |_, _, _, _| true,
    )?;
    let transform = report()?;
    let mut ctx = context()?;
    let mut calls = 0;
    assert!(
        transform
            .apply(&joined, &schema, &mut ctx, |_, _, _| {
                calls += 1;
                calls == 1
            })
            .is_err()
    );
    assert_eq!(calls, 2);
    assert!(ctx.current_label().is_err());
    let mut low = Computation::from_inputs(
        Clearance::new(Classification::Internal),
        Flow::new(Classification::Public),
    )?;
    assert!(
        transform
            .apply(&joined, &schema, &mut low, |_, _, _| true)
            .is_err()
    );
    assert!(low.current_label().is_err());
    let mut denied = Flow::new(Classification::Internal);
    denied.purposes = Some(BTreeSet::from(["other".parse()?]));
    let mut blocked = Computation::from_inputs(
        Clearance::new(Classification::Restricted),
        denied,
    )?;
    assert!(
        transform
            .apply(&joined, &schema, &mut blocked, |_, _, _| true)
            .is_err()
    );
    assert!(blocked.current_label().is_err());
    Ok(())
}

#[test]
fn nested_record_retains_concrete_subtype_tag_and_hidden_guard() -> TestResult
{
    let schema = Schema::compile(&format!(
        r#"{TYPES}
        interface Reading {{ value: Temperature; }}
        record Audited implements Reading @requires(audit.guard) {{ value: Temperature; }}
        record Report {{ reading: Reading; alert: bool; }}"#
    ))?;
    let left = LEFT.replace("Temperature", "Audited");
    let consumer = JOIN
        .replace("Temperature", "Audited")
        .replace("as Audited", "as Reading");
    let installed = install(&schema, &[&left, RIGHT, &consumer])?;
    let join = join()?;
    let mut inputs = inputs(&join)?;
    let first = inputs.first_mut().ok_or("column")?;
    first.shape = "Audited".parse()?;
    for row in &mut first.rows {
        row.value = br#"{"fields":{"value":41},"type":"Audited"}"#.to_vec();
    }
    let joined = join.evaluate(
        &installed,
        &schema,
        &inputs,
        &mut context()?,
        |_, _, _, _| true,
    )?;
    let transform = report()?;
    let batch =
        transform.apply(&joined, &schema, &mut context()?, |_, _, _| true)?;
    assert!(
        batch
            .requirements()
            .obligations
            .contains(&"audit.guard".parse()?)
    );
    assert_eq!(batch.records().next().ok_or("record")?.0,
        br#"{"fields":{"alert":true,"reading":{"fields":{"value":41},"type":"Audited"}},"type":"Report"}"#);
    Ok(())
}

#[test]
fn foreign_mapping_cannot_swap_same_typed_inputs() -> TestResult {
    let schema = Schema::compile(&format!(
        r#"{TYPES}
        record Report {{ reading: Temperature; alert: Temperature; }}"#
    ))?;
    let right = RIGHT.replace("bool", "Temperature");
    let consumer = JOIN.replace("bool", "Temperature");
    let installed = install(&schema, &[LEFT, &right, &consumer])?;
    let join = join()?;
    let mut inputs = inputs(&join)?;
    let second = inputs.last_mut().ok_or("column")?;
    second.shape = "Temperature".parse()?;
    for row in &mut second.rows {
        row.value = b"42".to_vec();
    }
    let joined = join.evaluate(
        &installed,
        &schema,
        &inputs,
        &mut context()?,
        |_, _, _, _| true,
    )?;
    let approved = report()?;
    let mut substituted = approved.clone();
    let [first, second] = substituted.fields.as_mut_slice() else {
        return Err("map".into());
    };
    std::mem::swap(&mut first.1, &mut second.1);
    let candidate = proposal(&substituted, &joined, &schema)?;
    let history = Requirements::default();
    let owner = invocation(&approved, &joined, &history);
    assert!(
        owner
            .verify(candidate, &schema, &mut context()?, |_, _, _| true)
            .is_err()
    );
    for column in &mut inputs {
        column.rows.clear();
        column.count = 0;
    }
    let empty = join.evaluate(
        &installed,
        &schema,
        &inputs,
        &mut context()?,
        |_, _, _, _| true,
    )?;
    let owner = invocation(&approved, &empty, &history);
    let candidate = proposal(&substituted, &empty, &schema)?;
    assert!(
        owner
            .verify(candidate, &schema, &mut context()?, |_, _, _| true)
            .is_err()
    );
    Ok(())
}

fn invocation<'a>(
    approved: &'a RecordTransform,
    joined: &'a Joined<'a>,
    history: &'a Requirements,
) -> ForeignInvocation<'a> {
    ForeignInvocation {
        approved,
        joined,
        implementation: [1; 32],
        invocation: [2; 32],
        history,
    }
}

fn proposal(
    transform: &RecordTransform,
    joined: &Joined<'_>,
    schema: &Schema,
) -> Result<ForeignProposal, Box<dyn std::error::Error>> {
    let batch =
        transform.apply(joined, schema, &mut context()?, |_, _, _| true)?;
    Ok(ForeignProposal {
        transform: transform.clone(),
        implementation: [1; 32],
        invocation: [2; 32],
        records: batch.records().map(|(record, _)| record.to_vec()).collect(),
        origins: batch
            .records()
            .map(|(_, rows)| rows.iter().map(|row| row.id).collect())
            .collect(),
    })
}

#[test]
fn foreign_owner_checks_occurrences_history_and_both_decisions() -> TestResult
{
    let schema = report_schema()?;
    let installed = install(&schema, &[LEFT, RIGHT, JOIN])?;
    let join = join()?;
    let inputs = inputs(&join)?;
    let joined = join.evaluate(
        &installed,
        &schema,
        &inputs,
        &mut context()?,
        |_, _, _, _| true,
    )?;
    let approved = report()?;
    let mut history = Requirements::default();
    let guard: QualifiedName = "foreign.control".parse()?;
    history.obligations.insert(guard.clone());
    let owner = invocation(&approved, &joined, &history);
    let mut candidate = proposal(&approved, &joined, &schema)?;
    candidate.transform.fields.reverse();
    let mut calls = 0;
    let verified = owner.verify(
        candidate.clone(),
        &schema,
        &mut context()?,
        |_, _, required| {
            calls += 1;
            required.obligations.contains(&guard)
        },
    )?;
    assert_eq!(calls, 2);
    assert_eq!(verified.invocation().implementation, [1; 32]);
    assert!(verified.batch().requirements().obligations.contains(&guard));
    assert_eq!(verified.batch().records().len(), 9);
    for case in 0..11 {
        let mut changed = candidate.clone();
        let mut calls = 0;
        match case {
            0 => changed.origins.reverse(),
            1 => changed.origins.first_mut().ok_or("tuple")?.clear(),
            2 => changed.implementation = [3; 32],
            3 => changed.invocation = [3; 32],
            4 => changed.transform.obligation = "other.guard".parse()?,
            5 => changed
                .records
                .first_mut()
                .ok_or("record")?
                .resize(MAX_PAYLOAD_BYTES, 0),
            6 => {
                changed.records.pop();
            },
            7 => *changed.records.first_mut().ok_or("record")? =
                br#"{"fields":{"alert":true,"reading":42},"type":"Report"}"#
                    .to_vec(),
            8 => changed.transform.installation = "lab.other".parse()?,
            9 => {
                let field =
                    changed.transform.fields.first().ok_or("field")?.clone();
                *changed.transform.fields.last_mut().ok_or("field")? = field;
            },
            _ => {},
        }
        let mut ctx = context()?;
        let result = owner.verify(changed, &schema, &mut ctx, |_, _, _| {
            calls += 1;
            case != 10 || calls == 1
        });
        assert!(result.is_err(), "case {case}");
        assert!(ctx.current_label().is_err());
        assert_eq!(
            calls,
            match case {
                0 | 7 => 1,
                10 => 2,
                _ => 0,
            }
        );
    }
    history.flow.purposes = Some(BTreeSet::new());
    let blocked = invocation(&approved, &joined, &history);
    assert!(
        blocked
            .verify(candidate, &schema, &mut context()?, |_, _, _| true)
            .is_err()
    );
    Ok(())
}

#[test]
fn foreign_empty_snapshot_needs_fresh_cut_and_manifest_authority() -> TestResult
{
    let schema = report_schema()?;
    let installed = install(&schema, &[LEFT, RIGHT, JOIN])?;
    let approved = report()?;
    let original = join()?;
    let empty = |contract: &InnerJoin| -> Result<Vec<Contribution>, Box<dyn std::error::Error>> {
        let mut columns = inputs(contract)?;
        for column in &mut columns { column.rows.clear(); column.count = 0; }
        Ok(columns)
    };
    let old = empty(&original)?;
    let prior = original.evaluate(
        &installed,
        &schema,
        &old,
        &mut context()?,
        |_, _, _, _| true,
    )?;
    let mut candidate = proposal(&approved, &prior, &schema)?;
    let mut current = original.clone();
    current.cut = Cut::at(RecordedAt(19));
    let now = empty(&current)?;
    let joined = current.evaluate(
        &installed,
        &schema,
        &now,
        &mut context()?,
        |_, _, _, _| true,
    )?;
    let history = Requirements::default();
    let mut owner = invocation(&approved, &joined, &history);
    owner.invocation = [4; 32];
    assert!(
        owner
            .verify(candidate.clone(), &schema, &mut context()?, |_, _, _| {
                true
            })
            .is_err()
    );
    candidate.invocation = owner.invocation;
    let mut calls = 0;
    let denied = owner.verify(
        candidate.clone(),
        &schema,
        &mut context()?,
        |bound, _, _| {
            calls += 1;
            bound.joined.binding().0.cut == original.cut
        },
    );
    assert!(denied.is_err());
    assert_eq!(calls, 1);
    let fresh =
        owner.verify(candidate, &schema, &mut context()?, |bound, _, _| {
            bound.joined.binding().0.cut == current.cut
        })?;
    assert_eq!(fresh.batch().records().len(), 0);
    Ok(())
}

#[test]
fn foreign_spare_capacity_never_reaches_decisions_or_retained_batch()
-> TestResult {
    let schema = report_schema()?;
    let installed = install(&schema, &[LEFT, RIGHT, JOIN])?;
    let join = join()?;
    let inputs = inputs(&join)?;
    let joined = join.evaluate(
        &installed,
        &schema,
        &inputs,
        &mut context()?,
        |_, _, _, _| true,
    )?;
    let approved = report()?;
    let history = Requirements::default();
    let owner = invocation(&approved, &joined, &history);
    let mut candidate = proposal(&approved, &joined, &schema)?;
    candidate.transform.fields.reserve(64);
    candidate.origins.reserve(512);
    candidate.records.reserve(512);
    candidate
        .records
        .first_mut()
        .ok_or("row")?
        .reserve(MAX_PAYLOAD_BYTES);
    candidate.origins.first_mut().ok_or("row")?.reserve(1024);
    let mut calls = 0;
    let result = owner.verify(
        candidate,
        &schema,
        &mut context()?,
        |_, normalized, _| {
            calls += 1;
            normalized.transform.fields.len() ==
                normalized.transform.fields.capacity() &&
                normalized.origins.len() == normalized.origins.capacity() &&
                normalized.records.len() == normalized.records.capacity() &&
                normalized
                    .origins
                    .iter()
                    .all(|ids| ids.len() == ids.capacity()) &&
                normalized
                    .records
                    .iter()
                    .all(|bytes| bytes.len() == bytes.capacity())
        },
    )?;
    assert_eq!(calls, 2);
    assert_eq!(result.batch().records().len(), 9);
    Ok(())
}
