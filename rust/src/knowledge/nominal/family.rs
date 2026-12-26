//! A finite immutable selection over one authenticated nominal universe.

use std::collections::BTreeSet;

use super::{
    ListPosition, ListView, MAX_NAME_BYTES, MAX_POLICY_NAMES, MetadataBudget,
    ObservedList,
};
use crate::authorization::Computation;
use crate::connection::Bounds;
use crate::knowledge::Unavailable;
use crate::shapes::{Error, Requirements, Schema};
use crate::{Name, Ontology, SymbolRef, TypeRef};

/// Required assignment constraints on canonical GOLT element bytes.
#[derive(Clone, Copy, Eq, PartialEq)]
pub enum ListProfile {
    /// Preserve ordinary v1 equality of peeled element and maximum.
    /// This does not admit ordinary instance encodings.
    Legacy,
    /// Permit nominal read covariance and a narrower producer maximum.
    Immutable,
}

/// An additional constraint on every element at this use site.
#[derive(Clone, Copy)]
pub enum Restriction<'a> {
    /// Use the entire declared shape.
    Declared,
    /// Intersect an integer shape with an inclusive interval.
    Integer(i64, i64),
    /// Nonempty subset of tags of the same closed union.
    Tags(&'a [Name]),
}

/// One independently admitted endpoint of a local immutable read.
#[derive(Clone, Copy)]
pub struct Endpoint<'a> {
    /// Exact type before resolving its list and element aliases.
    pub ty: &'a TypeRef,
    /// Compatibility obligations of the issuing profile.
    pub profile: ListProfile,
    /// Further refinement within the nominal lineage.
    pub restriction: Restriction<'a>,
}

enum Allowed<'a> {
    Shape,
    Interval(Bounds),
    Tags(BTreeSet<&'a Name>),
}

impl<'a> Allowed<'a> {
    fn resolve(
        schema: &'a Schema,
        element: &SymbolRef,
        restriction: Restriction<'a>,
    ) -> Result<Self, Error> {
        let name = element.key().name();
        if let Some((lo, hi)) = schema.integer_bounds(name) {
            let (low, high) = match restriction {
                Restriction::Declared => (lo, hi),
                Restriction::Integer(a, b) => (lo.max(a), hi.min(b)),
                Restriction::Tags(_) => return Err(Error::Incompatible),
            };
            return Bounds::new(low, high)
                .map(Self::Interval)
                .ok_or(Error::Incompatible);
        }
        if let Some(variants) = schema.union_variants(name) {
            let tags = match restriction {
                Restriction::Declared => variants.keys().collect(),
                Restriction::Tags(names) => {
                    if names.len() > variants.len() || names.is_empty() {
                        return Err(Error::Incompatible);
                    }
                    let mut tags = BTreeSet::new();
                    for tag in names {
                        if tag.as_str().len() > MAX_NAME_BYTES ||
                            !variants.contains_key(tag) ||
                            !tags.insert(tag)
                        {
                            return Err(Error::Incompatible);
                        }
                    }
                    tags
                },
                Restriction::Integer(..) => return Err(Error::Incompatible),
            };
            return Ok(Self::Tags(tags));
        }
        match restriction {
            Restriction::Declared => Ok(Self::Shape),
            _ => Err(Error::Incompatible),
        }
    }

    fn covers(&self, source: &Self) -> bool {
        match (self, source) {
            (Self::Shape, Self::Shape) => true,
            (Self::Interval(a), Self::Interval(b)) => a.covers(*b),
            (Self::Tags(a), Self::Tags(b)) => b.is_subset(a),
            _ => false,
        }
    }

    fn accepts(&self, value: &serde_json::Value) -> bool {
        match self {
            Self::Shape => true,
            Self::Interval(bounds) => {
                value.as_i64().is_some_and(|n| bounds.contains(n))
            },
            Self::Tags(tags) => value
                .get("tag")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|tag| {
                    tags.iter().any(|name| name.as_str() == tag)
                }),
        }
    }
}

struct Branch<'a> {
    slot: &'a Name,
    view: ListView<'a>,
    source: Allowed<'a>,
    target: Allowed<'a>,
}

/// A closed, ordered choice of compatible immutable sources. Authenticate
/// the complete roster and selector independently before any observation.
pub struct ReadFamily<'a> {
    branches: Vec<Branch<'a>>,
    requirements: Requirements,
    aliases: BTreeSet<&'a SymbolRef>,
}

impl<'a> ReadFamily<'a> {
    /// Check all producers against one destination in a single admitted
    /// schema. Charge repeated destination policies at every comparison.
    ///
    /// # Errors
    ///
    /// Requires 1 through 32 distinct local slots, valid ListView contracts,
    /// nonempty refinements, full nominal inclusion and at most 512 policy
    /// names before joins and 512 distinct alias keys.
    pub fn check(
        schema: &'a Schema,
        module: &'a Ontology,
        inputs: &[(&'a Name, Endpoint<'a>)],
        output: Endpoint<'a>,
    ) -> Result<Self, Error> {
        if !(1..=32).contains(&inputs.len()) {
            return Err(Error::Limit);
        }
        let mut budget = MetadataBudget::new();
        let mut slots = BTreeSet::new();
        let mut aliases = BTreeSet::new();
        let mut requirements = Requirements::default();
        let mut branches = Vec::with_capacity(inputs.len());
        for &(slot, input) in inputs {
            if slot.as_str().len() > MAX_NAME_BYTES || !slots.insert(slot) {
                return Err(Error::Reference);
            }
            let view = ListView::check_with_budget(
                schema,
                module,
                input.ty,
                output.ty,
                ListPosition::Read,
                &mut budget,
            )?;
            if (input.profile == ListProfile::Legacy ||
                output.profile == ListProfile::Legacy) &&
                (view.source.maximum != view.target.maximum ||
                    view.element() != view.consumer_element())
            {
                return Err(Error::Incompatible);
            }
            let source =
                Allowed::resolve(schema, view.element(), input.restriction)?;
            let target = Allowed::resolve(
                schema,
                view.consumer_element(),
                output.restriction,
            )?;
            if !target.covers(&source) {
                return Err(Error::Incompatible);
            }
            for alias in &view.aliases {
                aliases.insert(*alias);
                if aliases.len() > MAX_POLICY_NAMES {
                    return Err(Error::Limit);
                }
            }
            requirements = requirements.join(view.requirements());
            branches.push(Branch {
                slot,
                view,
                source,
                target,
            });
        }
        Ok(Self {
            branches,
            requirements,
            aliases,
        })
    }

    /// All obligations of every eligible branch, including unused ones.
    #[must_use]
    pub const fn requirements(&self) -> &Requirements {
        &self.requirements
    }

    /// Pinned alias declarations whose authorities remain mandatory.
    pub fn aliases(&self) -> impl Iterator<Item = &SymbolRef> {
        self.aliases.iter().copied()
    }

    /// Observe the entire authorized floor before dispatch. The caller
    /// authenticates the selector, checks current permissions and retains
    /// the resulting dependencies for fresh release checks.
    ///
    /// # Errors
    ///
    /// Any failed check poisons the computation. The ListView limits of
    /// 4,096 elements and 65,536 bytes apply to the selected list.
    pub fn observe<'b>(
        &'b self,
        context: &mut Computation,
        slot: &Name,
        aliases: &'b BTreeSet<SymbolRef>,
        history: &Requirements,
        values: &'b [&'b [u8]],
    ) -> Result<FamilyObservation<'b>, Unavailable> {
        context.checked(|context| {
            if !self
                .branches
                .iter()
                .all(|branch| branch.view.retains(aliases, history))
            {
                return Err(Unavailable);
            }
            MetadataBudget::new()
                .flow(context.current_label().map_err(|_| Unavailable)?)
                .map_err(|_| Unavailable)?;
            context.observe(&history.flow).map_err(|_| Unavailable)?;
            let branch = self
                .branches
                .iter()
                .find(|branch| branch.slot == slot)
                .ok_or(Unavailable)?;
            let observed =
                branch.view.observe(context, aliases, history, values)?;
            for bytes in observed.values() {
                let value =
                    serde_json::from_slice(bytes).map_err(|_| Unavailable)?;
                if !branch.source.accepts(&value) ||
                    !branch.target.accepts(&value)
                {
                    return Err(Unavailable);
                }
            }
            Ok(FamilyObservation {
                family: self,
                slot: branch.slot,
                observed,
            })
        })
    }
}

/// A validated selection that preserves the entire roster and chosen slot.
pub struct FamilyObservation<'a> {
    family: &'a ReadFamily<'a>,
    slot: &'a Name,
    observed: ObservedList<'a>,
}

impl FamilyObservation<'_> {
    /// Checked roster including the unselected sources.
    #[must_use]
    pub const fn family(&self) -> &ReadFamily<'_> {
        self.family
    }

    /// The exact producer slot selected within this roster.
    #[must_use]
    pub const fn slot(&self) -> &Name {
        self.slot
    }

    /// Original canonical elements, nominal view and retained guards.
    #[must_use]
    pub const fn observed(&self) -> &ObservedList<'_> {
        &self.observed
    }
}
