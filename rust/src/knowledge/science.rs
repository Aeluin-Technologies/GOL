//! Scientific result contracts bind an epistemic tag and a subject to a
//! nominal payload. Decoding never establishes empirical validity,
//! supplies an assertion, changes an identity or grants an effect.

use serde::Deserialize;
use serde::de::value::{Error as DecodeError, StrDeserializer};

use super::Unavailable;
use super::records::Fields;
use crate::instance::InstanceBody;
use crate::{SymbolRef, Version};

/// Closed result vocabulary of gol.science 1.0.0. The independent subject
/// identifies what the result concerns. For example, a certified deduction
/// about a measurement keeps its deduction tag throughout any read.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
pub enum ResultKind {
    /// An observation under its original procedure.
    Observation,
    /// An explicit claim, subject to separate basis and attitude checks.
    Assertion,
    /// A conclusion requiring independent certificate and premise checks.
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
    /// validates all fields and attached evidence. Retain provenance
    /// externally. A pin alone cannot authenticate the module bytes.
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

    /// Declared category, independent of payload type.
    #[must_use]
    pub const fn kind(&self) -> ResultKind {
        self.kind
    }
}
