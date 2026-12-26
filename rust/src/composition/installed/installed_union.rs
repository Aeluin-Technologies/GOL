//! Installed routes can close cycles across individually valid contracts.

use super::{Error, InstalledPlan, Plan, QualifiedName, Route};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const CAPTURE: &str = r#"
    plugin capture version "1.0.0";
    port sensor.raw: i64 version "1.0.0" label Internal requires sensor.read;
    action capture.acquire uses camera at lab for quality label Internal requires camera.use;
    write capture.acquire to sensor.raw as i64 version "1.0.0";
"#;

const REVIEW: &str = r#"
    plugin capture version "1.0.0";
    plugin review version "2.0.0";
    source sensor.raw: i64 version "1.0.0" label Internal requires sensor.read;
    action review.inspect uses report at lab for quality label Internal requires report.use;
    read review.inspect from sensor.raw as i64 version "1.0.0";
    port sensor.result: i64 version "1.0.0" label Internal requires result.read;
    write review.inspect to sensor.result as i64 version "1.0.0";
    action capture.save uses record at lab for quality label Internal requires record.use;
    read capture.save from sensor.result as i64 version "1.0.0";
"#;

#[test]
fn bound_event_closes_union_only_after_link() -> TestResult {
    let capture = Plan::compile(CAPTURE, None)?;
    let review = Plan::compile(REVIEW, None)?;
    let linked = Plan::link(&[&capture, &review], None)?;
    assert_eq!(Plan::from_bytes(&linked.canonical_bytes()?, None)?, linked);
    let routes = callback("capture.save", "capture.acquire", "bus.done")?;
    assert_eq!(
        InstalledPlan::link(&[&capture, &review], None, &routes).err(),
        Some(Error::Cycle)
    );
    Ok(())
}

fn name(key: &str) -> Result<QualifiedName, Error> {
    key.parse().map_err(|_| Error::Syntax)
}

fn row(key: &str) -> Result<Route, Error> {
    Ok(Route::Action {
        installation: name("lab.first")?,
        action: name(key)?,
        emits: vec![],
        subscribes: vec![],
        dispatches: vec![],
    })
}

fn base() -> Result<Vec<Route>, Error> {
    Ok(vec![
        Route::Port(name("sensor.raw")?, name("store.raw")?),
        Route::Port(name("sensor.result")?, name("store.result")?),
        row("capture.acquire")?,
        row("review.inspect")?,
        row("capture.save")?,
    ])
}

fn callback(from: &str, to: &str, channel: &str) -> Result<Vec<Route>, Error> {
    let mut routes = base()?;
    routes.push(Route::Event(name("events.saved")?, name("bus.done")?));
    routes.push(Route::Event(name("events.retry")?, name(channel)?));
    for route in &mut routes {
        if let Route::Action {
            action,
            emits,
            subscribes,
            ..
        } = route
        {
            if action.as_str() == from {
                emits.push(name("events.saved")?);
            }
            if action.as_str() == to {
                subscribes.push(name("events.retry")?);
            }
        }
    }
    Ok(routes)
}

#[test]
fn mutual_plugins_keep_v1_bytes_and_require_exact_replay() -> TestResult {
    let capture = Plan::compile(CAPTURE, None)?;
    let review = Plan::compile(REVIEW, None)?;
    let plans = [&capture, &review];
    let contract = Plan::link(&plans, None)?;
    let bytes = contract.canonical_bytes()?;
    let mut routes = callback("capture.acquire", "capture.save", "bus.done")?;
    let installed = InstalledPlan::link(&plans, None, &routes)?;
    routes.reverse();
    installed.verify(&[&review, &capture], None, &routes)?;
    assert_eq!(installed.order(), contract.order());
    assert_eq!(installed.contract.canonical_bytes()?, bytes);
    assert_eq!(installed.edges.len(), 3);
    let mut forged = installed.clone();
    let save = name("capture.save")?;
    let acquire = name("capture.acquire")?;
    forged
        .edges
        .retain(|edge| edge.source != acquire || edge.target != save);
    let step = forged.actions.get_mut(&save).ok_or(Error::Binding)?;
    assert!(step.predecessors.remove(&acquire));
    super::analysis::check_order(forged.actions(), forged.order())?;
    assert_eq!(forged.verify(&plans, None, &routes), Err(Error::Encoding));
    let stale = callback("capture.acquire", "capture.save", "bus.other")?;
    assert_eq!(installed.verify(&plans, None, &stale), Err(Error::Encoding));
    let cycle = callback("capture.save", "capture.acquire", "bus.done")?;
    assert_eq!(installed.verify(&plans, None, &cycle), Err(Error::Cycle));
    Ok(())
}

#[test]
fn physical_aliases_require_identical_guards_and_unique_writers() -> TestResult
{
    let capture = Plan::compile(CAPTURE, None)?;
    let imported = REVIEW.replace("sensor.raw", "sensor.import");
    let review = Plan::compile(&imported, None)?;
    let mut routes = base()?;
    routes.push(Route::Port(name("sensor.import")?, name("store.raw")?));
    let installed = InstalledPlan::link(&[&capture, &review], None, &routes)?;
    let save = installed
        .actions()
        .get(&name("capture.save")?)
        .ok_or(Error::Binding)?;
    assert!(save.ancestors.contains(&name("capture.acquire")?));
    assert!(save.obligations.contains(&name("camera.use")?));
    let changed =
        Plan::compile(&imported.replace("sensor.read", "other.read"), None)?;
    assert_eq!(
        InstalledPlan::link(&[&capture, &changed], None, &routes).err(),
        Some(Error::Contract)
    );
    let same =
        Plan::compile(&imported.replace("result.read", "sensor.read"), None)?;
    for route in &mut routes {
        if let Route::Port(_, object) = route {
            *object = name("store.raw")?;
        }
    }
    assert_eq!(
        InstalledPlan::link(&[&capture, &same], None, &routes).err(),
        Some(Error::Conflict)
    );
    Ok(())
}

fn independent(label: &str) -> Result<Plan, Error> {
    Plan::compile(
        &format!(
            r#"{CAPTURE}
        source sensor.alert: bool version "1.0.0" label Public requires alarm.read;
        action capture.signal uses alarm at lab for quality label {label} requires alert.send;
        read capture.signal from sensor.alert as bool version "1.0.0";
    "#
        ),
        None,
    )
}

fn signal() -> Result<Vec<Route>, Error> {
    Ok(vec![
        Route::Port(name("sensor.raw")?, name("store.raw")?),
        Route::Port(name("sensor.alert")?, name("store.alert")?),
        row("capture.acquire")?,
        row("capture.signal")?,
    ])
}

#[test]
fn replay_checks_exact_vertices_and_least_ready_choice() -> TestResult {
    let plan = independent("Internal")?;
    let routes = signal()?;
    let installed = InstalledPlan::link(&[&plan], None, &routes)?;
    let mut forged = installed.clone();
    forged.order.reverse();
    super::analysis::check_order(forged.actions(), forged.order())?;
    assert_eq!(forged.verify(&[&plan], None, &routes), Err(Error::Encoding));
    forged.order.pop();
    forged.actions.remove(&name("capture.acquire")?);
    assert_eq!(forged.verify(&[&plan], None, &routes), Err(Error::Cycle));
    let mut duplicate = installed;
    duplicate.order.fill(name("capture.acquire")?);
    assert_eq!(duplicate.verify(&[&plan], None, &routes), Err(Error::Cycle));
    Ok(())
}

#[test]
fn dispatch_reorders_and_carries_all_control_requirements() -> TestResult {
    let mut routes = signal()?;
    let Some(Route::Action { dispatches, .. }) = routes.last_mut() else {
        return Err(Error::Binding.into());
    };
    dispatches.push(name("capture.acquire")?);
    let plan = independent("Internal")?;
    let mut installed = InstalledPlan::link(&[&plan], None, &routes)?;
    assert_eq!(installed.order().first(), Some(&name("capture.signal")?));
    let acquire = installed
        .actions
        .get_mut(&name("capture.acquire")?)
        .ok_or(Error::Binding)?;
    assert!(acquire.obligations.contains(&name("alarm.read")?));
    assert!(acquire.obligations.remove(&name("alert.send")?));
    assert_eq!(
        installed.verify(&[&plan], None, &routes),
        Err(Error::Encoding)
    );
    let restricted = independent("Restricted")?;
    assert_eq!(
        InstalledPlan::link(&[&restricted], None, &routes).err(),
        Some(Error::Flow)
    );
    Ok(())
}

#[test]
fn route_roster_rejects_missing_duplicate_and_unresolved_members() -> TestResult
{
    let capture = Plan::compile(CAPTURE, None)?;
    let review = Plan::compile(REVIEW, None)?;
    let plans = [&capture, &review];
    let routes = callback("capture.save", "capture.acquire", "bus.other")?;
    InstalledPlan::link(&plans, None, &routes)?;
    for (index, route) in routes.iter().enumerate() {
        let mut missing = routes.clone();
        missing.remove(index);
        assert!(InstalledPlan::link(&plans, None, &missing).is_err());
        let mut repeated = routes.clone();
        repeated.push(route.clone());
        assert_eq!(
            InstalledPlan::link(&plans, None, &repeated).err(),
            Some(Error::Syntax)
        );
    }
    let mut invalid = base()?;
    let Some(Route::Action { dispatches, .. }) = invalid.last_mut() else {
        return Err(Error::Binding.into());
    };
    dispatches.push(name("missing.site")?);
    assert_eq!(
        InstalledPlan::link(&plans, None, &invalid).err(),
        Some(Error::Binding)
    );
    Ok(())
}

#[test]
fn every_callback_on_the_three_action_chain_matches_the_rank_oracle()
-> TestResult {
    let capture = Plan::compile(CAPTURE, None)?;
    let review = Plan::compile(REVIEW, None)?;
    let plans = [&capture, &review];
    let contract = Plan::link(&plans, None)?;
    for (source, from) in contract.order().iter().enumerate() {
        for (target, to) in contract.order().iter().enumerate() {
            for channel in ["bus.done", "bus.other"] {
                let routes = callback(from.as_str(), to.as_str(), channel)?;
                let checked = InstalledPlan::link(&plans, None, &routes);
                if source >= target && channel == "bus.done" {
                    assert_eq!(checked.err(), Some(Error::Cycle));
                } else {
                    let installed = checked?;
                    assert_eq!(installed.order(), contract.order());
                    assert_eq!(
                        installed.edges.len(),
                        if channel == "bus.done" { 3 } else { 2 }
                    );
                    installed.verify(&plans, None, &routes)?;
                }
            }
        }
    }
    Ok(())
}

#[test]
fn expand_all_reasons_before_deduplicating_predecessors() -> TestResult {
    let capture = Plan::compile(CAPTURE, None)?;
    let review = Plan::compile(
        &format!(
            "{REVIEW} pipeline publish = review.inspect -> capture.save;"
        ),
        None,
    )?;
    let mut routes = callback("review.inspect", "capture.save", "bus.done")?;
    for route in &mut routes {
        if let Route::Action {
            action, dispatches, ..
        } = route &&
            action.as_str() == "review.inspect"
        {
            dispatches.push(name("capture.save")?);
        }
    }
    let mut installed =
        InstalledPlan::link(&[&capture, &review], None, &routes)?;
    let save = installed
        .actions()
        .get(&name("capture.save")?)
        .ok_or(Error::Binding)?;
    assert_eq!(save.predecessors.len(), 1);
    assert_eq!(installed.edges.len(), 5);
    installed.edges.pop_last().ok_or(Error::Binding)?;
    assert_eq!(
        installed.verify(&[&capture, &review], None, &routes),
        Err(Error::Encoding)
    );
    Ok(())
}

#[test]
fn bound_alias_fanout_before_collapsing_parallel_edges() -> TestResult {
    let plan = independent("Internal")?;
    let mut routes = signal()?;
    let channel = name("bus.done")?;
    let mut aliases = Vec::new();
    for index in 0..65 {
        let event = name(&format!("events.item{index}"))?;
        routes.push(Route::Event(event.clone(), channel.clone()));
        aliases.push(event);
    }
    for route in &mut routes {
        if let Route::Action {
            action,
            emits,
            subscribes,
            ..
        } = route
        {
            if action.as_str() == "capture.signal" {
                emits.extend(aliases.iter().take(64).cloned());
            } else {
                subscribes.clone_from(&aliases);
            }
        }
    }
    assert_eq!(
        InstalledPlan::link(&[&plan], None, &routes).err(),
        Some(Error::Limit)
    );
    Ok(())
}

#[test]
fn replay_pins_each_contributor_even_when_the_union_is_identical() -> TestResult
{
    let capture = Plan::compile(CAPTURE, None)?;
    let review = Plan::compile(REVIEW, None)?;
    let plans = [&capture, &review];
    let contract = Plan::link(&plans, None)?;
    let routes = base()?;
    let installed = InstalledPlan::link(&plans, None, &routes)?;
    installed.verify(&[&review, &capture], None, &routes)?;
    assert_eq!(
        installed.verify(&[&contract], None, &routes),
        Err(Error::Binding)
    );

    let altered = Plan::compile(
        &format!(r#"{CAPTURE} plugin review version "2.0.0";"#),
        None,
    )?;
    let regrouped = [&altered, &review];
    assert_eq!(Plan::link(&regrouped, None)?, contract);
    assert_eq!(
        installed.verify(&regrouped, None, &routes),
        Err(Error::Binding)
    );
    Ok(())
}

#[test]
fn separate_installations_of_one_plugin_need_a_bound_import() -> TestResult {
    let source = Plan::compile(CAPTURE, None)?;
    let sink = Plan::compile(
        r#"
        plugin capture version "1.0.0";
        source sensor.raw: i64 version "1.0.0" label Internal requires sensor.read;
        action capture.save uses record at lab for quality label Internal requires record.use;
        read capture.save from sensor.raw as i64 version "1.0.0";
    "#,
        None,
    )?;
    let plans = [&source, &sink];
    let mut sink_route = row("capture.save")?;
    if let Route::Action { installation, .. } = &mut sink_route {
        *installation = name("lab.second")?;
    }
    let mut routes = vec![
        Route::Port(name("sensor.raw")?, name("store.raw")?),
        row("capture.acquire")?,
        sink_route,
    ];
    assert_eq!(
        InstalledPlan::link(&plans, None, &routes).err(),
        Some(Error::Binding)
    );
    let transfer = super::Transfer {
        origin: name("lab.first")?,
        source: name("capture.acquire")?,
        destination: name("lab.second")?,
        target: name("capture.save")?,
        trigger: super::Trigger::Property(
            name("sensor.raw")?,
            name("sensor.raw")?,
        ),
    };
    routes.push(Route::Transfer(transfer.clone()));
    let installed = InstalledPlan::link(&plans, None, &routes)?;
    installed.verify(&[&sink, &source], None, &routes)?;
    let Some(Route::Action { dispatches, .. }) = routes.get_mut(1) else {
        return Err("action".into());
    };
    dispatches.push(name("capture.save")?);
    assert_eq!(
        InstalledPlan::link(&plans, None, &routes).err(),
        Some(Error::Binding)
    );
    let mut dispatch = transfer;
    dispatch.trigger = super::Trigger::Dispatch;
    routes.push(Route::Transfer(dispatch));
    InstalledPlan::link(&plans, None, &routes)?;
    let Some(Route::Transfer(stale)) = routes.last_mut() else {
        return Err("route".into());
    };
    stale.destination = name("lab.third")?;
    assert_eq!(
        InstalledPlan::link(&plans, None, &routes).err(),
        Some(Error::Binding)
    );
    Ok(())
}
