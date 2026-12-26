//! Exercise the full linked action graph, including implicit triggers.
#![cfg(feature = "archive")]

use galadril_ontology::composition::{Error, Plan};
use galadril_ontology::shapes::Schema;
use galadril_ontology::{Classification, QualifiedName};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const PRODUCER: &str = r#"
    plugin capture version "1.0.0";
    port sensor.raw: i64 version "1.0.0" label Internal requires sensor.read;
    action capture.acquire uses camera at lab for quality label Internal requires camera.use;
    write capture.acquire to sensor.raw as i64 version "1.0.0";
"#;

const CONSUMER: &str = r#"
    plugin review version "2.0.0";
    source sensor.raw: i64 version "1.0.0" label Internal requires sensor.read;
    action review.inspect uses report at lab for quality label Internal requires report.use;
    read review.inspect from sensor.raw as i64 version "1.0.0";
"#;

const PROCESS: &str = r#"
    port sensor.processed: i64 version "1.0.0" label Internal requires data.use;
    write review.inspect to sensor.processed as i64 version "1.0.0";
    action capture.save uses record at lab for quality label Internal requires record.use;
    read capture.save from sensor.processed as i64 version "1.0.0";
"#;

fn complete() -> String {
    format!("{PRODUCER}{}{PROCESS}", CONSUMER.replace(
        r#"source sensor.raw: i64 version "1.0.0" label Internal requires sensor.read;"#, ""))
}

#[test]
fn mutual_plugins_need_not_form_an_operational_cycle() -> TestResult {
    let capture = Plan::compile(PRODUCER, None)?;
    let review = Plan::compile(
        &format!("{CONSUMER}{PROCESS} plugin capture version \"1.0.0\";"),
        None,
    )?;
    let linked = Plan::link(&[&capture, &review], None)?;
    let expected = ["capture.acquire", "review.inspect", "capture.save"];
    assert_eq!(
        linked
            .order()
            .iter()
            .map(QualifiedName::as_str)
            .collect::<Vec<_>>(),
        expected
    );
    let save = linked
        .actions()
        .get(&"capture.save".parse()?)
        .ok_or("missing action")?;
    assert_eq!(save.flow.classification, Classification::Internal);
    assert_eq!(save.obligations.len(), 5);
    assert_eq!(save.ancestors.len(), 2);
    assert_eq!(save.obligation.as_str(), "record.use");
    assert!(save.ancestors.contains(&"capture.acquire".parse()?));
    assert!(save.obligations.contains(&"camera.use".parse()?));
    assert_eq!(
        linked.canonical_bytes()?,
        Plan::compile(&complete(), None)?.canonical_bytes()?
    );
    assert_eq!(
        linked.canonical_bytes()?,
        Plan::link(&[&review, &capture], None)?.canonical_bytes()?
    );
    assert_eq!(linked.ports().len(), 2);
    assert_eq!(linked.plugins().len(), 2);
    assert!(linked.bridges().is_empty());
    assert!(linked.pipelines().is_empty());
    Ok(())
}

#[test]
fn a_link_can_close_an_implicit_cycle_across_valid_inputs() -> TestResult {
    let left = format!("{PRODUCER}
        source data.feedback: i64 version \"1.0.0\" label Internal requires data.use;
        read capture.acquire from data.feedback as i64 version \"1.0.0\";");
    let right = format!("{CONSUMER}
        port data.feedback: i64 version \"1.0.0\" label Internal requires data.use;
        write review.inspect to data.feedback as i64 version \"1.0.0\";");
    let p = Plan::compile(&left, None)?;
    let q = Plan::compile(&right, None)?;
    assert_eq!(Plan::link(&[&p, &q], None).err(), Some(Error::Cycle));
    assert!(Plan::link(&[&p, &p], None).is_err());
    assert!(Plan::link(&[], None).is_err());
    let wrong =
        Plan::compile(&CONSUMER.replace("sensor.read", "other.read"), None)?;
    assert!(Plan::link(&[&p, &wrong], None).is_err());
    Ok(())
}

#[test]
fn triggers_and_effects_are_checked_even_without_a_data_binding() -> TestResult
{
    let action = format!(
        "{PRODUCER} action capture.signal uses alarm at lab for quality label Restricted requires alert.send; \
        source data.signal: bool version \"1.0.0\" label Public requires alarm.read; \
        read capture.signal from data.signal as bool version \"1.0.0\";"
    );
    let path = "pipeline notify = capture.signal -> capture.acquire;";
    let program = format!("{action}{path}");
    assert_eq!(Plan::compile(&program, None).err(), Some(Error::Flow));
    let safe =
        Plan::compile(&program.replace("Restricted", "Internal"), None)?;
    assert_eq!(safe.pipelines().len(), 1);
    let acquire = safe
        .actions()
        .get(&"capture.acquire".parse()?)
        .ok_or("missing")?;
    assert!(acquire.obligations.contains(&"alarm.read".parse()?));
    assert_eq!(
        Plan::compile(
            &format!(
                "{} pipeline loopback = capture.save -> capture.acquire;",
                complete()
            ),
            None
        )
        .err(),
        Some(Error::Cycle)
    );
    let conflict = format!("{PRODUCER} action capture.other uses camera at lab for quality label Public requires camera.use;
       write capture.other to sensor.raw as i64 version \"1.0.0\";");
    assert_eq!(Plan::compile(&conflict, None).err(), Some(Error::Conflict));
    Ok(())
}

#[test]
fn reject_ambiguous_stale_or_unauthorized_wiring() {
    for source in [
        "".to_owned(),
        PRODUCER.replace("plugin capture", "plugin unknown"),
        PRODUCER.replace("port sensor", "source sensor"),
        PRODUCER.replace("sensor.raw as", "sensor.unknown as"),
        PRODUCER.replace("as i64", "as Unknown"),
        PRODUCER.replace("as i64", "as bool"),
        PRODUCER
            .replace("as i64 version \"1.0.0\"", "as i64 version \"2.0.0\""),
        PRODUCER.replace("version \"1.0.0\"", "version \"^1\""),
        PRODUCER.replace("camera.use", "camera.use compartment secret"),
        PRODUCER.replace("sensor.read", "sensor.read destination vault"),
        PRODUCER.replace("sensor.read", "sensor.read purpose marketing"),
        PRODUCER.replace(
            "sensor.read",
            "sensor.read purpose quality purpose quality",
        ),
        PRODUCER.replace("sensor.read", "sensor.read attribute unknown"),
        PRODUCER.replace("label Internal", "label None"),
        PRODUCER.replace("write", "emit"),
        PRODUCER.replace(";", ""),
        PRODUCER.replace(";", ";;"),
        format!("{PRODUCER}{PRODUCER}"),
        format!("{PRODUCER} /*"),
        format!(
            "{PRODUCER} pipeline bad = capture.acquire -> unknown.action;"
        ),
        "x".repeat(65537),
    ] {
        assert!(Plan::compile(&source, None).is_err(), "{source}");
    }
}

#[test]
fn typed_substitution_and_explicit_transformation_preserve_requirements()
-> TestResult {
    let types = r#"module sensor.data version "1.0.0";
        refine Percent = i64[0..100] @label(Internal) @requires(sensor.narrow);
        interface Reading { value: Percent; }
        record Sample implements Reading { value: Percent; }"#;
    let schema = Schema::compile(types)?;
    let source = CONSUMER
        .replace(": i64", ": Sample")
        .replace("as i64", "as Reading");
    let program = format!("{source}
        port rendered: Percent version \"1.0.0\" label Internal requires report.publish;
        write review.inspect to rendered as Percent version \"1.0.0\";");
    assert!(Plan::compile(&program, Some(&schema)).is_err());
    let declared = format!("{program}
        bridge project version \"1.0.0\" from Reading to Percent requires data.convert;
        transform review.inspect via project version \"1.0.0\";");
    let plan = Plan::compile(&declared, Some(&schema))?;
    let step = plan
        .actions()
        .get(&"review.inspect".parse()?)
        .ok_or("missing")?;
    assert!(step.obligations.contains(&"data.convert".parse()?));
    assert!(step.obligations.contains(&"sensor.narrow".parse()?));
    assert_eq!(plan.bridges().len(), 1);
    for invalid in [
        declared.replace(
            "via project version \"1.0.0\"",
            "via project version \"2.0.0\"",
        ),
        declared.replace("from Reading", "from Percent"),
        declared.replace("to Percent", "to Sample"),
        declared.replace("label Internal", "label Public"),
        declared
            .replace(": Sample", ": Reading")
            .replace("as Reading", "as Sample"),
    ] {
        assert!(Plan::compile(&invalid, Some(&schema)).is_err());
    }
    let bytes = plan.canonical_bytes()?;
    let other = Schema::compile(&types.replace("1.0.0", "2.0.0"))?;
    assert!(Plan::from_bytes(&bytes, Some(&other)).is_err());
    assert!(Plan::from_bytes(&bytes, None).is_err());
    assert!(Plan::link(&[&plan], Some(&other)).is_err());
    assert_eq!(
        Plan::from_bytes(&bytes, Some(&schema))?.canonical_bytes()?,
        bytes
    );
    Ok(())
}

#[test]
fn canonical_schedule_rejects_malleability_and_corruption() -> TestResult {
    let bytes = Plan::compile(PRODUCER, None)?.canonical_bytes()?;
    let shuffled = PRODUCER.lines().rev().collect::<Vec<_>>().join("\n");
    let whitespace = format!(
        "// preserved semantics\n /* ok */ {}",
        shuffled.replace(':', " : ")
    );
    assert_eq!(Plan::compile(&whitespace, None)?.canonical_bytes()?, bytes);
    for n in 0..bytes.len() {
        assert!(
            Plan::from_bytes(bytes.get(..n).ok_or("range")?, None).is_err()
        );
    }
    let mut broken = bytes.clone();
    *broken.last_mut().ok_or("empty")? ^= 1;
    assert!(Plan::from_bytes(&broken, None).is_err());
    let mut trailing = bytes;
    trailing.push(0);
    assert!(Plan::from_bytes(&trailing, None).is_err());
    Ok(())
}

#[test]
fn every_three_action_graph_agrees_with_a_permutation_oracle() -> TestResult {
    let actions = ["p.a", "p.b", "p.c"];
    let mut base = String::from(
        r#"plugin p version "1.0.0"; source r: bool version "1.0.0" label Public requires r.use;"#,
    );
    for name in actions {
        base.push_str(&format!("action {name} uses run at lab for quality label Public requires x.run; read {name} from r as bool version \"1.0.0\";"));
    }
    for mask in 0..512_u16 {
        let mut source = base.clone();
        let mut edges = Vec::new();
        for (i, (a, b)) in actions
            .into_iter()
            .flat_map(|x| actions.into_iter().map(move |y| (x, y)))
            .enumerate()
        {
            if mask & (1 << i) != 0 {
                edges.push((a, b));
                source.push_str(&format!("pipeline edge{i} = {a} -> {b};"));
            }
        }
        let expected = actions.iter().any(|a| {
            actions.iter().any(|b| {
                actions.iter().any(|c| {
                    let order = [*a, *b, *c];
                    a != b &&
                        b != c &&
                        a != c &&
                        edges.iter().all(|(x, y)| {
                            order.iter().position(|v| v == x) <
                                order.iter().position(|v| v == y)
                        })
                })
            })
        });
        assert_eq!(
            Plan::compile(&source, None).is_ok(),
            expected,
            "mask {mask}"
        );
    }
    Ok(())
}

#[test]
fn live_checks_include_actual_control_and_are_never_cached() -> TestResult {
    use galadril_ontology::authorization::{Clearance, Computation, Flow};
    let plan = Plan::compile(&complete(), None)?;
    let action = "review.inspect".parse()?;
    let mut context = Computation::from_inputs(
        Clearance::new(Classification::Restricted),
        Flow::new(Classification::Public),
    )?;
    plan.check_action(&action, &mut context, |_, _, step| {
        step.obligations
            .iter()
            .any(|name| name.as_str() == "camera.use")
    })?;
    assert_eq!(
        context.current_label()?.classification,
        Classification::Internal
    );
    assert!(
        plan.check_action(&action, &mut context, |_, _, _| false)
            .is_err()
    );
    assert!(context.current_label().is_err());
    assert!(
        plan.check_action(&action, &mut context, |_, _, _| true)
            .is_err()
    );
    let mut other = Computation::from_inputs(
        Clearance::new(Classification::Restricted),
        Flow::new(Classification::Confidential),
    )?;
    let mut invoked = false;
    assert!(
        plan.check_action(&action, &mut other, |_, _, _| {
            invoked = true;
            true
        })
        .is_err()
    );
    assert!(!invoked);
    assert!(other.current_label().is_err());
    Ok(())
}

#[test]
fn normalized_restrictions_and_wire_layout_are_stable() -> TestResult {
    let source = PRODUCER
        .replace("sensor.read", "sensor.read purpose quality destination lab");
    let other = PRODUCER
        .replace("sensor.read", "sensor.read destination lab purpose quality");
    let plan = Plan::compile(&source, None)?;
    let bytes = plan.canonical_bytes()?;
    assert_eq!(bytes, Plan::compile(&other, None)?.canonical_bytes()?);
    let canonical = concat!(
        "action capture.acquire uses camera at lab for quality label Internal requires camera.use;\n",
        "plugin capture version \"1.0.0\";\n",
        "port sensor.raw : i64 version \"1.0.0\" label Internal requires sensor.read destination lab purpose quality;\n",
        "write capture.acquire to sensor.raw as i64 version \"1.0.0\";\n",
    );
    let mut fixture = b"GOLM\x01".to_vec();
    fixture.extend_from_slice(&u32::try_from(canonical.len())?.to_be_bytes());
    fixture.extend_from_slice(canonical.as_bytes());
    fixture.extend_from_slice(b"\0capture.acquire\0");
    assert_eq!(bytes, fixture);
    assert_eq!(plan, Plan::from_bytes(&fixture, None)?);
    assert_eq!(plan.schema_digest(), None);
    Ok(())
}
