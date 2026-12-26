//! Read a bounded set of flat, order-independent declarations.

use std::collections::{BTreeMap, BTreeSet};
use std::str::FromStr;

use super::{Bridge, Catalog, Error, Plan, Port, Step};
use crate::authorization::Flow;
use crate::{Classification, QualifiedName, Version};

mod lex;

pub(super) const MAX_BYTES: usize = 65536;
const MAX_STATEMENTS: usize = 1024;
const MAX_ACTIONS: usize = 256;
const MAX_PIPELINE: usize = 64;

pub(super) fn parse(body: &str) -> Result<(String, Catalog), Error> {
    let source = lex::normalize(body)?;
    let mut catalog = Catalog::default();
    let mut bindings = Vec::new();
    for line in source.lines() {
        let words = line
            .strip_suffix(';')
            .ok_or(Error::Syntax)?
            .split_ascii_whitespace()
            .collect::<Vec<_>>();
        match words.as_slice() {
            ["plugin", key, "version", pin] => {
                insert(&mut catalog.plugins, key, version(pin)?)?
            },
            ["port" | "source", ..] => declare_port(&mut catalog, &words)?,
            ["action", ..] => declare_action(&mut catalog, &words)?,
            [
                "bridge",
                key,
                "version",
                pin,
                "from",
                input,
                "to",
                output,
                "requires",
                permission,
            ] => insert(
                &mut catalog.bridges,
                key,
                Bridge {
                    version: version(pin)?,
                    input: id(input)?,
                    output: id(output)?,
                    obligation: id(permission)?,
                },
            )?,
            ["pipeline", key, "=", chain @ ..] => {
                insert(&mut catalog.pipelines, key, pipeline(chain)?)?
            },
            ["read" | "write" | "transform", ..] => bindings.push(words),
            _ => return Err(Error::Syntax),
        }
    }
    for words in bindings {
        bind(&mut catalog, &words)?;
    }
    Ok((source, catalog))
}

fn id<T: FromStr>(name: &str) -> Result<T, Error> {
    name.parse().map_err(|_| Error::Syntax)
}

fn version(pin: &str) -> Result<Version, Error> {
    let text = pin
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .ok_or(Error::Syntax)?;
    let value = id::<Version>(text)?;
    if value.to_string() != text {
        return Err(Error::Syntax);
    }
    Ok(value)
}

fn insert<T>(
    table: &mut BTreeMap<QualifiedName, T>,
    name: &str,
    value: T,
) -> Result<(), Error> {
    if table.insert(id(name)?, value).is_some() {
        return Err(Error::Syntax);
    }
    Ok(())
}

fn declare_port(catalog: &mut Catalog, words: &[&str]) -> Result<(), Error> {
    let [
        kind,
        key,
        ":",
        shape,
        "version",
        pin,
        "label",
        label,
        "requires",
        permission,
        restrictions @ ..,
    ] = words
    else {
        return Err(Error::Syntax);
    };
    insert(
        &mut catalog.ports,
        key,
        Port {
            external: *kind == "source",
            shape: id(shape)?,
            version: version(pin)?,
            flow: flow(label, restrictions)?,
            obligation: id(permission)?,
            obligations: BTreeSet::from([id(permission)?]),
        },
    )
}

fn declare_action(catalog: &mut Catalog, words: &[&str]) -> Result<(), Error> {
    let [
        "action",
        key,
        "uses",
        capability,
        "at",
        destination,
        "for",
        purpose,
        "label",
        label,
        "requires",
        permission,
        restrictions @ ..,
    ] = words
    else {
        return Err(Error::Syntax);
    };
    if catalog.actions.len() >= MAX_ACTIONS {
        return Err(Error::Limit);
    }
    let (plugin, _) = key.rsplit_once('.').ok_or(Error::Syntax)?;
    insert(
        &mut catalog.actions,
        key,
        Step {
            plugin: id(plugin)?,
            capability: id(capability)?,
            destination: id(destination)?,
            purpose: id(purpose)?,
            reads: BTreeMap::new(),
            writes: BTreeMap::new(),
            bridge: None,
            predecessors: BTreeSet::new(),
            ancestors: BTreeSet::new(),
            flow: flow(label, restrictions)?,
            obligation: id(permission)?,
            obligations: BTreeSet::from([id(permission)?]),
        },
    )
}

fn flow(label: &str, restrictions: &[&str]) -> Result<Flow, Error> {
    let mut flow = Flow::new(match label {
        "Public" => Classification::Public,
        "Internal" => Classification::Internal,
        "Confidential" => Classification::Confidential,
        "Restricted" => Classification::Restricted,
        _ => return Err(Error::Syntax),
    });
    for pair in restrictions.chunks(2) {
        let [kind, key] = pair else {
            return Err(Error::Syntax);
        };
        let names = match *kind {
            "compartment" => &mut flow.compartments,
            "purpose" => flow.purposes.get_or_insert_default(),
            "destination" => flow.destinations.get_or_insert_default(),
            _ => return Err(Error::Syntax),
        };
        if !names.insert(id(key)?) {
            return Err(Error::Syntax);
        }
    }
    Ok(flow)
}

fn pipeline(words: &[&str]) -> Result<Vec<QualifiedName>, Error> {
    let [first, rest @ ..] = words else {
        return Err(Error::Syntax);
    };
    if rest.is_empty() || rest.len() > (MAX_PIPELINE - 1) * 2 {
        return Err(Error::Limit);
    }
    let mut chain = vec![id(first)?];
    for pair in rest.chunks(2) {
        let ["->", next] = pair else {
            return Err(Error::Syntax);
        };
        chain.push(id(next)?);
    }
    Ok(chain)
}

fn bind(catalog: &mut Catalog, words: &[&str]) -> Result<(), Error> {
    match words {
        ["read", action, "from", key, "as", shape, "version", pin] |
        ["write", action, "to", key, "as", shape, "version", pin] => {
            let step = catalog
                .actions
                .get_mut(&id::<QualifiedName>(action)?)
                .ok_or(Error::Binding)?;
            let port = catalog
                .ports
                .get(&id::<QualifiedName>(key)?)
                .ok_or(Error::Binding)?;
            if port.version != version(pin)? {
                return Err(Error::Binding);
            }
            let table = if words.first() == Some(&"read") {
                &mut step.reads
            } else {
                &mut step.writes
            };
            insert(table, key, id(shape)?)
        },
        ["transform", action, "via", key, "version", pin] => {
            let step = catalog
                .actions
                .get_mut(&id::<QualifiedName>(action)?)
                .ok_or(Error::Binding)?;
            let bridge = catalog
                .bridges
                .get(&id::<QualifiedName>(key)?)
                .ok_or(Error::Binding)?;
            if bridge.version != version(pin)? ||
                step.bridge.replace(id(key)?).is_some()
            {
                return Err(Error::Binding);
            }
            Ok(())
        },
        _ => Err(Error::Syntax),
    }
}

pub(super) fn link(
    plans: &[&Plan],
    pin: Option<[u8; 32]>,
) -> Result<String, Error> {
    if plans.is_empty() || plans.len() > MAX_ACTIONS {
        return Err(Error::Limit);
    }
    let mut bytes = 0;
    let mut declarations = BTreeSet::new();
    let mut owners = BTreeSet::new();
    for plan in plans {
        bytes += plan.source.len();
        if bytes > MAX_BYTES {
            return Err(Error::Limit);
        }
        if plan.schema != pin ||
            plan.actions().keys().any(|key| !owners.insert(key))
        {
            return Err(Error::Binding);
        }
        declarations.extend(plan.source.lines());
    }
    let mut source = String::new();
    for line in &declarations {
        if let Some(import) = line.strip_prefix("source ") &&
            declarations.contains(format!("port {import}").as_str())
        {
            continue;
        }
        source.push_str(line);
        source.push('\n');
    }
    Ok(source)
}
