//! Expand normalized effect classes before collapsing parallel reasons.

use super::{
    BTreeMap, BTreeSet, Binding, Error, Plan, QualifiedName, Transfer,
    analysis,
};
use crate::composition::Port;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct Edge {
    pub(super) source: QualifiedName,
    pub(super) target: QualifiedName,
    reason: Trigger,
}

/// One exact reason for an installed dependency.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Trigger {
    /// Named ordered pipeline.
    Pipeline(QualifiedName),
    /// Logical output and input names on one normalized physical object.
    Property(QualifiedName, QualifiedName),
    /// Explicit action dispatch.
    Dispatch,
    /// Logical emission and subscription names on one physical channel.
    Event(QualifiedName, QualifiedName),
}

#[derive(Default)]
struct Graph(BTreeSet<Edge>);

impl Graph {
    fn add(
        &mut self,
        source: &QualifiedName,
        target: &QualifiedName,
        reason: Trigger,
    ) -> Result<(), Error> {
        if self.0.len() >= analysis::MAX_EDGES {
            return Err(Error::Limit);
        }
        if !self.0.insert(Edge {
            source: source.clone(),
            target: target.clone(),
            reason,
        }) {
            return Err(Error::Syntax);
        }
        Ok(())
    }
}

pub(super) fn expand(
    plan: &Plan,
    binding: &Binding,
) -> Result<BTreeSet<Edge>, Error> {
    let mut graph = Graph::default();
    for (name, chain) in plan.pipelines() {
        for (parent, child) in chain.iter().zip(chain.iter().skip(1)) {
            graph.add(parent, child, Trigger::Pipeline(name.clone()))?;
        }
    }
    properties(plan, binding, &mut graph)?;
    controls(binding, &mut graph)?;
    check_transfers(binding, &graph.0)?;
    Ok(graph.0)
}

// Match all reasons before collapsing parallel predecessor edges. Each
// cross-installation edge determines a unique transfer, so equal counts
// also rule out unused, stale and accidentally broader declarations.
fn check_transfers(
    binding: &Binding,
    edges: &BTreeSet<Edge>,
) -> Result<(), Error> {
    let mut matched = 0;
    for edge in edges {
        let origin = &binding
            .actions
            .get(&edge.source)
            .ok_or(Error::Binding)?
            .installation;
        let destination = &binding
            .actions
            .get(&edge.target)
            .ok_or(Error::Binding)?
            .installation;
        if origin == destination {
            continue;
        }
        let transfer = Transfer {
            origin: origin.clone(),
            source: edge.source.clone(),
            destination: destination.clone(),
            target: edge.target.clone(),
            trigger: edge.reason.clone(),
        };
        if !binding.transfers.contains(&transfer) {
            return Err(Error::Binding);
        }
        matched += 1;
    }
    if matched != binding.transfers.len() {
        return Err(Error::Binding);
    }
    Ok(())
}

fn properties(
    plan: &Plan,
    binding: &Binding,
    graph: &mut Graph,
) -> Result<(), Error> {
    let mut contracts = BTreeMap::new();
    for (logical, port) in plan.ports() {
        let object = binding.ports.get(logical).ok_or(Error::Binding)?;
        if let Some(other) = contracts.insert(object, port) &&
            !compatible(port, other)
        {
            return Err(Error::Contract);
        }
    }
    let mut writers = BTreeMap::new();
    for (action, step) in plan.actions() {
        for output in step.writes.keys() {
            let object = binding.ports.get(output).ok_or(Error::Binding)?;
            if writers.insert(object, (action, output)).is_some() {
                return Err(Error::Conflict);
            }
        }
    }
    for (action, step) in plan.actions() {
        for input in step.reads.keys() {
            let object = binding.ports.get(input).ok_or(Error::Binding)?;
            if let Some(&(writer, output)) = writers.get(object) {
                graph.add(
                    writer,
                    action,
                    Trigger::Property(output.clone(), input.clone()),
                )?;
            }
        }
    }
    Ok(())
}

// An imported alias may resolve to an internal writer. Every other
// contract field must agree, including both declared and inherited guards.
fn compatible(left: &Port, right: &Port) -> bool {
    left.shape == right.shape &&
        left.version == right.version &&
        left.flow == right.flow &&
        left.obligation == right.obligation &&
        left.obligations == right.obligations
}

fn controls(binding: &Binding, graph: &mut Graph) -> Result<(), Error> {
    let mut subscribers = BTreeMap::<_, Vec<_>>::new();
    for (action, routes) in &binding.actions {
        for target in &routes.dispatches {
            if !binding.actions.contains_key(target) {
                return Err(Error::Binding);
            }
            graph.add(action, target, Trigger::Dispatch)?;
        }
        for event in &routes.subscribes {
            let channel = binding.events.get(event).ok_or(Error::Binding)?;
            subscribers
                .entry(channel)
                .or_default()
                .push((action, event));
        }
    }
    for (action, routes) in &binding.actions {
        for event in &routes.emits {
            let channel = binding.events.get(event).ok_or(Error::Binding)?;
            for &(target, input) in
                subscribers.get(channel).into_iter().flatten()
            {
                graph.add(
                    action,
                    target,
                    Trigger::Event(event.clone(), input.clone()),
                )?;
            }
        }
    }
    Ok(())
}
