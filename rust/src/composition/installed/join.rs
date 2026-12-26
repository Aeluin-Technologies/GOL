//! Bounded, read-only products over a closed set of installed producers.
//!
//! The key is the occurrence envelope's nominal integer field. Matching
//! requires exact key identity and equal event time within a half-open
//! window. All slots are mandatory. There is no implicit latest selection,
//! equality rewriting, partial window, payload conversion or effect.
//!
//! The host authenticates the implementation and installation revisions,
//! complete occurrence manifests and seals at a single cut. It binds these
//! to the exact contract, tenant, authority and installation before transfer.
//! The checker cannot establish that an external source told the truth.

use std::collections::BTreeSet;
use std::num::NonZeroU64;

use super::{Error, InstalledPlan, analysis};
use crate::authorization::Computation;
use crate::composition::encoding;
use crate::knowledge::{Cut, Interval, Unavailable, ValidAt};
use crate::shapes::{Requirements, Schema};
use crate::{Name, QualifiedName};

mod additive;
mod product;
mod transform;

pub use additive::{AdditiveUnion, UnionResult};
pub use transform::{
    ForeignInvocation, ForeignProposal, RecordBatch, RecordTransform,
    VerifiedForeign,
};

const MAX_COLUMNS: usize = 16;
const MAX_ROWS: usize = 4096;
const MAX_PRODUCTS: usize = 4096;
const MAX_PAYLOAD_BYTES: usize = 1_048_576;

/// Cardinality per exact (key, event time) on one input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Multiplicity {
    /// Reject duplicate keys at the same tick, even on unmatched inputs.
    Functional,
    /// Preserve all occurrences and enumerate the full matching product.
    Many,
}

/// One named read port, directly written by the specified installed action.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Slot {
    /// Qualified action that must own the write.
    pub producer: QualifiedName,
    /// Exactly named output and read port, without import aliases.
    pub port: QualifiedName,
    /// Admitted number of occurrences per group.
    pub multiplicity: Multiplicity,
}

/// An authenticated occurrence. Identity is scoped by the source snapshot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Occurrence {
    /// Stable source ordinal. Retries must be reconciled before admission.
    pub id: NonZeroU64,
    /// Value of the declared nominal key field.
    pub key: i64,
    /// Event time on the shared window timeline.
    pub tick: ValidAt,
    /// Canonical GOL value under the exact producer shape.
    pub value: Vec<u8>,
}

/// One complete, independently authenticated producer snapshot. The host
/// must bind the seal to these exact rows, including a zero-count manifest.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Contribution {
    /// Globally scoped installation revision bound by the seal.
    pub installation: QualifiedName,
    /// Producer action bound by the seal.
    pub producer: QualifiedName,
    /// Physical assignment is resolved by this logical port.
    pub port: QualifiedName,
    /// Exact producer type in the installed schema.
    pub shape: Name,
    /// Nominal envelope key type in that same schema.
    pub key_type: Name,
    /// Exact covered event window.
    pub window: Interval,
    /// Recording cutoff of the complete manifest.
    pub cut: Cut,
    /// Exclusive completeness frontier on the event timeline.
    pub frontier: ValidAt,
    /// Authenticated count before transfer.
    pub count: usize,
    /// All input history, including controls and absence decisions.
    pub history: Requirements,
    /// Complete occurrences, in arbitrary order.
    pub rows: Vec<Occurrence>,
}

impl Contribution {
    fn preflight(
        &self,
        payload: &mut usize,
        metadata: &mut usize,
    ) -> Result<(), Error> {
        for row in &self.rows {
            *payload =
                payload.checked_sub(row.value.len()).ok_or(Error::Limit)?;
        }
        charge_history(&self.history, metadata)
    }
}

fn charge_history(
    history: &Requirements,
    metadata: &mut usize,
) -> Result<(), Error> {
    let flow = &history.flow;
    for name in history
        .obligations
        .iter()
        .chain(&flow.compartments)
        .chain(flow.destinations.iter().flatten())
        .chain(flow.purposes.iter().flatten())
    {
        super::charge(name, metadata)?;
    }
    Ok(())
}

/// Exact-time inner join for a read-only installed consumer. Supports
/// 2–16 slots, 4,096 total rows, 1 MiB of payloads and 4,096 products.
/// Slot port and history names share 64 KiB including one separator per
/// name and are individually capped at 128 bytes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InnerJoin {
    /// Installed action with exactly these reads and no writes.
    pub consumer: QualifiedName,
    /// Required input slots in output column order.
    pub slots: Vec<Slot>,
    /// Common integer refinement for correlation, with all its guards.
    pub key_type: Name,
    /// Exact event interval covered by every seal.
    pub window: Interval,
    /// Common recording cutoff.
    pub cut: Cut,
    /// Positive maximum of rows admitted across all inputs, including misses.
    pub row_limit: usize,
    /// Positive maximum of products admitted across all matching groups.
    pub product_limit: usize,
}

/// Verified in-memory products. Their use requires the complete inherited
/// obligations and a fresh host decision before any transfer or effect.
pub struct Joined<'a> {
    installed: &'a InstalledPlan,
    contract: &'a InnerJoin,
    columns: Vec<&'a Contribution>,
    products: Vec<Vec<&'a Occurrence>>,
    requirements: Requirements,
}

impl<'a> Joined<'a> {
    /// Original immutable consumer contract and installed roster.
    pub fn binding(&self) -> (&InnerJoin, &InstalledPlan) {
        (self.contract, self.installed)
    }

    /// Producer tags and manifests in declared column order.
    pub fn columns(&self) -> &[&'a Contribution] {
        &self.columns
    }

    /// Products ordered by key, event time, then source ordinals in slot
    /// order.
    pub fn products(&self) -> &[Vec<&'a Occurrence>] {
        &self.products
    }

    /// Whole-result requirements, including empty and unmatched sources.
    pub fn requirements(&self) -> &Requirements {
        &self.requirements
    }
}

impl InnerJoin {
    /// Checks the installed bindings and complete manifests, constructs
    /// products, then checks cardinality, membership and order independently.
    /// The caller must pass the current authenticated installation and
    /// include prior context dependencies in the histories. The callback
    /// must authenticate this entire invocation, including the exact inputs,
    /// before value inspection and again after verification. It grants no
    /// effect. Keep the result inside the authorized computation.
    ///
    /// # Errors
    ///
    /// Any failed admission, quota, type, seal, flow, product or current
    /// authority check poisons the computation and returns one opaque error.
    pub fn evaluate<'a>(
        &'a self,
        installed: &'a InstalledPlan,
        schema: &Schema,
        inputs: &'a [Contribution],
        context: &mut Computation,
        mut authorize: impl FnMut(
            &Self,
            &InstalledPlan,
            &[Contribution],
            &Requirements,
        ) -> bool,
    ) -> Result<Joined<'a>, Unavailable> {
        context.checked(|context| {
            let columns = self
                .bind(installed, schema, inputs)
                .map_err(|_| Unavailable)?;
            let requirements =
                self.observe(installed, schema, &columns, context)?;
            if !authorize(self, installed, inputs, &requirements) {
                return Err(Unavailable);
            }
            self.validate(schema, &columns).map_err(|_| Unavailable)?;
            let products = product::build(&columns, self.product_limit)
                .map_err(|_| Unavailable)?;
            product::verify(self, &columns, &products)
                .map_err(|_| Unavailable)?;
            if !authorize(self, installed, inputs, &requirements) {
                return Err(Unavailable);
            }
            Ok(Joined {
                installed,
                contract: self,
                columns,
                products,
                requirements,
            })
        })
    }

    fn bind<'a>(
        &self,
        installed: &InstalledPlan,
        schema: &Schema,
        inputs: &'a [Contribution],
    ) -> Result<Vec<&'a Contribution>, Error> {
        if !(2..=MAX_COLUMNS).contains(&self.slots.len()) ||
            !(1..=MAX_ROWS).contains(&self.row_limit) ||
            !(1..=MAX_PRODUCTS).contains(&self.product_limit)
        {
            return Err(Error::Limit);
        }
        let consumer = installed
            .actions
            .get(&self.consumer)
            .ok_or(Error::Binding)?;
        if inputs.len() != self.slots.len() ||
            consumer.reads.len() != inputs.len() ||
            !consumer.writes.is_empty() ||
            installed.contract.schema != encoding::pin(Some(schema))? ||
            self.key_type.as_str() == "i64" ||
            !schema.assignable(self.key_type.as_str(), "i64")
        {
            return Err(Error::Contract);
        }
        let mut columns = Vec::new();
        let mut producers = BTreeSet::new();
        let mut objects = BTreeSet::new();
        let mut remaining = self.row_limit;
        let mut payload = MAX_PAYLOAD_BYTES;
        let mut metadata = crate::composition::source::MAX_BYTES;
        for slot in &self.slots {
            super::charge(&slot.port, &mut metadata)?;
            let input = inputs
                .iter()
                .find(|input| input.port == slot.port)
                .ok_or(Error::Binding)?;
            let object = installed
                .binding
                .ports
                .get(&slot.port)
                .ok_or(Error::Binding)?;
            let writer = installed
                .actions
                .get(&slot.producer)
                .ok_or(Error::Binding)?;
            if !objects.insert(object) ||
                !producers.insert(&slot.producer) ||
                !consumer.reads.contains_key(&slot.port) ||
                !consumer.predecessors.contains(&slot.producer) ||
                writer.writes.get(&slot.port) != Some(&input.shape) ||
                input.producer != slot.producer ||
                installed.installation(&slot.producer) !=
                    Some(&input.installation) ||
                input.key_type != self.key_type
            {
                return Err(Error::Binding);
            }
            if input.window != self.window ||
                input.cut != self.cut ||
                input.frontier < self.window.bounds().1 ||
                input.rows.len() != input.count
            {
                return Err(Error::Binding);
            }
            remaining =
                remaining.checked_sub(input.count).ok_or(Error::Limit)?;
            input.preflight(&mut payload, &mut metadata)?;
            columns.push(input);
        }
        Ok(columns)
    }

    fn observe(
        &self,
        installed: &InstalledPlan,
        schema: &Schema,
        columns: &[&Contribution],
        context: &mut Computation,
    ) -> Result<Requirements, Unavailable> {
        let step = installed.actions.get(&self.consumer).ok_or(Unavailable)?;
        let key = schema
            .requirements(self.key_type.as_str())
            .map_err(|_| Unavailable)?;
        context.observe(&step.flow).map_err(|_| Unavailable)?;
        let mut result = Requirements {
            flow: context.current_label().map_err(|_| Unavailable)?.clone(),
            obligations: step.obligations.clone(),
        };
        for floor in std::iter::once(key)
            .chain(columns.iter().map(|column| &column.history))
        {
            analysis::observe(
                &mut result.flow,
                &mut result.obligations,
                &floor.flow,
                &floor.obligations,
            )
            .map_err(|_| Unavailable)?;
        }
        context.observe(&result.flow).map_err(|_| Unavailable)?;
        if !result
            .flow
            .permits_release(&step.destination, &step.purpose)
        {
            return Err(Unavailable);
        }
        Ok(result)
    }

    fn validate(
        &self,
        schema: &Schema,
        columns: &[&Contribution],
    ) -> Result<(), Error> {
        for (slot, input) in self.slots.iter().zip(columns) {
            let mut ids = BTreeSet::new();
            let mut groups = BTreeSet::new();
            for row in &input.rows {
                if !ids.insert(row.id) ||
                    !self.window.contains(row.tick) ||
                    (slot.multiplicity == Multiplicity::Functional &&
                        !groups.insert((row.key, row.tick)))
                {
                    return Err(Error::Conflict);
                }
                schema
                    .validate(
                        self.key_type.as_str(),
                        row.key.to_string().as_bytes(),
                    )
                    .map_err(|_| Error::Contract)?;
                schema
                    .validate(input.shape.as_str(), &row.value)
                    .map_err(|_| Error::Contract)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod installed_join;
