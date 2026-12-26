//! Check the operational dependency graph and propagate complete controls.

use std::collections::{BTreeMap, BTreeSet};

use super::{Bridge, Catalog, Error, Port, Step};
use crate::authorization::Flow;
use crate::shapes::Schema;
use crate::{Name, QualifiedName, knowledge_kernel};

pub(super) const MAX_EDGES: usize = 4096;
const MAX_REQUIREMENTS: usize = 512;
const MAX_EFFECTS: usize = 64;

pub(super) fn check(
    catalog: &mut Catalog,
    schema: Option<&Schema>,
) -> Result<Vec<QualifiedName>, Error> {
    if catalog.actions.is_empty() {
        return Err(Error::Binding);
    }
    for port in catalog.ports.values_mut() {
        let mut effective = port.flow.clone();
        include_shape(
            schema,
            &port.shape,
            &mut effective,
            &mut port.obligations,
        )?;
        if effective != port.flow {
            return Err(Error::Flow);
        }
    }
    for bridge in catalog.bridges.values() {
        validate_shape(schema, &bridge.input)?;
        validate_shape(schema, &bridge.output)?;
    }
    let writers = producers(catalog)?;
    materialize_edges(catalog, &writers)?;
    let order = schedule(&catalog.actions)?;
    propagate(catalog, &order, schema)?;
    Ok(order)
}

fn producers(
    catalog: &Catalog,
) -> Result<BTreeMap<QualifiedName, QualifiedName>, Error> {
    let mut writers = BTreeMap::new();
    for (name, step) in &catalog.actions {
        if !catalog.plugins.contains_key(&step.plugin) {
            return Err(Error::Binding);
        }
        let count = step.reads.len() + step.writes.len();
        if !(1..=MAX_EFFECTS).contains(&count) {
            return Err(Error::Limit);
        }
        for key in step.writes.keys() {
            if writers.insert(key.clone(), name.clone()).is_some() {
                return Err(Error::Conflict);
            }
        }
    }
    for (key, port) in &catalog.ports {
        match (port.external, writers.contains_key(key)) {
            (true, true) => return Err(Error::Conflict),
            (false, false) => return Err(Error::Binding),
            _ => {},
        }
    }
    Ok(writers)
}

fn materialize_edges(
    catalog: &mut Catalog,
    writers: &BTreeMap<QualifiedName, QualifiedName>,
) -> Result<(), Error> {
    let mut budget = MAX_EDGES;
    for step in catalog.actions.values_mut() {
        for producer in step.reads.keys().filter_map(|key| writers.get(key)) {
            budget = budget.checked_sub(1).ok_or(Error::Limit)?;
            step.predecessors.insert(producer.clone());
        }
    }
    for chain in catalog.pipelines.values() {
        for (parent, child) in chain.iter().zip(chain.iter().skip(1)) {
            budget = budget.checked_sub(1).ok_or(Error::Limit)?;
            if !catalog.actions.contains_key(parent) {
                return Err(Error::Binding);
            }
            catalog
                .actions
                .get_mut(child)
                .ok_or(Error::Binding)?
                .predecessors
                .insert(parent.clone());
        }
    }
    Ok(())
}

pub(super) fn schedule(
    actions: &BTreeMap<QualifiedName, Step>,
) -> Result<Vec<QualifiedName>, Error> {
    let mut outgoing = BTreeMap::<&QualifiedName, Vec<&QualifiedName>>::new();
    let mut degree = BTreeMap::new();
    let mut ready = BTreeSet::new();
    for (name, step) in actions {
        degree.insert(name, step.predecessors.len());
        if step.predecessors.is_empty() {
            ready.insert(name);
        }
        for parent in &step.predecessors {
            outgoing.entry(parent).or_default().push(name);
        }
    }
    let mut order = Vec::with_capacity(actions.len());
    while let Some(node) = ready.pop_first() {
        order.push(node.clone());
        for &child in outgoing.remove(node).iter().flatten() {
            let count = degree.get_mut(child).ok_or(Error::Binding)?;
            *count = count.checked_sub(1).ok_or(Error::Cycle)?;
            if *count == 0 {
                ready.insert(child);
            }
        }
    }
    check_order(actions, &order)?;
    Ok(order)
}

pub(super) fn check_order(
    actions: &BTreeMap<QualifiedName, Step>,
    order: &[QualifiedName],
) -> Result<(), Error> {
    let rank = order
        .iter()
        .enumerate()
        .map(|(index, name)| (name, index))
        .collect::<BTreeMap<_, _>>();
    if order.len() != actions.len() || rank.len() != actions.len() {
        return Err(Error::Cycle);
    }
    for (action, step) in actions {
        let target = *rank.get(action).ok_or(Error::Cycle)?;
        for parent in &step.predecessors {
            let source = *rank.get(parent).ok_or(Error::Cycle)?;
            if !knowledge_kernel::precedes(source, target) {
                return Err(Error::Cycle);
            }
        }
    }
    Ok(())
}

pub(super) fn propagate(
    catalog: &mut Catalog,
    order: &[QualifiedName],
    schema: Option<&Schema>,
) -> Result<(), Error> {
    for name in order {
        let mut step = catalog.actions.remove(name).ok_or(Error::Binding)?;
        for key in &step.predecessors {
            let origin = catalog.actions.get(key).ok_or(Error::Binding)?;
            step.ancestors.insert(key.clone());
            step.ancestors.extend(origin.ancestors.iter().cloned());
            observe(
                &mut step.flow,
                &mut step.obligations,
                &origin.flow,
                &origin.obligations,
            )?;
        }
        endpoints(&mut step, &catalog.ports, schema)?;
        transformation(&mut step, &catalog.bridges, schema)?;
        if !step.flow.permits_release(&step.destination, &step.purpose) {
            return Err(Error::Flow);
        }
        for key in step.writes.keys() {
            let port = catalog.ports.get(key).ok_or(Error::Binding)?;
            if !port.flow.dominates(&step.flow) {
                return Err(Error::Flow);
            }
        }
        catalog.actions.insert(name.clone(), step);
    }
    Ok(())
}

fn endpoints(
    step: &mut Step,
    ports: &BTreeMap<QualifiedName, Port>,
    schema: Option<&Schema>,
) -> Result<(), Error> {
    for (key, shape) in &step.reads {
        let port = ports.get(key).ok_or(Error::Binding)?;
        compatible(schema, &port.shape, shape)?;
    }
    for (key, shape) in &step.writes {
        let port = ports.get(key).ok_or(Error::Binding)?;
        compatible(schema, shape, &port.shape)?;
    }
    // Output presence, conflicts and failure can themselves affect control.
    // Include all output floors before any sibling effect is considered.
    for (key, shape) in step.reads.iter().chain(&step.writes) {
        let port = ports.get(key).ok_or(Error::Binding)?;
        observe(
            &mut step.flow,
            &mut step.obligations,
            &port.flow,
            &port.obligations,
        )?;
        include_shape(schema, shape, &mut step.flow, &mut step.obligations)?;
    }
    Ok(())
}

fn transformation(
    step: &mut Step,
    bridges: &BTreeMap<QualifiedName, Bridge>,
    schema: Option<&Schema>,
) -> Result<(), Error> {
    let Some(key) = &step.bridge else {
        for input in step.reads.values() {
            for output in step.writes.values() {
                compatible(schema, input, output)?;
            }
        }
        return Ok(());
    };
    let bridge = bridges.get(key).ok_or(Error::Binding)?;
    if step.reads.len() != 1 || step.writes.len() != 1 {
        return Err(Error::Contract);
    }
    let input = step.reads.values().next().ok_or(Error::Contract)?;
    let output = step.writes.values().next().ok_or(Error::Contract)?;
    compatible(schema, input, &bridge.input)?;
    compatible(schema, &bridge.output, output)?;
    step.obligations.insert(bridge.obligation.clone());
    for name in [&bridge.input, &bridge.output] {
        include_shape(schema, name, &mut step.flow, &mut step.obligations)?;
    }
    capacity(&step.flow, &step.obligations)
}

fn compatible(
    schema: Option<&Schema>,
    from: &Name,
    to: &Name,
) -> Result<(), Error> {
    let accepted = match schema {
        Some(schema) => schema.assignable(from.as_str(), to.as_str()),
        None => from == to,
    };
    if !accepted {
        return Err(Error::Contract);
    }
    Ok(())
}

fn validate_shape(schema: Option<&Schema>, name: &Name) -> Result<(), Error> {
    if let Some(schema) = schema {
        schema
            .requirements(name.as_str())
            .map_err(|_| Error::Contract)?;
    } else if !matches!(name.as_str(), "String" | "i64" | "bool") {
        return Err(Error::Contract);
    }
    Ok(())
}

fn include_shape(
    schema: Option<&Schema>,
    name: &Name,
    flow: &mut Flow,
    obligations: &mut BTreeSet<QualifiedName>,
) -> Result<(), Error> {
    if let Some(schema) = schema {
        let requirements = schema
            .requirements(name.as_str())
            .map_err(|_| Error::Contract)?;
        observe(
            flow,
            obligations,
            &requirements.flow,
            &requirements.obligations,
        )
    } else {
        validate_shape(None, name)
    }
}

pub(super) fn observe(
    flow: &mut Flow,
    obligations: &mut BTreeSet<QualifiedName>,
    incoming: &Flow,
    required: &BTreeSet<QualifiedName>,
) -> Result<(), Error> {
    capacity(incoming, required)?;
    *flow = flow.join(incoming);
    obligations.extend(required.iter().cloned());
    capacity(flow, obligations)
}

fn capacity(
    flow: &Flow,
    obligations: &BTreeSet<QualifiedName>,
) -> Result<(), Error> {
    let count = obligations.len() +
        flow.compartments.len() +
        flow.destinations.as_ref().map_or(0, BTreeSet::len) +
        flow.purposes.as_ref().map_or(0, BTreeSet::len);
    if count > MAX_REQUIREMENTS {
        return Err(Error::Limit);
    }
    Ok(())
}
