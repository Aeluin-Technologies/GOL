//! Authorized, identity-preserving reads of admitted scientific results.
//! A successful read does not validate the underlying scientific method.

use std::collections::BTreeSet;

use super::nominal::MetadataBudget;
use super::{
    Dependency, Gate, Identity, ListPosition, ListView, ObservedList,
    Partition, Reviewed, ScientificContract, Unavailable,
};
use crate::authorization::Computation;
use crate::connection::Stage;

/// A checked immutable read between two independently admitted contracts.
/// The original list view owns all shape and alias checks.
pub struct ScientificRead<'a> {
    source: &'a ScientificContract,
    target: &'a ScientificContract,
    view: &'a ListView<'a>,
}

impl<'a> ScientificRead<'a> {
    /// Checks exact forwarding or a nominal immutable upcast in one
    /// authenticated schema, retaining the original producer and guards.
    ///
    /// # Errors
    ///
    /// Rejects writing, mismatched kinds, subjects or endpoint types and
    /// conflicting declarations for a single contract identity.
    pub fn check(
        source: &'a ScientificContract,
        target: &'a ScientificContract,
        view: &'a ListView<'a>,
    ) -> Result<Self, Unavailable> {
        if view.position() != ListPosition::Read ||
            source.kind() != target.kind() ||
            source.subject() != target.subject() ||
            source.payload() != view.element() ||
            target.payload() != view.consumer_element() ||
            (source.key() == target.key() && source != target)
        {
            return Err(Unavailable);
        }
        Ok(Self {
            source,
            target,
            view,
        })
    }

    /// Original and receiving declarations, in that order.
    #[must_use]
    pub const fn endpoints(
        &self,
    ) -> (&ScientificContract, &ScientificContract) {
        (self.source, self.target)
    }

    /// Exact immutable view including transitive shape requirements.
    #[must_use]
    pub const fn view(&self) -> &ListView<'a> {
        self.view
    }
}

/// A distinct immutable source occurrence and all its authority obligations.
/// Identical bytes at two locations require separate occurrence commitments.
pub struct ScientificRoot<'a> {
    /// Nonzero issuer-scoped occurrence commitment in the sealed run.
    pub occurrence: [u8; 32],
    /// Live authority and flow for this root and its prior dependencies.
    pub dependency: &'a Dependency,
}

/// Already authorized result and its authenticated run manifest. The issuer
/// binds the exact producer, concrete payload, all aliases, model, input
/// order, cut, population, assumptions, uncertainty, diagnostics, inference
/// mode and complete root roster to the seal. The host checks any proof,
/// calibration or numerical contract before admitting the result.
pub struct ScientificInput<'a> {
    /// Original contract, established independently of the read request.
    pub producer: &'a ScientificContract,
    /// Exactly one original canonical result under the checked view.
    pub payload: &'a ObservedList<'a>,
    /// Stable issuer-scoped execution identity.
    pub run: &'a Identity,
    /// Full run dependency, including shape guards and lineage at this cut.
    pub seal: &'a Dependency,
    /// Independent root count from the authenticated manifest.
    pub expected_roots: u32,
    /// Distinct roots in manifest order. This implies no independence.
    pub roots: &'a [ScientificRoot<'a>],
}

/// An identity-preserving read. Keep the enclosing review together with
/// the original run and dependencies and reauthorize before any further use.
pub struct ScientificTransfer<'a> {
    read: &'a ScientificRead<'a>,
    input: &'a ScientificInput<'a>,
}

impl ScientificTransfer<'_> {
    /// Both contracts and all checked nominal guard obligations.
    #[must_use]
    pub const fn read(&self) -> &ScientificRead<'_> {
        self.read
    }

    /// Original run, evidence, identities and bytes, unchanged.
    #[must_use]
    pub const fn input(&self) -> &ScientificInput<'_> {
        self.input
    }
}

impl ScientificRead<'_> {
    /// Rechecks the run, all roots and control before reading and before
    /// release. The control covers the exact route, source and destination
    /// contracts. No result kind becomes a truth value through this operation.
    ///
    /// The host authenticates expected independently of candidate, including
    /// its run and ordered roots. Both must reference the same interned
    /// payload, seal and dependency handles. Reconstructed handles require
    /// fresh admission. Only the authenticated manifest is returned.
    ///
    /// # Errors
    ///
    /// Poison on mismatched scope, weak flow, denial, missing or duplicate
    /// roots, a different producer or view, or more than 512 aggregate flow
    /// names. This finite read profile requires 1 through 4,096 roots.
    pub fn observe<'a>(
        &'a self,
        gate: &Gate<'_>,
        context: &mut Computation,
        expected: &'a ScientificInput<'a>,
        candidate: &ScientificInput<'_>,
        authorize: impl FnMut(Stage, &BTreeSet<[u8; 32]>) -> Option<Partition>,
    ) -> Result<Reviewed<ScientificTransfer<'a>>, Unavailable> {
        context.checked(|context| {
            if !(1..=4096).contains(&expected.roots.len()) ||
                candidate.roots.len() != expected.roots.len()
            {
                return Err(Unavailable);
            }
            let dependencies = std::iter::once(expected.seal)
                .chain(expected.roots.iter().map(|root| root.dependency));
            MetadataBudget::preflight(
                context,
                gate.control,
                dependencies.clone(),
            )?;
            if !expected
                .seal
                .flow
                .dominates(&expected.payload.requirements().flow)
            {
                return Err(Unavailable);
            }
            gate.review(context, dependencies, authorize, || {
                self.check_input(expected)?;
                expected.verify_candidate(candidate)?;
                Ok(ScientificTransfer {
                    read: self,
                    input: expected,
                })
            })
        })
    }

    fn check_input(
        &self,
        input: &ScientificInput<'_>,
    ) -> Result<(), Unavailable> {
        if input.producer != self.source ||
            !std::ptr::eq(input.payload.view(), self.view) ||
            input.payload.values().len() != 1 ||
            usize::try_from(input.expected_roots)
                .map_err(|_| Unavailable)? !=
                input.roots.len()
        {
            return Err(Unavailable);
        }
        let mut seen = BTreeSet::new();
        for root in input.roots {
            if root.occurrence == [0; 32] || !seen.insert(root.occurrence) {
                return Err(Unavailable);
            }
        }
        Ok(())
    }
}

impl ScientificInput<'_> {
    fn verify_candidate(
        &self,
        candidate: &ScientificInput<'_>,
    ) -> Result<(), Unavailable> {
        if self.run != candidate.run ||
            self.producer != candidate.producer ||
            !std::ptr::eq(self.payload, candidate.payload) ||
            !std::ptr::eq(self.seal, candidate.seal) ||
            self.expected_roots != candidate.expected_roots ||
            !self.roots.iter().zip(candidate.roots).all(
                |(expected, actual)| {
                    expected.occurrence == actual.occurrence &&
                        std::ptr::eq(expected.dependency, actual.dependency)
                },
            )
        {
            return Err(Unavailable);
        }
        Ok(())
    }
}
