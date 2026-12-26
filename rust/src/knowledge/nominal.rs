//! Finite in-memory list views over ground GOLT names in one GOL module.
//! No syntax, legacy assignability rule or archive capability changes here.

use std::collections::BTreeSet;
use std::num::NonZeroU32;

use crate::authorization::Flow;
use crate::shapes::{Error, Requirements, Schema};
use crate::{Declaration, Ontology, SymbolRef, TransferConstraint, TypeRef};

/// Access required by a new list use site.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ListPosition {
    /// Immutable observation permits nominal covariance.
    Read,
    /// Mutation requires an identical contract, including all alias keys.
    Write,
}

/// A checked use site under the caller's authenticated project and profile.
/// Keep the exact module, alias contracts and both type expressions alive.
/// This judgment grants no access and cannot be serialized as evidence.
pub struct ListView<'a> {
    schema: &'a Schema,
    module: &'a Ontology,
    producer: &'a TypeRef,
    consumer: &'a TypeRef,
    position: ListPosition,
    source: List<'a>,
    target: List<'a>,
    aliases: BTreeSet<&'a SymbolRef>,
    requirements: Requirements,
}

struct List<'a> {
    element: &'a SymbolRef,
    maximum: NonZeroU32,
}

impl<'a> ListView<'a> {
    /// Checks one bounded list of named elements at each endpoint. Resolve
    /// aliases on the list and element before checking nominal ancestry.
    /// The caller authenticates the enclosing project and its single types
    /// block together. Only local, unambiguous declarations are supported.
    ///
    /// # Errors
    ///
    /// Rejects stale pins, unsupported wrappers, ambiguous names, cycles,
    /// unresolved local flows, more than 128 aliases per endpoint and
    /// variance violations. No alias expansion generates new types.
    pub fn check(
        schema: &'a Schema,
        module: &'a Ontology,
        producer: &'a TypeRef,
        consumer: &'a TypeRef,
        position: ListPosition,
    ) -> Result<Self, Error> {
        if schema.module() != module.module() {
            return Err(Error::Reference);
        }
        let mut requirements = Requirements::default();
        let mut aliases = BTreeSet::new();
        let mut resolve = |ty| {
            let mut path = BTreeSet::new();
            let list = resolve_list(
                schema,
                module,
                ty,
                &mut path,
                &mut requirements,
            )?;
            aliases.extend(path);
            Ok::<_, Error>(list)
        };
        let source = resolve(producer)?;
        let target = resolve(consumer)?;
        if source.maximum > target.maximum ||
            !schema.assignable_pinned(source.element, target.element) ||
            (position == ListPosition::Write && producer != consumer)
        {
            return Err(Error::Incompatible);
        }
        Ok(Self {
            schema,
            module,
            producer,
            consumer,
            position,
            source,
            target,
            aliases,
            requirements,
        })
    }

    /// Original producer expression before expansion.
    #[must_use]
    pub const fn producer(&self) -> &TypeRef {
        self.producer
    }

    /// Original destination expression before expansion.
    #[must_use]
    pub const fn consumer(&self) -> &TypeRef {
        self.consumer
    }

    /// Position checked at construction. A read cannot justify a write.
    #[must_use]
    pub const fn position(&self) -> ListPosition {
        self.position
    }

    /// Pinned producer element retained even when scalar bytes lack a tag.
    #[must_use]
    pub const fn element(&self) -> &SymbolRef {
        self.source.element
    }

    /// Every required alias and its original declaration in the pinned module.
    #[must_use]
    pub const fn module(&self) -> &Ontology {
        self.module
    }

    /// Conjunctive dependencies in addition to the GOLT guard names.
    pub fn aliases(&self) -> impl Iterator<Item = &SymbolRef> {
        self.aliases.iter().copied()
    }

    /// Combined static floor, including all possible concrete dispatches.
    #[must_use]
    pub const fn requirements(&self) -> &Requirements {
        &self.requirements
    }

    /// Checks preservation within the same authenticated project. The caller
    /// must separately bind each alias to its live operation and object,
    /// including any access bindings in the original declaration.
    #[must_use]
    pub fn retains(
        &self,
        aliases: &BTreeSet<SymbolRef>,
        history: &Requirements,
    ) -> bool {
        self.aliases().all(|symbol| aliases.contains(symbol)) &&
            self.requirements
                .obligations
                .is_subset(&history.obligations) &&
            history.flow.dominates(&self.requirements.flow)
    }
}

fn resolve_list<'a>(
    schema: &Schema,
    module: &'a Ontology,
    ty: &'a TypeRef,
    path: &mut BTreeSet<&'a SymbolRef>,
    requirements: &mut Requirements,
) -> Result<List<'a>, Error> {
    let mut current = ty;
    let mut maximum = None;
    loop {
        match current {
            TypeRef::List {
                element,
                max_length,
            } if maximum.is_none() => {
                maximum = Some(*max_length);
                current = element;
            },
            TypeRef::Named(symbol) => {
                let name = symbol.key().name().as_str();
                match module.resolve_local(symbol) {
                    Some(Declaration::TypeAlias(alias))
                        if schema.requirements(name).is_err() =>
                    {
                        if !path.insert(symbol) {
                            return Err(Error::Uninhabited);
                        }
                        if path.len() > 128 {
                            return Err(Error::Limit);
                        }
                        if let Some(contract) = alias
                            .security
                            .as_ref()
                            .and_then(|security| security.flow.as_ref())
                        {
                            let flow = alias_flow(module, contract)?;
                            requirements.flow = requirements.flow.join(&flow);
                        }
                        current = &alias.target;
                    },
                    None if schema.assignable_pinned(symbol, symbol) => {
                        *requirements =
                            requirements.join(schema.requirements(name)?);
                        return Ok(List {
                            element: symbol,
                            maximum: maximum.ok_or(Error::Incompatible)?,
                        });
                    },
                    _ => return Err(Error::Reference),
                }
            },
            _ => return Err(Error::Incompatible),
        }
    }
}

fn alias_flow(
    module: &Ontology,
    contract: &crate::FlowContract,
) -> Result<Flow, Error> {
    let Some(Declaration::IfcLabel(label)) =
        module.resolve_local(&contract.label)
    else {
        return Err(Error::Reference);
    };
    if label.integrity.is_some() {
        return Err(Error::Incompatible);
    }
    let mut flow = Flow::new(label.classification);
    flow.compartments.clone_from(&label.compartments);
    let (destinations, purposes) = match &contract.transfer {
        TransferConstraint::Denied => (BTreeSet::new(), BTreeSet::new()),
        TransferConstraint::Restricted {
            destinations,
            purposes,
        } => (destinations.clone(), purposes.clone()),
    };
    flow.destinations = Some(destinations);
    flow.purposes = Some(purposes);
    Ok(flow)
}

/// Original element bytes and producer identity with all carried restrictions.
/// No authority is cached. Recheck every dependency before subsequent use.
pub struct ObservedList<'a> {
    view: &'a ListView<'a>,
    aliases: &'a BTreeSet<SymbolRef>,
    requirements: Requirements,
    values: &'a [&'a [u8]],
}

impl ObservedList<'_> {
    /// Checked contracts, including the original producer and its aliases.
    #[must_use]
    pub const fn view(&self) -> &ListView<'_> {
        self.view
    }

    /// All alias dependencies including prior history.
    #[must_use]
    pub const fn aliases(&self) -> &BTreeSet<SymbolRef> {
        self.aliases
    }

    /// Full obligations including prior flow and control observations.
    #[must_use]
    pub const fn requirements(&self) -> &Requirements {
        &self.requirements
    }

    /// Unmodified canonical elements, including every concrete tag.
    #[must_use]
    pub const fn values(&self) -> &[&[u8]] {
        self.values
    }
}

impl ListView<'_> {
    /// Checks an already authorized list of canonical GOLT elements in memory.
    /// The caller authenticates the project, profile, alias bindings, history
    /// and bytes together, and checks all permissions before this operation.
    /// No new wire format is implied. Observe the complete floor before even
    /// inspecting length. Cap each batch at 4,096 elements and 65,536 bytes
    /// in addition to the per-element validator budgets.
    ///
    /// # Errors
    ///
    /// Any dropped guard, clearance failure, invalid value or exceeded
    /// budget poisons the computation and returns a single opaque error.
    pub fn observe<'a>(
        &'a self,
        context: &mut crate::authorization::Computation,
        aliases: &'a BTreeSet<SymbolRef>,
        history: &Requirements,
        values: &'a [&'a [u8]],
    ) -> Result<ObservedList<'a>, super::Unavailable> {
        use super::Unavailable;
        context.checked(|context| {
            if !self.retains(aliases, history) {
                return Err(Unavailable);
            }
            context.observe(&history.flow).map_err(|_| Unavailable)?;
            if values.len() > 4096 ||
                u32::try_from(values.len()).map_err(|_| Unavailable)? >
                    self.source.maximum.get()
            {
                return Err(Unavailable);
            }
            let mut remaining = 65_536usize;
            for bytes in values {
                remaining =
                    remaining.checked_sub(bytes.len()).ok_or(Unavailable)?;
                for symbol in [self.source.element, self.target.element] {
                    self.schema
                        .validate(symbol.key().name().as_str(), bytes)
                        .map_err(|_| Unavailable)?;
                }
            }
            let mut requirements = history.clone();
            requirements
                .flow
                .clone_from(context.current_label().map_err(|_| Unavailable)?);
            Ok(ObservedList {
                view: self,
                aliases,
                requirements,
                values,
            })
        })
    }
}
