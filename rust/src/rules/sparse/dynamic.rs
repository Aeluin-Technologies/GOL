//! Ephemeral specialization of one finite carrier. No dynamic GOLD profile.
//! Local names and assignments are destroyed before their review expires.

use std::collections::BTreeSet;
use std::ptr;

use super::{LOGICAL_BYTES, Meter, Polarity, ROWS, SparseProgram, WORK};
use crate::authorization::Computation;
use crate::connection::Stage;
use crate::knowledge::{
    DomainInput, DomainManifest, FiniteDomain, Gate, ListView, Partition,
    Reviewed, Unavailable,
};
use crate::rules::MAX_DOMAIN;

#[cfg(test)]
mod batches;
mod lowering;
mod repair;
#[cfg(test)]
mod tests;

/// A signed tuple over original canonical producer bytes. Bare dictionary
/// ordinals are never accepted as keys.
pub struct ProjectedFact<'a> {
    /// Declared input relation.
    pub predicate: &'a str,
    /// One admitted value per argument, in signature order.
    pub keys: &'a [&'a [u8]],
    /// Explicit evidence channel.
    pub polarity: Polarity,
}

/// One complete, independently admitted snapshot. The host authenticates the
/// program, views, historical controls, cut order and exact source bytes
/// (including empty relations) together before constructing the plan.
#[derive(Clone, Copy)]
pub struct ProjectedCut<'a> {
    /// Previous tenant and snapshot, absent only on the first cut.
    pub predecessor: Option<Partition>,
    /// Current authority, policy, route and all fact dependencies.
    pub gate: &'a Gate<'a>,
    /// Independently authenticated inverse and dictionary authority.
    pub manifest: &'a DomainManifest<'a>,
    /// Exact observed values, guards, ordinals and membership authority.
    pub input: &'a DomainInput<'a>,
    /// Complete set of extensional tuples for this cut.
    pub facts: &'a [ProjectedFact<'a>],
}

/// Independent local expectation for one request. The caller authenticates
/// all fields separately from the supplied cuts. Borrowed identities prevent
/// substituting another collection that happens to use the same dictionary.
pub struct ProjectionPlan<'a> {
    /// Digest of the checked static template before specialization.
    pub program: [u8; 32],
    /// Exact nominal producer, consumer, aliases and source guards.
    pub view: &'a ListView<'a>,
    /// Stable source constants and their canonical producer bytes. Every
    /// constant referenced by a rule must be bound and present at every cut.
    /// Other template members are placeholders, never implied membership.
    pub constants: &'a [(&'a str, &'a [u8])],
    /// Expected complete cuts in causal order, using the original borrows.
    pub cuts: &'a [ProjectedCut<'a>],
}

impl ProjectedCut<'_> {
    fn matches(&self, expected: &Self, view: &ListView<'_>) -> bool {
        self.predecessor == expected.predecessor &&
            ptr::eq(self.gate, expected.gate) &&
            ptr::eq(self.manifest, expected.manifest) &&
            ptr::eq(self.manifest.view, view) &&
            ptr::eq(self.input, expected.input) &&
            ptr::eq(self.facts, expected.facts)
    }
}

impl SparseProgram {
    /// Checks a bounded sequence of fully projected cuts under fresh
    /// admission. Only single-domain templates are supported. Each cut may
    /// have zero through 256 members. Up to 256 cuts share the static
    /// work, allocation and total input row budgets. A compatible binding
    /// may retain checked derivations within this call only. Reassigned
    /// names or keys force a fresh derivation. Every cut replays in full.
    ///
    /// The trusted host authorizes the indexed cut and the union of current
    /// and historical obligations, first around projection, then again around
    /// selective inference and independent replay. Each decision must bind
    /// the authenticated plan, request, ambient history and current route.
    /// Protect all observations, including timing and failure, under these
    /// controls. No model, scope token, wire capability or authority escapes.
    ///
    /// # Errors
    ///
    /// Poison the computation and refuse on any failed check, cancellation,
    /// stale identity, unsupported template, invalid tuple or exhausted
    /// budget.
    pub fn audit_projected(
        &self,
        context: &mut Computation,
        plan: &ProjectionPlan<'_>,
        cuts: &[ProjectedCut<'_>],
        mut authorize: impl FnMut(
            usize,
            Stage,
            &BTreeSet<[u8; 32]>,
        ) -> Option<Partition>,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<(), Unavailable> {
        context.checked(|context| {
            if cuts.is_empty() ||
                cuts.len() > MAX_DOMAIN ||
                plan.cuts.len() != cuts.len() ||
                plan.constants.len() > MAX_DOMAIN ||
                cancelled()
            {
                return Err(Unavailable);
            }
            let mut meter = Meter {
                remaining: WORK,
                bytes: LOGICAL_BYTES,
                cancelled,
            };
            let mut history = Admission::default();
            let mut available = ROWS;
            let mut previous = None;
            for (index, (cut, expected)) in
                cuts.iter().zip(plan.cuts).enumerate()
            {
                meter.charge().map_err(|_| Unavailable)?;
                if !cut.matches(expected, plan.view) {
                    return Err(Unavailable);
                }
                let review = history.admit(
                    context,
                    cut,
                    &mut meter,
                    |stage, obligations| authorize(index, stage, obligations),
                )?;
                if index == 0 &&
                    self.digest().map_err(|_| Unavailable)? != plan.program
                {
                    return Err(Unavailable);
                }
                available = available
                    .checked_sub(cut.facts.len())
                    .ok_or(Unavailable)?;
                previous = Some(
                    self.advance(
                        plan.constants,
                        cut,
                        &review,
                        previous,
                        &mut meter,
                    )
                    .map_err(|_| Unavailable)?,
                );
                if authorize(index, Stage::Release, &history.obligations) !=
                    Some(review.partition())
                {
                    return Err(Unavailable);
                }
                history.reviews.push(review);
            }
            Ok(())
        })
    }
}

#[derive(Default)]
struct Admission<'a> {
    obligations: BTreeSet<[u8; 32]>,
    snapshots: BTreeSet<[u8; 32]>,
    reviews: Vec<Reviewed<FiniteDomain<'a>>>,
}

impl<'a> Admission<'a> {
    /// Hold every review until the history has been checked. The host
    /// reauthorizes the whole obligation union, including retired inputs.
    fn admit(
        &mut self,
        context: &mut Computation,
        cut: &ProjectedCut<'a>,
        meter: &mut Meter<'_>,
        mut decide: impl FnMut(Stage, &BTreeSet<[u8; 32]>) -> Option<Partition>,
    ) -> Result<Reviewed<FiniteDomain<'a>>, Unavailable> {
        let partition = self.check_cut(cut)?;
        let review = cut.gate.project_domain(
            context,
            cut.manifest,
            cut.input,
            |stage, current| {
                self.obligations.extend(current);
                if decide(stage, &self.obligations) != Some(partition) {
                    return None;
                }
                if stage == Stage::Read {
                    let count = cut.manifest.inverse.len();
                    if count > MAX_DOMAIN ||
                        cut.input.ordinals.len() != count ||
                        cut.input.keys.values().len() != count
                    {
                        return None;
                    }
                    // Bound the borrowed inverse, retained flow and ordered
                    // lookup metadata before the projection allocates its map.
                    meter.reserve(131_072, count, 256).ok()?;
                }
                Some(partition)
            },
        )?;
        if review.partition() != partition ||
            decide(Stage::Read, &self.obligations) != Some(partition)
        {
            return Err(Unavailable);
        }
        Ok(review)
    }

    fn check_cut(
        &mut self,
        cut: &ProjectedCut<'_>,
    ) -> Result<Partition, Unavailable> {
        let partition = cut.gate.control.partition();
        let (tenant, snapshot) = partition.commitments();
        if cut.predecessor != self.reviews.last().map(Reviewed::partition) ||
            cut.predecessor
                .is_some_and(|prior| prior.commitments().0 != tenant) ||
            !self.snapshots.insert(snapshot)
        {
            return Err(Unavailable);
        }
        Ok(partition)
    }
}
