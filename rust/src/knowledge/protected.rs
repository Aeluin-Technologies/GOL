//! Fail-closed observation, cut and release over authenticated partitions.

use std::collections::BTreeSet;
use std::num::NonZeroU32;

use super::{
    Assertion, Assessment, Basis, Cut, History, Quantity, Statement,
    Unavailable, Unit, ValidAt,
};
use crate::authorization::{Computation, Flow};
use crate::connection::{Connection, Stage};

/// Exact opaque commitments to a tenant and an immutable input snapshot.
/// The host authenticates the binding, including model, dictionary, clock,
/// catalog, complete row set and their immutable versions.
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct Partition {
    tenant: [u8; 32],
    snapshot: [u8; 32],
}

impl Partition {
    /// Constructs a scope from independently established commitments.
    ///
    /// # Errors
    ///
    /// Rejects missing (all-zero) commitments.
    pub fn new(
        tenant: [u8; 32],
        snapshot: [u8; 32],
    ) -> Result<Self, Unavailable> {
        if tenant == [0; 32] || snapshot == [0; 32] {
            return Err(Unavailable);
        }
        Ok(Self { tenant, snapshot })
    }

    /// Returns both commitments without treating them as credentials.
    #[must_use]
    pub const fn commitments(self) -> ([u8; 32], [u8; 32]) {
        (self.tenant, self.snapshot)
    }
}

/// One authenticated source or conservative bundle of obligations.
/// The host resolves the commitment to the full live permission history.
pub struct Dependency {
    partition: Partition,
    obligation: [u8; 32],
    flow: Flow,
}

impl Dependency {
    /// Returns the authority partition associated with this input.
    #[must_use]
    pub const fn partition(&self) -> Partition {
        self.partition
    }

    /// Binds authority metadata and a conservative label to a snapshot.
    ///
    /// # Errors
    ///
    /// Rejects the missing obligation sentinel.
    pub fn new(
        partition: Partition,
        obligation: [u8; 32],
        flow: Flow,
    ) -> Result<Self, Unavailable> {
        if obligation == [0; 32] {
            return Err(Unavailable);
        }
        Ok(Self {
            partition,
            obligation,
            flow,
        })
    }
}

/// A value and its inseparable local audit context. Recheck all dependencies
/// before a subsequent effect. This result carries no transferable grant.
pub struct Reviewed<T> {
    value: T,
    label: Flow,
    partition: Partition,
    obligations: BTreeSet<[u8; 32]>,
}

impl<T> Reviewed<T> {
    /// Returns the computed result for the admitted purpose.
    #[must_use]
    pub const fn value(&self) -> &T {
        &self.value
    }

    /// Includes ambient, input and control restrictions.
    #[must_use]
    pub const fn label(&self) -> &Flow {
        &self.label
    }

    /// Returns the exact tenant and snapshot used for this calculation.
    #[must_use]
    pub const fn partition(&self) -> Partition {
        self.partition
    }

    /// Returns all obligation commitments, including control and absence.
    #[must_use]
    pub const fn obligations(&self) -> &BTreeSet<[u8; 32]> {
        &self.obligations
    }
}

/// One requested release. The control dependency must cover selection,
/// branch conditions, ambient history, and the complete requested operation.
/// Authorization callbacks are trusted host code. Both decisions must cover
/// every supplied obligation at a consistent revision per decision. The host
/// binds the caller, route, request and exact input bytes independently.
pub struct Gate<'a> {
    /// Includes the query and all ambient permission dependencies.
    pub control: &'a Dependency,
    /// Destination's actual storage or channel restrictions.
    pub sink: &'a Flow,
    /// Requested purpose and destination.
    pub route: &'a Connection,
}

impl Gate<'_> {
    fn review<'a, T>(
        &self,
        context: &mut Computation,
        inputs: impl IntoIterator<Item = &'a Dependency>,
        mut authorize: impl FnMut(Stage, &BTreeSet<[u8; 32]>) -> Option<Partition>,
        evaluate: impl FnOnce() -> Result<T, Unavailable>,
    ) -> Result<Reviewed<T>, Unavailable> {
        let operation = || -> Result<Reviewed<T>, Unavailable> {
            let partition = self.control.partition;
            let mut obligations = BTreeSet::from([self.control.obligation]);
            context
                .observe(&self.control.flow)
                .map_err(|_| Unavailable)?;
            for input in inputs {
                if input.partition != partition {
                    return Err(Unavailable);
                }
                context.observe(&input.flow).map_err(|_| Unavailable)?;
                obligations.insert(input.obligation);
            }
            context
                .check_write(
                    self.sink,
                    &self.route.destination,
                    &self.route.purpose,
                )
                .map_err(|_| Unavailable)?;
            if authorize(Stage::Read, &obligations) != Some(partition) {
                return Err(Unavailable);
            }
            let value = evaluate()?;
            if authorize(Stage::Release, &obligations) != Some(partition) {
                return Err(Unavailable);
            }
            Ok(Reviewed {
                value,
                partition,
                label: context
                    .current_label()
                    .map_err(|_| Unavailable)?
                    .clone(),
                obligations,
            })
        };
        operation().inspect_err(|_| context.poison())
    }

    /// Converts a quantity after observing the coordinate, source unit and
    /// target unit dependencies, in that order. The host must authenticate
    /// those associations and the nominal catalog.
    ///
    /// # Errors
    ///
    /// Scope drift, denial, incompatible units or precision loss poison the
    /// computation and yield the same opaque error.
    pub fn convert<'a>(
        &self,
        context: &mut Computation,
        quantity: Quantity<'_>,
        target: &'a Unit,
        dependencies: [&Dependency; 3],
        authorize: impl FnMut(Stage, &BTreeSet<[u8; 32]>) -> Option<Partition>,
    ) -> Result<Reviewed<Quantity<'a>>, Unavailable> {
        self.review(context, dependencies, authorize, || {
            quantity.convert(target).map_err(|_| Unavailable)
        })
    }
}

/// In-memory reconstruction of a single, complete immutable snapshot.
/// Build from trusted storage before opening queries. The partition
/// dependency covers completeness, absence, index and clock information.
pub struct SecuredHistory {
    history: History,
    boundary: Dependency,
    rows: Vec<Dependency>,
    expected: usize,
}

impl SecuredHistory {
    /// Starts a reconstruction for this exact statement and partition.
    /// The caller authenticates the row count from the same manifest.
    ///
    /// # Errors
    ///
    /// Rejects a count exceeding the bounded history profile.
    pub fn new(
        statement: Statement,
        boundary: Dependency,
        expected: u32,
    ) -> Result<Self, Unavailable> {
        if expected > 4096 {
            return Err(Unavailable);
        }
        Ok(Self {
            history: History::new(statement),
            boundary,
            rows: Vec::new(),
            expected: usize::try_from(expected).map_err(|_| Unavailable)?,
        })
    }

    /// Appends a checked record in local revision order. The trusted loader
    /// verifies the source material, including proof replay when applicable.
    ///
    /// # Errors
    ///
    /// Rejects incompatible provenance, mixed snapshots and invalid histories
    /// without dropping or inserting any obligation.
    pub fn append(
        &mut self,
        assertion: Assertion,
        basis: Basis,
        dependency: Dependency,
    ) -> Result<NonZeroU32, Unavailable> {
        if self.rows.len() >= self.expected ||
            dependency.partition != self.boundary.partition ||
            !basis.admits(assertion.attitude())
        {
            return Err(Unavailable);
        }
        let revision =
            self.history.append(assertion).map_err(|_| Unavailable)?;
        self.rows.push(dependency);
        Ok(revision)
    }

    /// Appends a decoded GOL row with exact key and sequence checking.
    ///
    /// # Errors
    ///
    /// Rejects mismatched statements, gaps or duplicates and all failures
    /// documented by [`Self::append`].
    #[cfg(feature = "archive")]
    pub fn append_revision(
        &mut self,
        row: &super::Revision,
        dependency: Dependency,
    ) -> Result<NonZeroU32, Unavailable> {
        if row.statement() != self.history.statement() ||
            usize::try_from(row.index().get()).ok() !=
                Some(self.rows.len() + 1)
        {
            return Err(Unavailable);
        }
        self.append(row.assertion(), row.basis(), dependency)
    }

    /// Authorizes the full snapshot, including retired rows, rejected
    /// alternatives and records outside the requested cut, before computing
    /// its bitemporal assessment. Revalidates before release even for an
    /// empty answer.
    ///
    /// # Errors
    ///
    /// Poison and return an opaque error on any failed decision or bad cut.
    pub fn assess(
        &self,
        gate: &Gate<'_>,
        context: &mut Computation,
        cut: Cut,
        valid: ValidAt,
        authorize: impl FnMut(Stage, &BTreeSet<[u8; 32]>) -> Option<Partition>,
    ) -> Result<Reviewed<Assessment>, Unavailable> {
        let dependencies = std::iter::once(&self.boundary).chain(&self.rows);
        gate.review(context, dependencies, authorize, || {
            if self.rows.len() != self.expected {
                return Err(Unavailable);
            }
            let prefix = self.history.authorized_prefix(cut)?;
            Ok(prefix.assessment(valid))
        })
    }
}
