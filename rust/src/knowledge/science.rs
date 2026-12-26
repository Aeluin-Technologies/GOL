//! Scientific result contracts bind an epistemic tag and a subject to a
//! nominal payload. A checked read never establishes empirical validity,
//! supplies an assertion, changes an identity or grants an effect.

use std::collections::BTreeSet;

use serde::Deserialize;
use serde::de::value::{Error as DecodeError, StrDeserializer};

use super::nominal::MetadataBudget;
use super::records::Fields;
use super::{
    Dependency, Gate, Identity, ListPosition, ListView, ObservedList,
    Partition, Reviewed, Unavailable,
};
use crate::authorization::Computation;
use crate::connection::Stage;
use crate::instance::InstanceBody;
use crate::{SymbolRef, Version};

/// Closed result vocabulary of gol.science 1.0.0. The independent subject
/// identifies what the result concerns. For example, a certified deduction
/// about a measurement keeps its deduction tag throughout any read.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
pub enum ResultKind {
    /// An admitted observation under its original procedure.
    Observation,
    /// An explicit claim, subject to separate basis and attitude checks.
    Assertion,
    /// A conclusion with separately verified certificate and premises.
    Deduction,
    /// Similarity or ranking under a pinned metric.
    Association,
    /// A probability under a specified outcome and conditioning model.
    Probability,
    /// A proposed identity assignment.
    IdentityHypothesis,
    /// A proposed relation occurrence with role bindings.
    RelationHypothesis,
    /// A decision under an explicit loss and policy.
    Decision,
    /// A forecast under its recorded information set.
    Prediction,
    /// A proposed causal mechanism.
    Mechanism,
    /// An intervention specification without an execution grant.
    Intervention,
    /// Identification status for a specified estimand.
    Identification,
    /// A bound under the stated assumptions.
    Bound,
    /// An estimate for a separately identified target.
    Estimate,
    /// A simulated outcome under an explicit regime.
    Simulation,
    /// A declared abstention without a numeric substitute.
    Abstention,
}

/// Checked projection of a flat gol.science ResultContract entity.
#[derive(Eq, PartialEq)]
pub struct ScientificContract {
    key: SymbolRef,
    subject: SymbolRef,
    payload: SymbolRef,
    kind: ResultKind,
}

impl ScientificContract {
    /// Decodes a contract after the host authenticates the definition and
    /// validates all fields and attached evidence. A symbol pin alone
    /// cannot authenticate the module bytes.
    ///
    /// # Errors
    ///
    /// Rejects a different standard declaration or version, unknown kind,
    /// extra or missing fields, malformed pins and unbounded identifiers.
    pub fn decode(
        declaration: &SymbolRef,
        body: &InstanceBody,
    ) -> Result<Self, Unavailable> {
        if declaration.key().ontology() !=
            &"gol.science".parse().map_err(|_| Unavailable)? ||
            declaration.version() != &Version::new(1, 0, 0) ||
            declaration.key().name().as_str() != "ResultContract"
        {
            return Err(Unavailable);
        }
        let fields = Fields::new(body, 10)?;
        let kind = ResultKind::deserialize(
            StrDeserializer::<DecodeError>::new(fields.text("kind")?),
        )
        .map_err(|_| Unavailable)?;
        Ok(Self {
            key: fields.symbol(
                "contractModule",
                "contractVersion",
                "contractName",
            )?,
            subject: fields.symbol(
                "subjectModule",
                "subjectVersion",
                "subjectName",
            )?,
            payload: fields.symbol(
                "payloadModule",
                "payloadVersion",
                "payloadName",
            )?,
            kind,
        })
    }

    /// Exact declaration key in the authenticated contract registry.
    #[must_use]
    pub const fn key(&self) -> &SymbolRef {
        &self.key
    }

    /// Pinned subject of discourse, independent of how it was obtained.
    #[must_use]
    pub const fn subject(&self) -> &SymbolRef {
        &self.subject
    }

    /// Nominal element accepted under this contract.
    #[must_use]
    pub const fn payload(&self) -> &SymbolRef {
        &self.payload
    }

    /// Result category preserved through direct reads.
    #[must_use]
    pub const fn kind(&self) -> ResultKind {
        self.kind
    }
}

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
            source.kind != target.kind ||
            source.subject != target.subject ||
            source.payload() != view.element() ||
            target.payload() != view.consumer_element() ||
            (source.key == target.key && source != target)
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
