//! Private comparison under the identity mapping for a single rules block.

use sha2::{Digest, Sha256};

use super::{ArchiveExpectation, ArchivePin, ArchiveReader, MinimumProfile};
use crate::authorization::{
    Access, Instance, Operation, PermissionProvider, TrustedRuntime,
};
use crate::certification::{self, Pin};
use crate::deduction::{Atom, Scope};
use crate::knowledge::Unavailable;
use crate::rules::{Program, StaticProofPin};
use crate::{Name, QualifiedName};

/// Host-authenticated correspondence for one finite cut. No wire encoding,
/// release authority, project conversion or support for changed obligations.
#[derive(Clone, PartialEq, Eq)]
pub struct StaticMapping {
    /// Exact tenant, instance and versioned owner for both sides.
    pub instance: Instance,
    /// Approved purpose of this calculation.
    pub purpose: QualifiedName,
    /// Approved destination inside the trusted boundary.
    pub destination: QualifiedName,
    /// Local rules name, unchanged under the identity mapping.
    pub name: Name,
    /// Legacy tenant, dictionary commitment and revision.
    pub scope: Scope,
    /// Original collection, GOLC 2/3 header and complete raw inputs.
    pub pin: Pin,
    /// SHA-256 of the precise original rules block body.
    pub source: [u8; 32],
    /// SHA-256 of the retained GOLE 1 proof.
    pub proof: [u8; 32],
    /// Approved original checker build.
    pub checker: [u8; 32],
    /// Commitment to the approved identity mapping revision.
    pub mapping: [u8; 32],
    /// Common authenticated custody, authority, dependency and policy
    /// envelope.
    pub obligations: [u8; 32],
    /// Independent target scope, compiler, checker and GOLD 2 mask 7 digest.
    pub target: StaticProofPin,
}

/// Untrusted evidence. The claim cannot select the approved expectation.
#[derive(Clone, Copy)]
pub struct MappingEvidence<'a> {
    /// Supplied correspondence claim.
    pub claim: &'a StaticMapping,
    /// Immutable original GOLC bytes, accessed only via verified ranges.
    pub archive: &'a [u8],
    /// Exact original rule body including whitespace.
    pub source: &'a str,
    /// Retained GOLE 1 bytes.
    pub proof: &'a [u8],
    /// Proposed canonical static GOLD 2.
    pub target: &'a [u8],
}

impl StaticMapping {
    /// Check only signed tuple membership and enabled substitutions at one
    /// cut.
    ///
    /// The trusted host must authenticate this entire expectation and exact
    /// input atoms independently. Bind both scopes to the same issuer, cut,
    /// sources, complete occurrence and empty relation evidence, original
    /// compiler, policy and release obligations. The callback must fence
    /// current authority over all these dependencies through final handoff.
    /// Keep even outcome and timing protected. No permission is retained.
    ///
    /// # Errors
    ///
    /// Refuses any unavailable dependency, mismatch, failed replay, lost
    /// authorization, cancellation or exhausted budget.
    pub async fn verify(
        &self,
        evidence: MappingEvidence<'_>,
        facts: &[Atom],
        access: &Access,
        runtime: &impl TrustedRuntime,
        provider: &impl PermissionProvider,
        still_admitted: &dyn Fn(&Self) -> bool,
    ) -> Result<(), Unavailable> {
        let fence = || still_admitted(self).then_some(()).ok_or(Unavailable);
        fence()?;
        if self != evidence.claim ||
            [
                self.source,
                self.proof,
                self.checker,
                self.mapping,
                self.obligations,
            ]
            .contains(&[0; 32]) ||
            self.instance != access.instance ||
            self.purpose != access.purpose ||
            self.destination != access.destination ||
            access.route.operation != Operation::Read ||
            facts.len() > 4096 ||
            evidence.source.len() > 65_536 ||
            evidence.proof.len() > certification::MAX_BYTES ||
            evidence.target.len() > 262_144 ||
            self.source != <[u8; 32]>::from(Sha256::digest(evidence.source)) ||
            self.proof != <[u8; 32]>::from(Sha256::digest(evidence.proof))
        {
            return Err(Unavailable);
        }
        let expected = ArchiveExpectation {
            pin: ArchivePin(*self.pin.archive()),
            minimum_profile: MinimumProfile::Knowledge,
        };
        let reader = ArchiveReader::open_async(evidence.archive, expected)
            .await
            .map_err(|_| Unavailable)?;
        fence()?;
        let old = reader
            .program(access, &self.name, runtime, provider)
            .await
            .ok_or(Unavailable)?;
        fence()?;
        let original =
            Program::compile(evidence.source).map_err(|_| Unavailable)?;
        original
            .verify_bytes(&old.canonical_bytes().map_err(|_| Unavailable)?)
            .map_err(|_| Unavailable)?;
        drop(original);
        fence()?;
        let snapshot =
            old.snapshot(self.scope, facts).map_err(|_| Unavailable)?;
        fence()?;
        let model = certification::verify(self.pin, &snapshot, evidence.proof)
            .map_err(|_| Unavailable)?;
        self.target
            .compare_model(&old, &model, evidence.target, &|| {
                !still_admitted(self)
            })
            .map_err(|_| Unavailable)?;
        if !reader
            .permitted(access, runtime, provider)
            .await
            .map_err(|_| Unavailable)?
        {
            return Err(Unavailable);
        }
        fence()
    }
}
