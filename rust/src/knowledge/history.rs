//! Bounded append-only evidence for a statement in one model.

use std::collections::BTreeSet;
use std::fmt;
use std::num::{NonZeroU32, NonZeroU64};

use crate::SymbolRef;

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
        self.start <= instant && instant < self.end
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

/// One immutable-prefix history in an externally authenticated partition.
///
/// The host owns the append path and preserves the order of tied timestamps.
/// A producer must bind corrections to this statement and partition first.
pub struct History {
    statement: Statement,
    entries: Vec<Assertion>,
}

impl History {
    /// Starts an empty history.
    #[must_use]
    pub const fn new(statement: Statement) -> Self {
        Self {
            statement,
            entries: Vec::new(),
        }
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
            (prior >= revision ||
                self.entries
                    .iter()
                    .any(|entry| entry.replaces == Some(prior)))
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
        authorize(&self.statement, cutoff)?;
        let end = self
            .entries
            .partition_point(|entry| entry.recorded <= cutoff);
        let entries = self.entries.get(..end).ok_or(Unavailable)?;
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
        let replaced: BTreeSet<_> = self
            .entries
            .iter()
            .filter_map(|row| row.replaces.map(NonZeroU32::get))
            .collect();
        let mut support = false;
        let mut refute = false;
        for (revision, row) in (1u32..).zip(self.entries) {
            if !replaced.contains(&revision) && row.validity.contains(instant)
            {
                match row.attitude {
                    Attitude::Support => support = true,
                    Attitude::Refute => refute = true,
                    Attitude::Hypothesis | Attitude::Withdraw => {},
                }
            }
        }
        match (support, refute) {
            (false, false) => Status::Unknown,
            (true, false) => Status::Supported,
            (false, true) => Status::Refuted,
            (true, true) => Status::Conflicting,
        }
    }
}
