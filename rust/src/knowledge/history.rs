//! Bounded append-only evidence for a statement in one model.

use std::collections::BTreeSet;
use std::fmt;
use std::num::{NonZeroU32, NonZeroU64};

use crate::{SymbolRef, knowledge_kernel};

/// A failed append leaves the historical prefix unchanged.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HistoryError {
    /// Start must precede end in a half-open interval.
    EmptyInterval,
    /// Production after recording is inconsistent on a shared timeline.
    FutureProduction,
    /// A withdrawal must identify the earlier assertion it retracts.
    MissingPredecessor,
    /// The requested predecessor is absent or has already been replaced.
    StalePredecessor,
    /// A new record would change an earlier cut of the history.
    OutOfOrder,
    /// Another entry would exceed the standard profile.
    Capacity,
}

impl fmt::Display for HistoryError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::EmptyInterval => "empty or reversed validity interval",
            Self::FutureProduction => "production after recording",
            Self::MissingPredecessor => "withdrawal without predecessor",
            Self::StalePredecessor => "missing or replaced predecessor",
            Self::OutOfOrder => "recording time decreased",
            Self::Capacity => "history capacity reached",
        })
    }
}

impl std::error::Error for HistoryError {}

/// A time of applicability in microseconds on the partition's timeline.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ValidAt(pub i64);

/// A result production time in microseconds on the same timeline.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ProducedAt(pub i64);

/// An ingestion time in microseconds on the same timeline.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct RecordedAt(pub i64);

/// Nonempty interval of applicability with an exclusive upper bound.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Interval {
    start: ValidAt,
    end: ValidAt,
}

impl Interval {
    /// Constructs a half-open validity interval.
    ///
    /// # Errors
    ///
    /// Rejects empty and reversed intervals.
    pub fn new(start: ValidAt, end: ValidAt) -> Result<Self, HistoryError> {
        if start >= end {
            return Err(HistoryError::EmptyInterval);
        }
        Ok(Self { start, end })
    }

    /// Tests membership, including the first instant only at a shared
    /// boundary.
    #[must_use]
    pub fn contains(self, instant: ValidAt) -> bool {
        knowledge_kernel::within(self.start.0, self.end.0, instant.0)
    }

    /// Returns the common interval. Merely touching intervals are disjoint.
    #[must_use]
    pub fn intersection(self, other: Self) -> Option<Self> {
        Self::new(self.start.max(other.start), self.end.min(other.end)).ok()
    }

    /// Requires every instant of the other interval to belong to this one.
    #[must_use]
    pub fn encloses(self, other: Self) -> bool {
        self.start <= other.start && other.end <= self.end
    }

    /// Returns the inclusive start and exclusive end.
    #[must_use]
    pub const fn bounds(self) -> (ValidAt, ValidAt) {
        (self.start, self.end)
    }
}

/// A nonzero proposition identifier scoped by the exact model revision.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct Statement {
    model: SymbolRef,
    id: NonZeroU64,
}

impl Statement {
    /// Binds an identifier to the model that defines its meaning.
    #[must_use]
    pub const fn new(model: SymbolRef, id: NonZeroU64) -> Self {
        Self { model, id }
    }

    /// Returns the exact model symbol.
    #[must_use]
    pub const fn model(&self) -> &SymbolRef {
        &self.model
    }

    /// Returns the identifier local to this model.
    #[must_use]
    pub const fn id(&self) -> NonZeroU64 {
        self.id
    }
}

/// The contribution of a single record to a statement's status.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Attitude {
    /// Positive evidence in the model.
    Support,
    /// Explicit counterevidence in the model.
    Refute,
    /// A candidate for investigation with no logical support of its own.
    Hypothesis,
    /// A retraction with no replacement evidence.
    Withdraw,
}

/// Provenance category of a claim. A category is never proof of its truth.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Basis {
    /// An admitted explicit assertion in the model.
    Assertion,
    /// An observed measurement interpreted under a pinned procedure.
    Observation,
    /// A candidate explanation, without logical force.
    Hypothesis,
    /// A deduction independently checked against the exact premises.
    Proof,
    /// An independently admitted counterexample.
    Refutation,
    /// A forecast, distinct from an actual observation.
    Prediction,
    /// A proposed experimental assignment, never an execution grant.
    Intervention,
    /// Withdrawal of an earlier row.
    Retraction,
}

impl Basis {
    /// Checks a necessary condition on the claimed source category.
    /// Hosts must verify the supporting material separately.
    #[must_use]
    pub fn admits(self, attitude: Attitude) -> bool {
        match self {
            Self::Assertion | Self::Observation => {
                matches!(attitude, Attitude::Support | Attitude::Refute)
            },
            Self::Proof => attitude == Attitude::Support,
            Self::Refutation => attitude == Attitude::Refute,
            Self::Hypothesis | Self::Prediction | Self::Intervention => {
                attitude == Attitude::Hypothesis
            },
            Self::Retraction => attitude == Attitude::Withdraw,
        }
    }
}

/// One assertion, optionally replacing a prior local revision in full.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Assertion {
    validity: Interval,
    produced: ProducedAt,
    recorded: RecordedAt,
    attitude: Attitude,
    replaces: Option<NonZeroU32>,
}

impl Assertion {
    /// Constructs an assertion. Applicability may precede or follow
    /// production.
    ///
    /// # Errors
    ///
    /// Rejects production after recording and withdrawal without a
    /// predecessor.
    pub fn new(
        validity: Interval,
        produced: ProducedAt,
        recorded: RecordedAt,
        attitude: Attitude,
        replaces: Option<NonZeroU32>,
    ) -> Result<Self, HistoryError> {
        if produced.0 > recorded.0 {
            return Err(HistoryError::FutureProduction);
        }
        if attitude == Attitude::Withdraw && replaces.is_none() {
            return Err(HistoryError::MissingPredecessor);
        }
        Ok(Self {
            validity,
            produced,
            recorded,
            attitude,
            replaces,
        })
    }

    /// Returns the applicability interval.
    #[must_use]
    pub const fn validity(self) -> Interval {
        self.validity
    }

    /// Returns the time the result was produced.
    #[must_use]
    pub const fn produced(self) -> ProducedAt {
        self.produced
    }

    /// Returns the time the result was recorded.
    #[must_use]
    pub const fn recorded(self) -> RecordedAt {
        self.recorded
    }

    /// Returns the contribution of this assertion.
    #[must_use]
    pub const fn attitude(self) -> Attitude {
        self.attitude
    }

    /// Returns the revision superseded by this row, if present.
    #[must_use]
    pub const fn replaces(self) -> Option<NonZeroU32> {
        self.replaces
    }
}

/// An inaccessible, incomplete or unverified history or query.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Unavailable;

impl fmt::Display for Unavailable {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("knowledge unavailable")
    }
}

impl std::error::Error for Unavailable {}

/// A recording cut including every tied assertion or ending at a precise
/// local revision. The latter must match the specified recording time.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Cut {
    recorded: RecordedAt,
    through: Option<NonZeroU32>,
}

impl Cut {
    /// Includes every revision recorded at or before this instant.
    #[must_use]
    pub const fn at(recorded: RecordedAt) -> Self {
        Self {
            recorded,
            through: None,
        }
    }

    /// Stops inclusively at a revision, even when later records have the
    /// same timestamp. A mismatch fails instead of moving the boundary.
    #[must_use]
    pub const fn through(recorded: RecordedAt, revision: NonZeroU32) -> Self {
        Self {
            recorded,
            through: Some(revision),
        }
    }

    /// Returns the timestamp and optional exact inclusive revision.
    #[must_use]
    pub const fn boundary(self) -> (RecordedAt, Option<NonZeroU32>) {
        (self.recorded, self.through)
    }
}

/// One immutable-prefix history in an externally authenticated partition.
///
/// The host owns the append path and preserves the order of tied timestamps.
/// A producer must bind corrections to this statement and partition first.
pub struct History {
    statement: Statement,
    entries: Vec<Assertion>,
    replaced: BTreeSet<NonZeroU32>,
}

impl History {
    /// Starts an empty history.
    #[must_use]
    pub const fn new(statement: Statement) -> Self {
        Self {
            statement,
            entries: Vec::new(),
            replaced: BTreeSet::new(),
        }
    }

    /// Returns the scope of every row in this history.
    #[must_use]
    pub const fn statement(&self) -> &Statement {
        &self.statement
    }

    /// Appends an assertion and returns its one-based local revision.
    ///
    /// # Errors
    ///
    /// Rejects decreasing recording times, invalid correction targets and
    /// any entry after the first 4,096. Rejection preserves all revisions.
    pub fn append(
        &mut self,
        assertion: Assertion,
    ) -> Result<NonZeroU32, HistoryError> {
        if self.entries.len() >= 4096 {
            return Err(HistoryError::Capacity);
        }
        if self
            .entries
            .last()
            .is_some_and(|last| last.recorded > assertion.recorded)
        {
            return Err(HistoryError::OutOfOrder);
        }
        let revision = u32::try_from(self.entries.len() + 1)
            .ok()
            .and_then(NonZeroU32::new)
            .ok_or(HistoryError::Capacity)?;
        if let Some(prior) = assertion.replaces &&
            (prior >= revision || !self.replaced.insert(prior))
        {
            return Err(HistoryError::StalePredecessor);
        }
        self.entries.push(assertion);
        Ok(revision)
    }

    /// Authorizes the full prefix, including empty answers and prior
    /// revisions.
    ///
    /// The trusted host must check completeness, pinned snapshot, live rights
    /// for the entire prefix and control dependencies before returning
    /// success. The result is local to this decision. Recheck before any
    /// external effect.
    ///
    /// # Errors
    ///
    /// Propagates an unavailable decision without inspecting the prefix.
    pub fn snapshot(
        &self,
        cutoff: RecordedAt,
        authorize: impl FnOnce(&Statement, RecordedAt) -> Result<(), Unavailable>,
    ) -> Result<Snapshot<'_>, Unavailable> {
        self.snapshot_at(Cut::at(cutoff), |statement, _| {
            authorize(statement, cutoff)
        })
    }

    /// Authorizes a complete recording prefix with an optional tie breaker.
    /// The host authenticates the same pinned partition as for
    /// [`History::snapshot`], including the precise revision if supplied.
    ///
    /// # Errors
    ///
    /// Denials, missing revisions and mismatched timestamps fail uniformly.
    pub fn snapshot_at(
        &self,
        cut: Cut,
        authorize: impl FnOnce(&Statement, Cut) -> Result<(), Unavailable>,
    ) -> Result<Snapshot<'_>, Unavailable> {
        authorize(&self.statement, cut)?;
        self.authorized_prefix(cut)
    }

    pub(super) fn authorized_prefix(
        &self,
        cut: Cut,
    ) -> Result<Snapshot<'_>, Unavailable> {
        let end = match cut.through {
            Some(revision) => {
                usize::try_from(revision.get()).map_err(|_| Unavailable)?
            },
            None => self
                .entries
                .partition_point(|entry| entry.recorded <= cut.recorded),
        };
        let entries = self.entries.get(..end).ok_or(Unavailable)?;
        if cut.through.is_some() &&
            entries
                .last()
                .is_none_or(|last| last.recorded != cut.recorded)
        {
            return Err(Unavailable);
        }
        Ok(Snapshot {
            statement: &self.statement,
            entries,
        })
    }
}

/// A model-relative summary of independent positive and negative evidence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Status {
    /// Neither positive nor negative evidence applies.
    Unknown,
    /// Only positive evidence applies.
    Supported,
    /// Only negative evidence applies.
    Refuted,
    /// Both positive and negative evidence apply.
    Conflicting,
}

/// A borrowed complete prefix at an authorized recording cut.
pub struct Snapshot<'a> {
    statement: &'a Statement,
    entries: &'a [Assertion],
}

impl Snapshot<'_> {
    /// The model-scoped assertion key bound to this prefix.
    #[must_use]
    pub fn statement(&self) -> &Statement {
        self.statement
    }

    /// Returns the full prefix in revision order, including replaced
    /// assertions.
    #[must_use]
    pub fn records(&self) -> &[Assertion] {
        self.entries
    }

    /// Folds unreplaced evidence at an instant of applicability.
    ///
    /// Corrections replace the entire preceding assertion. Computing the
    /// replacement set before filtering on validity prevents resurrection
    /// when a correction changes its predecessor's interval.
    #[must_use]
    pub fn status(&self, instant: ValidAt) -> Status {
        let mut support = false;
        let mut refute = false;
        for (_, attitude) in self.active(instant) {
            support |= attitude == Attitude::Support;
            refute |= attitude == Attitude::Refute;
        }
        Status::from_bits(support, refute)
    }

    /// Returns the exact currently applicable witnesses by polarity.
    /// Omitted revisions remain dependencies of the security decision.
    #[must_use]
    pub fn assessment(&self, instant: ValidAt) -> Assessment {
        let mut result = Assessment {
            supports: Vec::new(),
            refutations: Vec::new(),
            hypotheses: Vec::new(),
        };
        for (revision, attitude) in self.active(instant) {
            match attitude {
                Attitude::Support => result.supports.push(revision),
                Attitude::Refute => result.refutations.push(revision),
                Attitude::Hypothesis => result.hypotheses.push(revision),
                Attitude::Withdraw => {},
            }
        }
        result
    }

    fn active(
        &self,
        instant: ValidAt,
    ) -> impl Iterator<Item = (u32, Attitude)> {
        let replaced: BTreeSet<_> = self
            .entries
            .iter()
            .filter_map(|row| row.replaces.map(NonZeroU32::get))
            .collect();
        (1u32..)
            .zip(self.entries)
            .filter_map(move |(revision, row)| {
                (!replaced.contains(&revision) &&
                    row.validity.contains(instant))
                .then_some((revision, row.attitude))
            })
    }
}

impl Status {
    /// Combines independent support and refutation in a complete authorized
    /// model. Inaccessibility must be handled before calling this function.
    #[must_use]
    pub const fn from_bits(support: bool, refute: bool) -> Self {
        match (support, refute) {
            (false, false) => Self::Unknown,
            (true, false) => Self::Supported,
            (false, true) => Self::Refuted,
            (true, true) => Self::Conflicting,
        }
    }
}

/// One-based local revisions of active contributions. Empty lists describe
/// one complete authorized prefix, never global nonexistence.
#[derive(Eq, PartialEq)]
pub struct Assessment {
    supports: Vec<u32>,
    refutations: Vec<u32>,
    hypotheses: Vec<u32>,
}

impl Assessment {
    /// Aggregates positive and negative evidence independently.
    #[must_use]
    pub fn status(&self) -> Status {
        Status::from_bits(
            !self.supports.is_empty(),
            !self.refutations.is_empty(),
        )
    }

    /// Positive witnesses, in revision order.
    #[must_use]
    pub fn supports(&self) -> &[u32] {
        &self.supports
    }

    /// Negative witnesses, in revision order.
    #[must_use]
    pub fn refutations(&self) -> &[u32] {
        &self.refutations
    }

    /// Applicable candidates with no logical force.
    #[must_use]
    pub fn hypotheses(&self) -> &[u32] {
        &self.hypotheses
    }
}
