//! Direct integer port compatibility and guarded positive queries.
//!
//! The trusted host must authenticate contracts, include every observed
//! dependency and isolate any external solver. These checks do not commit
//! effects or grant permission to access another tenant.

use crate::authorization::{Computation, Flow};
use crate::deduction::{Atom, Engine, Scope, Snapshot, verify};
use crate::grounding::Dictionary;
use crate::knowledge::Unavailable;
use crate::{QualifiedName, SymbolRef, knowledge_kernel};

/// Inhabited, closed interval of canonical signed integer values.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Bounds {
    low: i64,
    high: i64,
}

impl Bounds {
    /// Returns no refinement for an empty interval.
    #[must_use]
    pub fn new(low: i64, high: i64) -> Option<Self> {
        (low <= high).then_some(Self { low, high })
    }

    /// Checks membership without subtraction or widening.
    #[must_use]
    pub fn contains(self, value: i64) -> bool {
        self.covers(Self {
            low: value,
            high: value,
        })
    }

    /// Every possible producer value must satisfy this consumer.
    #[must_use]
    pub fn covers(self, producer: Self) -> bool {
        knowledge_kernel::covers(
            self.low,
            self.high,
            producer.low,
            producer.high,
        )
    }
}

/// A version-pinned scalar port. An explicit unit is required even for ratios.
pub struct Port {
    /// Nominal property, including quantity kind and point or difference.
    pub meaning: SymbolRef,
    /// Exact unit and scale definition.
    pub unit: SymbolRef,
    /// Temporal interpretation including clock and precision.
    pub time: SymbolRef,
    /// Canonical encoding profile.
    pub representation: SymbolRef,
    /// Numeric guarantee or input requirement.
    pub bounds: Bounds,
    /// Authenticated value or storage label.
    pub flow: Flow,
}

/// Required release context for a direct, lossless edge.
pub struct Connection {
    /// Business use admitted by all labels.
    pub purpose: QualifiedName,
    /// Exact release destination.
    pub destination: QualifiedName,
}

impl Connection {
    /// Checks static compatibility only. Recheck actual values and controls
    /// at runtime and obtain fresh authorization before committing.
    #[must_use]
    pub fn accepts(
        &self,
        producer: &Port,
        consumer: &Port,
        control: &Flow,
    ) -> bool {
        let observed = producer.flow.join(control);
        producer.meaning == consumer.meaning &&
            producer.time == consumer.time &&
            producer.unit == consumer.unit &&
            producer.representation == consumer.representation &&
            consumer.bounds.covers(producer.bounds) &&
            consumer.flow.dominates(&observed) &&
            observed.permits_release(&self.destination, &self.purpose) &&
            consumer
                .flow
                .permits_release(&self.destination, &self.purpose)
    }
}

/// Independent host decisions before read and before returning an answer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Stage {
    /// Established before the engine sees the partition.
    Read,
    /// All observed obligations must still hold after replay.
    Release,
}

/// Positive entailment in a complete authorized snapshot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Answer {
    /// The finite program derives the queried tuple.
    Derived,
    /// The program lacks a derivation. This does not refute the tuple.
    Undetermined,
}

/// Whole-partition guard, including the labels of absence and control.
pub struct Query<'a> {
    /// Typed proposition dictionary authenticated under the program pin.
    pub dictionary: &'a Dictionary,
    /// Independent, authenticated database for certificate replay.
    pub snapshot: &'a Snapshot,
    /// Upper bound for all facts, alternatives and absence in this partition.
    pub partition: &'a Flow,
    /// Rules, dictionary and engine selection.
    pub program: &'a Flow,
    /// Query, selection and other branch predicates.
    pub control: &'a Flow,
    /// Label of the intended result.
    pub sink: &'a Flow,
    /// Requested purpose and destination.
    pub connection: &'a Connection,
}

impl Query<'_> {
    /// Consults the host twice, including on an empty model. The host must
    /// check target membership in the pinned dictionary, bind the principal,
    /// exact database and channel, and reauthorize
    /// the complete history at a consistent revision per decision and return
    /// the approved scope. No result or permission is cached.
    ///
    /// # Errors
    ///
    /// Denial, stale scope, failed replay and label errors poison the context
    /// and return one opaque error. Suppress engine diagnostics outside it.
    pub fn answer(
        &self,
        context: &mut Computation,
        target: Atom,
        engine: &dyn Engine,
        mut authorize: impl FnMut(Stage, (&Self, Atom)) -> Option<Scope>,
    ) -> Result<Answer, Unavailable> {
        context.checked(|context| {
            let result = (|| {
                for label in [self.partition, self.program, self.control] {
                    context.observe(label).ok()?;
                }
                context
                    .check_write(
                        self.sink,
                        &self.connection.destination,
                        &self.connection.purpose,
                    )
                    .ok()?;
                if authorize(Stage::Read, (self, target))? !=
                    self.snapshot.scope()
                {
                    return None;
                }
                if !self.dictionary.covers(self.snapshot, target) {
                    return None;
                }
                let certificate = engine.derive(self.snapshot).ok()?;
                let model = verify(self.snapshot, &certificate).ok()?;
                if authorize(Stage::Release, (self, target))? !=
                    self.snapshot.scope()
                {
                    return None;
                }
                Some(if model.contains(target) {
                    Answer::Derived
                } else {
                    Answer::Undetermined
                })
            })();
            result.ok_or(Unavailable)
        })
    }
}
