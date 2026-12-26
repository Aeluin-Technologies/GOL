//! Closed installation over checked v1 plans. No wire representation.
//!
//! Logical port and event names resolve directly to physical identities in
//! distinct namespaces. A physical port may satisfy a differently named
//! import only with identical contract and policy. Events carry control
//! dependencies only. The host must authenticate every route and enforce
//! these bounds on the actual implementations.

use std::collections::{BTreeMap, BTreeSet};

use sha2::{Digest, Sha256};

use super::{Catalog, Error, Plan, Step, analysis};
use crate::QualifiedName;
use crate::shapes::Schema;

mod graph;
pub mod join;
pub use graph::Trigger;

/// A named handoff between two independently admitted installation revisions.
/// A transfer covers one reason only and does not grant authorization.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Transfer {
    /// Source installation revision.
    pub origin: QualifiedName,
    /// Source action at that revision.
    pub source: QualifiedName,
    /// Receiving installation revision.
    pub destination: QualifiedName,
    /// Receiving action at that revision.
    pub target: QualifiedName,
    /// Exact data or control path. Parallel routes require separate records.
    pub trigger: Trigger,
}

impl Transfer {
    fn charge(&self, bytes: &mut usize) -> Result<(), Error> {
        for name in
            [&self.origin, &self.source, &self.destination, &self.target]
        {
            charge(name, bytes)?;
        }
        match &self.trigger {
            Trigger::Dispatch => Ok(()),
            Trigger::Pipeline(name) => charge(name, bytes),
            Trigger::Event(output, input) |
            Trigger::Property(output, input) => {
                charge(output, bytes)?;
                charge(input, bytes)
            },
        }
    }
}

/// One declaration of the independently approved installation. Supply one
/// row per port, used event and action, including actions with no routes.
/// Set members may appear in any order. Duplicate declarations are invalid.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Route {
    /// Logical port and normalized physical object.
    Port(QualifiedName, QualifiedName),
    /// Logical event and normalized physical channel.
    Event(QualifiedName, QualifiedName),
    /// One required cross-installation data or control route.
    Transfer(Transfer),
    /// Complete possible routes across all branches of one implementation.
    Action {
        /// Qualified action in the linked contracts.
        action: QualifiedName,
        /// Globally scoped installation revision. Only actions explicitly
        /// co-installed at this revision may exchange inputs locally.
        installation: QualifiedName,
        /// Logical event names emitted by this action.
        emits: Vec<QualifiedName>,
        /// Logical event names that trigger this action.
        subscribes: Vec<QualifiedName>,
        /// Direct control targets, including callbacks and scheduler routes.
        dispatches: Vec<QualifiedName>,
    },
}

type Aliases = BTreeMap<QualifiedName, QualifiedName>;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct Binding {
    ports: Aliases,
    events: Aliases,
    actions: BTreeMap<QualifiedName, Controls>,
    transfers: BTreeSet<Transfer>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Controls {
    installation: QualifiedName,
    emits: BTreeSet<QualifiedName>,
    subscribes: BTreeSet<QualifiedName>,
    dispatches: BTreeSet<QualifiedName>,
}

impl Binding {
    fn resolve(plan: &Plan, routes: &[Route]) -> Result<Self, Error> {
        let mut binding = Self::default();
        let mut bytes = super::source::MAX_BYTES;
        let mut used = BTreeSet::new();
        for row in routes {
            let duplicate = match row {
                Route::Port(key, value) | Route::Event(key, value) => {
                    charge(key, &mut bytes)?;
                    charge(value, &mut bytes)?;
                    let table = if matches!(row, Route::Port(..)) {
                        &mut binding.ports
                    } else {
                        &mut binding.events
                    };
                    table.insert(key.clone(), value.clone()).is_some()
                },
                Route::Transfer(route) => {
                    route.charge(&mut bytes)?;
                    !binding.transfers.insert(route.clone())
                },
                Route::Action {
                    action,
                    installation,
                    emits,
                    subscribes,
                    dispatches,
                } => {
                    charge(action, &mut bytes)?;
                    charge(installation, &mut bytes)?;
                    let controls = Controls {
                        installation: installation.clone(),
                        emits: members(emits, &mut bytes)?,
                        subscribes: members(subscribes, &mut bytes)?,
                        dispatches: members(dispatches, &mut bytes)?,
                    };
                    used.extend(emits.iter().chain(subscribes));
                    binding.actions.insert(action.clone(), controls).is_some()
                },
            };
            if duplicate {
                return Err(Error::Syntax);
            }
        }
        if binding.ports.keys().ne(plan.ports().keys()) ||
            binding.actions.keys().ne(plan.actions().keys()) ||
            binding.events.keys().ne(used)
        {
            return Err(Error::Binding);
        }
        Ok(binding)
    }
}

fn charge(name: &QualifiedName, bytes: &mut usize) -> Result<(), Error> {
    let len = name.as_str().len();
    if len > 128 {
        return Err(Error::Limit);
    }
    *bytes = bytes.checked_sub(len + 1).ok_or(Error::Limit)?;
    Ok(())
}

fn members(
    names: &[QualifiedName],
    bytes: &mut usize,
) -> Result<BTreeSet<QualifiedName>, Error> {
    let mut result = BTreeSet::new();
    for name in names {
        charge(name, bytes)?;
        if !result.insert(name.clone()) {
            return Err(Error::Syntax);
        }
    }
    Ok(result)
}

/// In-memory dependency and flow analysis for one complete installation.
/// Neither persistence nor execution authority is provided. Before use the
/// host must authenticate the complete current contracts, implementations,
/// routes and physical identities, and authorize the installed obligations.
/// Static v1 action checks alone do not include installed control edges.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InstalledPlan {
    contributors: Vec<[u8; 32]>,
    contract: Plan,
    binding: Binding,
    edges: BTreeSet<graph::Edge>,
    actions: BTreeMap<QualifiedName, Step>,
    order: Vec<QualifiedName>,
}

impl InstalledPlan {
    /// Links checked contracts and expands all bound data and control routes.
    /// Each input plan is a distinct contributor pinned by its canonical
    /// v1 digest. The caller authenticates these contracts and attests
    /// completeness independently of any proposed graph.
    ///
    /// # Errors
    ///
    /// Rejects incomplete, ambiguous or oversized bindings, incompatible
    /// aliases, cycles, conflicting writers and unsafe flows.
    pub fn link(
        plans: &[&Plan],
        schema: Option<&Schema>,
        routes: &[Route],
    ) -> Result<Self, Error> {
        let union = Union::expand(plans, schema, routes)?;
        let order = analysis::schedule(&union.catalog.actions)?;
        union.finish(order, schema)
    }

    /// Rebuilds the graph and flow requirements with the linker's expansion
    /// and propagation logic using independently authenticated current inputs.
    /// Contributor order may change, but a merged contract cannot replace
    /// the originals. A separate least-ready scan checks the claimed schedule
    /// against the rebuilt graph before propagation. No authority is cached.
    ///
    /// # Errors
    ///
    /// Rejects invalid current inputs and any mismatch, even if the remaining
    /// edges in the submitted plan still have increasing ranks.
    pub fn verify(
        &self,
        plans: &[&Plan],
        schema: Option<&Schema>,
        routes: &[Route],
    ) -> Result<(), Error> {
        let union = Union::expand(plans, schema, routes)?;
        if self.contributors != union.contributors {
            return Err(Error::Binding);
        }
        replay(&union.catalog.actions, &self.order)?;
        let expected = union.finish(self.order.clone(), schema)?;
        if self != &expected {
            return Err(Error::Encoding);
        }
        Ok(())
    }

    /// Exact installation revision for an admitted action.
    pub fn installation(
        &self,
        action: &QualifiedName,
    ) -> Option<&QualifiedName> {
        self.binding
            .actions
            .get(action)
            .map(|row| &row.installation)
    }

    /// The exact installed action contracts with transitive controls.
    pub fn actions(&self) -> &BTreeMap<QualifiedName, Step> {
        &self.actions
    }

    /// Dense schedule in least-qualified-ready order.
    pub fn order(&self) -> &[QualifiedName] {
        &self.order
    }
}

struct Union {
    contributors: Vec<[u8; 32]>,
    contract: Plan,
    binding: Binding,
    edges: BTreeSet<graph::Edge>,
    catalog: Catalog,
}

impl Union {
    fn expand(
        plans: &[&Plan],
        schema: Option<&Schema>,
        routes: &[Route],
    ) -> Result<Self, Error> {
        let contract = Plan::link(plans, schema)?;
        // Linking bounds the input and rejects duplicate action ownership.
        // Pin original contracts because linking coalesces shared
        // declarations.
        let mut contributors = Vec::with_capacity(plans.len());
        for plan in plans {
            contributors.push(Sha256::digest(plan.canonical_bytes()?).into());
        }
        contributors.sort_unstable();
        let binding = Binding::resolve(&contract, routes)?;
        let edges = graph::expand(&contract, &binding)?;
        let mut catalog = contract.catalog.clone();
        for step in catalog.actions.values_mut() {
            step.predecessors.clear();
        }
        for edge in &edges {
            catalog
                .actions
                .get_mut(&edge.target)
                .ok_or(Error::Binding)?
                .predecessors
                .insert(edge.source.clone());
        }
        for (name, step) in contract.actions() {
            let installed = catalog.actions.get(name).ok_or(Error::Binding)?;
            if !step.predecessors.is_subset(&installed.predecessors) {
                return Err(Error::Binding);
            }
        }
        Ok(Self {
            contributors,
            contract,
            binding,
            edges,
            catalog,
        })
    }

    fn finish(
        mut self,
        order: Vec<QualifiedName>,
        schema: Option<&Schema>,
    ) -> Result<InstalledPlan, Error> {
        analysis::propagate(&mut self.catalog, &order, schema)?;
        Ok(InstalledPlan {
            contributors: self.contributors,
            contract: self.contract,
            binding: self.binding,
            edges: self.edges,
            actions: self.catalog.actions,
            order,
        })
    }
}

// Independently replay least-ready choices without the scheduler's degree
// counters or outgoing index. The static profile caps the scan at 256 sites.
fn replay(
    actions: &BTreeMap<QualifiedName, Step>,
    order: &[QualifiedName],
) -> Result<(), Error> {
    analysis::check_order(actions, order)?;
    let mut done = BTreeSet::new();
    for claimed in order {
        let ready = actions.iter().find(|&(key, step)| {
            !done.contains(key) && step.predecessors.is_subset(&done)
        });
        if ready.map(|(key, _)| key) != Some(claimed) {
            return Err(Error::Encoding);
        }
        done.insert(claimed.clone());
    }
    Ok(())
}

#[cfg(test)]
mod installed_union;
