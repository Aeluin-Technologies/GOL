//! Typed, closed-world composition of versioned plugin actions.
//!
//! Explicit pipeline triggers and property write/read pairs are operational
//! edges. Merely referring to another plugin or a recursive logical rule
//! creates no such edge. The host must authenticate every declaration, bind
//! names to disjoint real resources and enforce the declared effect budget.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::authorization::{Computation, Flow};
use crate::knowledge::Unavailable;
use crate::shapes::Schema;
use crate::{Name, QualifiedName, Version};

mod analysis;
mod encoding;
mod installed;
mod source;

pub use installed::{InstalledPlan, Route, Transfer, Trigger, join};

/// Failure categories intentionally omit protected names and values.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// Invalid syntax, duplicate declaration or repeated effect.
    Syntax,
    /// The plan or its expansion exceeds the finite profile.
    Limit,
    /// A named endpoint, plugin, action or version cannot be resolved.
    Binding,
    /// Input, output or transformation types are incompatible.
    Contract,
    /// A property has multiple writers or an external source was overwritten.
    Conflict,
    /// A trigger can lead back to the same action.
    Cycle,
    /// An effect would lose an information-flow restriction.
    Flow,
    /// The canonical representation does not match recompilation.
    Encoding,
}

impl fmt::Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "composition rejected: {self:?}")
    }
}

impl std::error::Error for Error {}

/// A named property with an exact type, version and storage policy.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Port {
    /// External properties have no writer within this plan.
    pub external: bool,
    /// Name within the pinned type schema, or a supported primitive.
    pub shape: Name,
    /// Exact revision required at every endpoint.
    pub version: Version,
    /// Declared label, checked against the type floor.
    pub flow: Flow,
    /// Guard declared for this exact property, independent of type guards.
    pub obligation: QualifiedName,
    /// Operation and type obligations to revalidate on every use.
    pub obligations: BTreeSet<QualifiedName>,
}

/// A separately approved transformation signature. Its implementation and
/// fidelity to this contract require host verification.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Bridge {
    /// Exact revision of the approved transformation.
    pub version: Version,
    /// Most general input accepted by the bridge.
    pub input: Name,
    /// Most general result promised by the bridge.
    pub output: Name,
    /// Operation checked in addition to the action and both endpoint types.
    pub obligation: QualifiedName,
}

/// The statically checked contract for one action. All fields are descriptive.
/// Possession of this value grants no authority.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Step {
    /// Owning plugin key, resolved in the pinned plugin table.
    pub plugin: QualifiedName,
    /// Required implementation capability within that plugin version.
    pub capability: QualifiedName,
    /// Destination of this invocation.
    pub destination: QualifiedName,
    /// Purpose of this invocation.
    pub purpose: QualifiedName,
    /// Property keys mapped to accepted types.
    pub reads: BTreeMap<QualifiedName, Name>,
    /// Property keys mapped to promised types.
    pub writes: BTreeMap<QualifiedName, Name>,
    /// Optional transformation key in the pinned bridge table.
    pub bridge: Option<QualifiedName>,
    /// Guard declared on this action itself.
    pub obligation: QualifiedName,
    /// Each inherited action site, even when two sites use the same guard.
    pub ancestors: BTreeSet<QualifiedName>,
    /// Direct controls and producers, including implicit property edges.
    pub predecessors: BTreeSet<QualifiedName>,
    /// Effective input and control label, after transitive propagation.
    pub flow: Flow,
    /// Complete set of named requirements, including all ancestors.
    pub obligations: BTreeSet<QualifiedName>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct Catalog {
    plugins: BTreeMap<QualifiedName, Version>,
    ports: BTreeMap<QualifiedName, Port>,
    actions: BTreeMap<QualifiedName, Step>,
    pipelines: BTreeMap<QualifiedName, Vec<QualifiedName>>,
    bridges: BTreeMap<QualifiedName, Bridge>,
}

/// An immutable checked composition with deterministic execution order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Plan {
    catalog: Catalog,
    order: Vec<QualifiedName>,
    source: String,
    schema: Option<[u8; 32]>,
}

impl Plan {
    /// Checks the body of a composition block against the complete schema.
    /// Without a schema, only the primitive profile is available.
    ///
    /// # Errors
    ///
    /// Returns an error on malformed, oversized, unbound, conflicting, cyclic
    /// or unsafe plans. A partial plan is never returned.
    pub fn compile(
        body: &str,
        schema: Option<&Schema>,
    ) -> Result<Self, Error> {
        let (source, mut catalog) = source::parse(body)?;
        let order = analysis::check(&mut catalog, schema)?;
        Ok(Self {
            catalog,
            order,
            source,
            schema: encoding::pin(schema)?,
        })
    }

    /// Recompiles the union of independently checked plans. A matching
    /// internally produced property replaces an identical external import.
    /// Recheck the entire active set after every installation or update.
    ///
    /// # Errors
    ///
    /// Rejects different schema pins, duplicated action ownership and any
    /// ambiguity or violation discovered in the union.
    pub fn link(
        plans: &[&Self],
        schema: Option<&Schema>,
    ) -> Result<Self, Error> {
        let pin = encoding::pin(schema)?;
        let source = source::link(plans, pin)?;
        Self::compile(&source, schema)
    }

    /// Exact plugin versions by qualified plugin name.
    pub fn plugins(&self) -> &BTreeMap<QualifiedName, Version> {
        &self.catalog.plugins
    }

    /// All properties, including read-only imports.
    pub fn ports(&self) -> &BTreeMap<QualifiedName, Port> {
        &self.catalog.ports
    }

    /// Checked contracts keyed by plugin name followed by action name.
    pub fn actions(&self) -> &BTreeMap<QualifiedName, Step> {
        &self.catalog.actions
    }

    /// Named ordered trigger chains.
    pub fn pipelines(&self) -> &BTreeMap<QualifiedName, Vec<QualifiedName>> {
        &self.catalog.pipelines
    }

    /// Transformation contracts keyed by approved bridge name.
    pub fn bridges(&self) -> &BTreeMap<QualifiedName, Bridge> {
        &self.catalog.bridges
    }

    /// Deterministic topological order, independent of declaration order.
    pub fn order(&self) -> &[QualifiedName] {
        &self.order
    }

    /// Observes static floors in the actual context and checks every output.
    /// The host must include the authenticated composition anchor, observed
    /// values and controls in the context. The callback must bind the whole
    /// plan, plugin, capability, resources, tenant, revisions and complete
    /// step obligations in one live decision. Call before invocation and
    /// again immediately before effects. No decision is cached.
    ///
    /// # Errors
    ///
    /// Any failure poisons the context and returns one opaque error.
    pub fn check_action(
        &self,
        action: &QualifiedName,
        context: &mut Computation,
        authorize: impl FnOnce(&Self, &QualifiedName, &Step) -> bool,
    ) -> Result<(), Unavailable> {
        context.checked(|context| {
            let allowed = self.actions().get(action).is_some_and(|step| {
                context.observe(&step.flow).is_ok() &&
                    context.current_label().is_ok_and(|flow| {
                        flow.permits_release(&step.destination, &step.purpose)
                    }) &&
                    step.writes.keys().all(|key| {
                        self.ports().get(key).is_some_and(|port| {
                            context
                                .check_write(
                                    &port.flow,
                                    &step.destination,
                                    &step.purpose,
                                )
                                .is_ok()
                        })
                    }) &&
                    authorize(self, action, step)
            });
            allowed.then_some(()).ok_or(Unavailable)
        })
    }
}
