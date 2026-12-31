//! Scientific composition admission and certificate regressions.
#![cfg(feature = "archive")]
use galadril_ontology::composition::Error;
use galadril_ontology::scientific::Compilation;

#[test]
fn self_reference_needs_explicit_solver() {
    let source = br#"{"format":"gol.science.v1","plugins":[{"id":"a","version":"1.0.0","sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}],"symbols":[{"id":"a.x","role":"endogenous","unit":"scalar","frequency":"annual"}],"actions":[{"id":"a.solve","kind":"structure","equations":[{"output":"a.x","expression":[{"ref":"a.x"}]}]}]}"#;
    assert!(matches!(Compilation::compile(source), Err(Error::Cycle)));
}

use galadril_ontology::scientific::{Review, RevisionWindow};
use serde_json::{Value, json};

type Test = Result<(), Box<dyn std::error::Error>>;

fn compile(source: &Value) -> Result<Compilation, Error> {
    Compilation::compile(
        &serde_json::to_vec(source).map_err(|_| Error::Encoding)?,
    )
}

fn symbol(id: &str, external: bool) -> Value {
    json!({"id":id,"role":"endogenous","unit":"scalar","frequency":"annual","external":external})
}

fn action(id: &str, output: &str, expression: &Value) -> Value {
    json!({"id":id,"kind":"structure","equations":[{"output":output,"expression":expression}]})
}

fn recipe(symbols: &[Value], actions: &[Value]) -> Value {
    json!({"format":"gol.science.v1","plugins":(["a","b"].map(|id|json!({"id":id,"version":"1.0.0","sha256":"a".repeat(64)}))),"symbols":symbols,"actions":actions})
}

#[test]
fn reciprocal_plugins_are_not_reciprocal_effects() -> Test {
    let a = action("a.make", "a.x", &json!([{"value":1}]));
    let b = action("b.forecast", "b.y", &json!([{"ref":"a.x"}]));
    let c = action("b.price", "b.p", &json!([{"value":2}]));
    let d = action("a.adjust", "a.z", &json!([{"ref":"b.p"}]));
    let symbols = ["a.x", "b.y", "b.p", "a.z"].map(|id| symbol(id, false));
    let first = compile(&recipe(
        &symbols,
        &[a.clone(), b.clone(), c.clone(), d.clone()],
    ))?;
    let reverse = compile(&recipe(&symbols, &[d, c, b, a]))?;
    assert_eq!(first.fingerprint(), reverse.fingerprint());
    assert_eq!(
        Compilation::compile(first.recipe())?.fingerprint(),
        first.fingerprint()
    );
    assert_eq!(first.dependents("b").ok_or("missing impact")?.len(), 3);
    assert_eq!(first.plan().order().len(), 4);
    Ok(())
}

#[test]
fn linking_rechecks_the_complete_union() -> Test {
    let a = action("a.make", "a.x", &json!([{"ref":"b.y"}]));
    let b = action("b.make", "b.y", &json!([{"ref":"a.x"}]));
    let left = symbol("a.x", false);
    let right = symbol("b.y", false);
    compile(&recipe(
        &[left.clone(), symbol("b.y", true)],
        std::slice::from_ref(&a),
    ))?;
    compile(&recipe(
        &[right.clone(), symbol("a.x", true)],
        std::slice::from_ref(&b),
    ))?;
    assert_eq!(
        compile(&recipe(&[left, right], &[a, b])).err(),
        Some(Error::Cycle)
    );
    Ok(())
}

fn extension(mode: &str, formula: &Value) -> Value {
    let host = action("a.base", "a.x", &json!([{"value":2}]));
    let mut guest = action("b.change", "a.x", formula);
    if let Some(m) = guest.as_object_mut() {
        m.insert("point".into(), json!("a.slot"));
    }
    let mut document = recipe(
        &[symbol("a.x", false), symbol("a.y", false)],
        &[
            host,
            action("a.final", "a.y", &json!([{"ref":"a.x"}])),
            guest,
        ],
    );
    if let Some(fields) = document.as_object_mut() {
        fields.insert("points".into(),json!([{"id":"a.slot","mode":mode,"target":"a.x","allowed":["b"]}]));
    }
    document
}

#[test]
fn substitution_rechecks_dependencies_and_unique_grants() -> Test {
    let valid = extension("replacement", &json!([{"value":3}]));
    let compiled = compile(&valid)?;
    assert_eq!(compiled.dependents("b").ok_or("missing impact")?.len(), 2);
    assert_eq!(
        compile(&extension("replacement", &json!([{"ref":"a.y"}]))).err(),
        Some(Error::Cycle)
    );
    let mut conflict = valid.clone();
    conflict.pointer_mut("/actions").and_then(Value::as_array_mut).ok_or("actions")?.push(
        json!({"id":"b.second","kind":"structure","point":"a.slot","equations":[{"output":"a.x","expression":[{"value":8}]}]})
    );
    assert_eq!(compile(&conflict).err(), Some(Error::Conflict));
    let mut denied = valid;
    *denied.pointer_mut("/points/0/allowed").ok_or("slot")? = json!(["a"]);
    assert_eq!(compile(&denied).err(), Some(Error::Conflict));
    Ok(())
}

#[test]
fn lag_is_distinct_from_an_ordinary_read() -> Test {
    let mut source = recipe(
        &[symbol("a.x", false)],
        &[action("a.make", "a.x", &json!([{"ref":"a.x","shift":-1}]))],
    );
    assert_eq!(compile(&source).err(), Some(Error::Contract));
    let fields = source.as_object_mut().ok_or("source")?;
    fields.insert("history".into(), json!("f".repeat(64)));
    let lagged = compile(&source)?;
    assert_eq!(lagged.plan().ports().len(), 2);
    source
        .pointer_mut("/actions/0")
        .and_then(Value::as_object_mut)
        .ok_or("action")?
        .insert("reads".into(), json!(["a.x"]));
    assert_eq!(compile(&source).err(), Some(Error::Cycle));
    Ok(())
}

#[test]
fn publication_is_separate_from_admission() -> Test {
    let first = compile(&extension("replacement", &json!([{"value":1}])))?;
    let second = compile(&extension("replacement", &json!([{"value":2}])))?;
    let mut window = RevisionWindow::new(&first, 2, 2, 2);
    assert!(window.propose(&second, 1, 1, false));
    assert!(!window.propose(&first, 2, 1, false));
    let mut review = Review {
        base: 7,
        qualified: Some(second.fingerprint()),
        approved: None,
    };
    assert_eq!(review.next_generation(7, &second), None);
    review.approved = review.qualified;
    assert_eq!(review.next_generation(7, &first), None);
    assert_eq!(review.next_generation(8, &second), None);
    assert_eq!(review.next_generation(7, &second), Some(8));
    Ok(())
}

#[test]
fn decimal_replay_preserves_calibration_bits() -> Test {
    for denominator in 3..128 {
        let value = 1.0 / f64::from(denominator);
        let source = recipe(
            &[symbol("a.x", false)],
            &[action("a.set", "a.x", &json!([{"value":value}]))],
        );
        let result = compile(&source)?;
        let replay: Value = serde_json::from_slice(result.recipe())?;
        let stored = replay
            .pointer("/actions/0/equations/0/expression/0/value")
            .and_then(Value::as_f64)
            .ok_or("calibration")?;
        assert_eq!(stored.to_bits(), value.to_bits());
    }
    Ok(())
}

#[test]
fn rejects_unsafe_or_untyped_reads() -> Test {
    let source = recipe(
        &[symbol("a.x", true), symbol("b.y", false)],
        &[action("b.make", "b.y", &json!([{"ref":"a.x"}]))],
    );
    let mut downgrade = source.clone();
    downgrade
        .pointer_mut("/symbols/1")
        .and_then(Value::as_object_mut)
        .ok_or("symbol")?
        .insert("label".into(), json!("Public"));
    assert_eq!(compile(&downgrade).err(), Some(Error::Flow));
    for (path, bad) in [
        ("/symbols/0/unit", json!("currency")),
        ("/symbols/0/frequency", json!("daily")),
        (
            "/actions/0/equations/0/expression",
            json!([{"ref":"a.x","shift":1}]),
        ),
        ("/actions/0/equations/0/expression", json!([{"op":"div"}])),
        ("/plugins/0/sha256", json!("bad")),
    ] {
        let mut malformed = source.clone();
        *malformed.pointer_mut(path).ok_or("path")? = bad;
        assert_eq!(compile(&malformed).err(), Some(Error::Contract));
    }
    Ok(())
}

#[test]
fn point_modes_have_distinct_effects() -> Test {
    for mode in ["additive", "ordered", "ensemble"] {
        let mut source = extension(mode, &json!([{"value":3}]));
        source
            .get_mut("symbols")
            .and_then(Value::as_array_mut)
            .ok_or("symbols")?
            .push(symbol("b.delta", false));
        *source
            .pointer_mut("/actions/2/equations/0/output")
            .ok_or("guest")? = json!("b.delta");
        if mode == "ordered" {
            assert_eq!(compile(&source).err(), Some(Error::Contract));
            source
                .pointer_mut("/actions/2")
                .and_then(Value::as_object_mut)
                .ok_or("guest")?
                .insert("priority".into(), json!(1));
        }
        let compiled = compile(&source)?;
        let effective = serde_json::to_value(compiled.effective())?;
        let expression = effective
            .pointer("/actions/0/equations/0/expression")
            .and_then(Value::as_array)
            .ok_or("expression")?;
        assert_eq!(expression.len(), if mode == "additive" { 3 } else { 1 });
        assert_eq!(compiled.dependents("b").ok_or("impact")?.len(), 3);
        assert_eq!(compiled.plugins().count(), 2);
    }
    Ok(())
}

#[test]
fn simultaneous_references_do_not_suppress_explicit_effects() -> Test {
    let mut source = extension(
        "coupled",
        &json!([{"ref":"a.x"},{"value":0.5},{"op":"mul"}]),
    );
    assert_eq!(compile(&source).err(), Some(Error::Contract));
    source
        .pointer_mut("/actions/0")
        .and_then(Value::as_object_mut)
        .ok_or("host")?
        .insert("solver".into(), json!("a.linear"));
    let approved = compile(&source)?;
    assert_eq!(
        approved.plan().order().first().ok_or("first")?.as_str(),
        "b.change"
    );
    source
        .pointer_mut("/actions/0")
        .and_then(Value::as_object_mut)
        .ok_or("host")?
        .insert("reads".into(), json!(["a.x"]));
    assert_eq!(compile(&source).err(), Some(Error::Cycle));
    Ok(())
}

#[test]
fn versioned_fixture_has_a_stable_certificate() -> Test {
    let source = include_bytes!("fixtures/scientific.json");
    let compiled = Compilation::compile(source)?;
    assert_eq!(
        compiled.fingerprint(),
        "d962bd1f2ac593b46c46cca343ac42e0444a47d9b994ae5364f30e741f2ef004"
    );
    Ok(())
}

#[test]
fn independent_points_do_not_depend_on_lexical_names() -> Test {
    for name in ["a.early", "a.zzz"] {
        let input = json!({
            "format":"gol.science.v1",
            "plugins": [{"id":"a","version":"1.0.0","sha256":"a".repeat(64)},{"id":"b","version":"1.0.0","sha256":"b".repeat(64)}],
            "symbols":[symbol("a.x",false),symbol("a.y",false),symbol("b.z",false)],
            "points":[
                {"id":name,"mode":"ordered","allowed":["b"],"target":"a.x"},
                {"id":"a.switch","mode":"replacement","allowed":["b"],"target":"a.y"}
            ],
            "actions":[
                {"id":"a.base","kind":"structure","equations":[
                    {"output":"a.x","expression":[{"value":1}]},
                    {"output":"a.y","expression":[{"value":2}]}
                ]},
                {"id":"b.member","kind":"structure","point":name,"priority":1,"equations":[{"output":"b.z","expression":[{"value":3}]}]},
                {"id":"b.replace","kind":"structure","point":"a.switch","equations":[{"output":"a.y","expression":[{"value":4}]}]}
            ]
        });
        assert_eq!(compile(&input)?.plan().order().len(), 3);
    }
    Ok(())
}

#[test]
fn independent_guard_sites_cannot_collapse() -> Test {
    let source = recipe(
        &[symbol("a.x", false)],
        &[action("a.x", "a.x", &json!([{"value":1}]))],
    );
    assert_eq!(compile(&source).err(), Some(Error::Conflict));
    let mut slot = extension("replacement", &json!([{"value":1}]));
    *slot.pointer_mut("/points/0/id").ok_or("point")? = json!("a.x");
    *slot.pointer_mut("/actions/2/point").ok_or("action")? = json!("a.x");
    assert_eq!(compile(&slot).err(), Some(Error::Conflict));
    Ok(())
}

#[test]
fn literal_tokens_require_an_unambiguous_json_number() -> Test {
    let source = include_str!("fixtures/scientific.json");
    let literal = r#"{"value":0.8}"#;
    let valid = Compilation::compile(source.as_bytes())?;
    for malformed in [
        r#"{"value":null}"#,
        r#"{"value":"0.8"}"#,
        r#"{"value":0.8,"shift":0}"#,
        r#"{"value":0.8,"ref":null}"#,
        r#"{"value":0.8,"op":"add"}"#,
        r#"{"value":0.8,"value":0.8}"#,
        r#"{"ref":"model.e","shift":null}"#,
        r#"{"ref":"model.e","ref":"model.e"}"#,
        r#"{"value":{"$serde_json::private::Number":"0.8"}}"#,
        r#"[0.8]"#,
        r#"{"value":1e9999}"#,
    ] {
        let input = source.replace(literal, malformed);
        assert!(
            Compilation::compile(input.as_bytes()).is_err(),
            "{malformed}"
        );
    }
    let invalid_op =
        source.replace(r#"{"op":"mul"}"#, r#"{"op":{"mul":null}}"#);
    assert!(Compilation::compile(invalid_op.as_bytes()).is_err());
    let equivalent = source.replace(literal, r#"{"value":8e-1}"#);
    assert_eq!(
        Compilation::compile(equivalent.as_bytes())?.fingerprint(),
        valid.fingerprint()
    );
    Ok(())
}
