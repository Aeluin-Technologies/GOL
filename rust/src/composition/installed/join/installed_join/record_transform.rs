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
