//! Expand normalized effect classes before collapsing parallel reasons.

use super::{
    BTreeMap, BTreeSet, Binding, Error, Plan, QualifiedName, analysis,
};
use crate::composition::Port;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct Edge {
    pub(super) source: QualifiedName,
    pub(super) target: QualifiedName,
    reason: Reason,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Reason {
    Pipeline(QualifiedName),
    Property(QualifiedName, QualifiedName),
    Dispatch,
    Event(QualifiedName, QualifiedName),
}

#[derive(Default)]
struct Graph(BTreeSet<Edge>);

impl Graph {
    fn add(
        &mut self,
        source: &QualifiedName,
        target: &QualifiedName,
        reason: Reason,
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
            graph.add(parent, child, Reason::Pipeline(name.clone()))?;
        }
    }
    properties(plan, binding, &mut graph)?;
    controls(binding, &mut graph)?;
    Ok(graph.0)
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
                    Reason::Property(output.clone(), input.clone()),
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
            graph.add(action, target, Reason::Dispatch)?;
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
                    Reason::Event(event.clone(), input.clone()),
                )?;
            }
        }
    }
    Ok(())
}
