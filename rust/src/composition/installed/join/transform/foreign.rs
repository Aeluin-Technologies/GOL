//! External execution of one deterministic, already approved constructor.
//! Replay authenticates no service, issuer or manifest by itself.

use std::num::NonZeroU64;

use super::super::{MAX_COLUMNS, MAX_PRODUCTS, charge_history};
use super::{
    Computation, Error, Joined, MAX_PAYLOAD_BYTES, RecordBatch,
    RecordTransform, Requirements, Schema, Unavailable, analysis, source,
};

mod quota;

/// Trusted host inputs, resolved independently of any proposed result.
/// The host must authenticate every historical dependency, including
/// failed branches, and pin the invocation to the complete current cut,
/// window, slot order, seals, producer installations, transfer routes,
/// authority revisions, implementation and transformation. Identical local
/// ordinals or equal bytes in another snapshot do not imply this identity.
pub struct ForeignInvocation<'a> {
    /// Exact approved product-to-record mapping.
    pub approved: &'a RecordTransform,
    /// Verified products in the approved installation.
    pub joined: &'a Joined<'a>,
    /// Nonzero commitment to the permitted implementation revision.
    pub implementation: [u8; 32],
    /// Nonzero commitment to the entire invocation, including empty inputs.
    pub invocation: [u8; 32],
    /// Independently authenticated complete foreign data and control floor.
    pub history: &'a Requirements,
}

/// Untrusted proposal. All statements are checked against the trusted
/// invocation. No response field may supply or lower the history floor.
#[derive(Clone, Debug)]
pub struct ForeignProposal {
    /// Claimed constructor, including installation and guard.
    pub transform: RecordTransform,
    /// Claimed implementation revision commitment.
    pub implementation: [u8; 32],
    /// Claimed whole-invocation commitment.
    pub invocation: [u8; 32],
    /// Exact input ordinals in slot order for each result in product order.
    pub origins: Vec<Vec<NonZeroU64>>,
    /// Canonical GOL record bytes in product order.
    pub records: Vec<Vec<u8>>,
}

impl ForeignProposal {
    // Preflight bounds every logical length first. Trim allocation slack
    // without inspecting bytes or making admission depend on capacity.
    fn normalize(mut self) -> Self {
        self.transform.fields =
            self.transform.fields.into_boxed_slice().into_vec();
        self.records = self.records.into_boxed_slice().into_vec();
        self.origins = self.origins.into_boxed_slice().into_vec();
        for row in &mut self.records {
            *row = std::mem::take(row).into_boxed_slice().into_vec();
        }
        for ids in &mut self.origins {
            *ids = std::mem::take(ids).into_boxed_slice().into_vec();
        }
        self
    }
}

/// Privately verified result retaining the owner's full invocation.
/// This is neither a release decision nor evidence of empirical validity.
pub struct VerifiedForeign<'a> {
    invocation: &'a ForeignInvocation<'a>,
    batch: RecordBatch<'a>,
}

impl VerifiedForeign<'_> {
    /// Original trusted installation, provenance and execution commitments.
    pub fn invocation(&self) -> &ForeignInvocation<'_> {
        self.invocation
    }

    /// Verified values paired with authoritative occurrence vectors.
    pub fn batch(&self) -> &RecordBatch<'_> {
        &self.batch
    }
}

impl<'a> ForeignInvocation<'a> {
    /// Checks the proposal against the independent mapping and manifests.
    /// The callback must bind the authenticated response to the complete
    /// current invocation and requirements before value inspection and
    /// again after replay. It must reject transplants even if all local
    /// IDs and bytes match. No external code is executed here.
    ///
    /// The 1 MiB quota covers encoded record lengths. The verifier discards
    /// excess proposal vector capacity before either callback and retains
    /// only exact-length vectors. The host must bound decoding, initial
    /// allocations, allocator overhead and any transient reallocation.
    ///
    /// # Errors
    ///
    /// Any inconsistent evidence, invalid mapping, quota overrun,
    /// unauthorized flow or failed live decision poisons the context.
    pub fn verify(
        &'a self,
        candidate: ForeignProposal,
        schema: &Schema,
        context: &mut Computation,
        mut authorize: impl FnMut(&Self, &ForeignProposal, &Requirements) -> bool,
    ) -> Result<VerifiedForeign<'a>, Unavailable> {
        context.checked(|context| {
            self.preflight(&candidate, schema)
                .map_err(|_| Unavailable)?;
            let candidate = candidate.normalize();
            let mut requirements =
                self.approved.observe(self.joined, schema, context)?;
            analysis::observe(
                &mut requirements.flow,
                &mut requirements.obligations,
                &self.history.flow,
                &self.history.obligations,
            )
            .map_err(|_| Unavailable)?;
            context
                .observe(&requirements.flow)
                .map_err(|_| Unavailable)?;
            let step = self
                .joined
                .installed
                .actions
                .get(&self.approved.consumer)
                .ok_or(Unavailable)?;
            if !requirements
                .flow
                .permits_release(&step.destination, &step.purpose) ||
                !authorize(self, &candidate, &requirements)
            {
                return Err(Unavailable);
            }
            for (ids, tuple) in
                candidate.origins.iter().zip(&self.joined.products)
            {
                if ids.iter().copied().ne(tuple.iter().map(|row| row.id)) {
                    return Err(Unavailable);
                }
            }
            self.approved
                .replay(self.joined, schema, &candidate.records)
                .map_err(|_| Unavailable)?;
            if !authorize(self, &candidate, &requirements) {
                return Err(Unavailable);
            }
            Ok(VerifiedForeign {
                invocation: self,
                batch: RecordBatch {
                    transform: self.approved,
                    joined: self.joined,
                    requirements,
                    values: candidate.records,
                },
            })
        })
    }

    fn preflight(
        &self,
        candidate: &ForeignProposal,
        schema: &Schema,
    ) -> Result<(), Error> {
        let count = self.joined.products.len();
        if self.implementation == [0; 32] ||
            self.invocation == [0; 32] ||
            candidate.implementation != self.implementation ||
            candidate.invocation != self.invocation ||
            !quota::exact_count(
                count,
                candidate.origins.len(),
                MAX_PRODUCTS,
            ) ||
            !quota::exact_count(
                count,
                candidate.records.len(),
                MAX_PRODUCTS,
            )
        {
            return Err(Error::Binding);
        }
        let mut bytes = MAX_PAYLOAD_BYTES;
        for (ids, record) in candidate.origins.iter().zip(&candidate.records) {
            if !quota::exact_count(
                self.joined.columns.len(),
                ids.len(),
                MAX_COLUMNS,
            ) {
                return Err(Error::Binding);
            }
            bytes = quota::remaining_bytes(bytes, record.len())
                .ok_or(Error::Limit)?;
        }
        let mut metadata = source::MAX_BYTES;
        charge_history(self.history, &mut metadata)?;
        let approved = self.approved.layout(self.joined, schema)?;
        let claimed = candidate.transform.layout(self.joined, schema)?;
        if candidate.transform.output != self.approved.output ||
            candidate.transform.obligation != self.approved.obligation ||
            approved != claimed
        {
            return Err(Error::Contract);
        }
        Ok(())
    }
}
