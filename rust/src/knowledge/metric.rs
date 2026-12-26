//! Offline point oracle for one ground statement on one microsecond clock.
//! Query-local coordinates let History select heads before testing time,
//! including points at the maximum tick. No aliasing, equality substitution,
//! online prediction or shifted recursive rule evaluation is inferred.

use std::collections::BTreeSet;
use std::num::NonZeroU32;

use super::nominal::MetadataBudget;
use super::{
    Assertion, Assessment, Attitude, Basis, Cut, Dependency, Gate, History,
    Interval, Partition, ProducedAt, RecordedAt, Reviewed, Statement, Status,
    Unavailable, ValidAt,
};
use crate::authorization::Computation;
use crate::connection::Stage;

const MAX_TICKS: usize = 4096;
const MAX_ROWS: usize = 4096;
const MAX_VISITS: usize = 65_536;

/// Direction of an inclusive interval of nonnegative offsets.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TickDirection {
    /// Subtract each offset from the requested head tick.
    Past,
    /// Add each offset for an offline retrospective query.
    Future,
}

/// Placement established by the admitted component graph.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TickPosition {
    /// Read a completed predecessor.
    Predecessor,
    /// A local occurrence can only read the unshifted tick.
    Local,
}

/// A finite demand in increasing tick order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TickWindow {
    head: ValidAt,
    first: ValidAt,
    last: ValidAt,
    width: usize,
}

impl TickWindow {
    /// Preflights the entire inclusive range using widened coordinates.
    ///
    /// # Errors
    ///
    /// Rejects inverted offsets, nonzero local shifts, out-of-range instants
    /// and expansions beyond 4,096 ticks.
    pub fn new(
        head: ValidAt,
        direction: TickDirection,
        lower: u64,
        upper: u64,
        position: TickPosition,
    ) -> Result<Self, Unavailable> {
        if lower > upper || (position == TickPosition::Local && upper != 0) {
            return Err(Unavailable);
        }
        let t = i128::from(head.0);
        let lo = i128::from(lower);
        let hi = i128::from(upper);
        let width = usize::try_from(hi - lo + 1).map_err(|_| Unavailable)?;
        if width > MAX_TICKS {
            return Err(Unavailable);
        }
        let (first, last) = match direction {
            TickDirection::Past => (t - hi, t - lo),
            TickDirection::Future => (t + lo, t + hi),
        };
        Ok(Self {
            head,
            first: ValidAt(i64::try_from(first).map_err(|_| Unavailable)?),
            last: ValidAt(i64::try_from(last).map_err(|_| Unavailable)?),
            width,
        })
    }

    /// The output tick whose evidence depends on this demand.
    #[must_use]
    pub const fn head(self) -> ValidAt {
        self.head
    }

    /// Every required input tick, including both endpoints.
    pub fn ticks(self) -> impl Iterator<Item = ValidAt> {
        (self.first.0..=self.last.0).map(ValidAt)
    }

    /// Includes evidence-only changes even if the answer does not change.
    #[must_use]
    pub fn affected_by(self, tick: ValidAt) -> bool {
        self.first <= tick && tick <= self.last
    }

    fn rank(self, t: ValidAt) -> Result<i64, Unavailable> {
        let end = i128::from(self.last.0) - i128::from(self.first.0) + 2;
        let rank = i128::from(t.0) - i128::from(self.first.0) + 1;
        i64::try_from(rank.clamp(1, end)).map_err(|_| Unavailable)
    }
}

/// Exact applicability on the pinned timeline.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TickExtent {
    /// One instant, including the last representable tick.
    Point(ValidAt),
    /// A nonempty half-open interval.
    Period(Interval),
    /// All representable instants at or after the given tick.
    From(ValidAt),
}

impl TickExtent {
    fn project(self, window: TickWindow) -> Result<Interval, Unavailable> {
        let (first, end) = match self {
            Self::Point(t) if window.affected_by(t) => {
                let r = window.rank(t)?;
                (r, r + 1)
            },
            Self::Point(_) => (0, 1),
            Self::Period(period) => {
                let (a, b) = period.bounds();
                (window.rank(a)?, window.rank(b)?)
            },
            Self::From(t) => (window.rank(t)?, window.rank(window.last)? + 1),
        };
        // Rank zero is outside every demand. Keep even disjoint corrections
        // in the selector so they retire the predecessor at earlier ranks.
        let (first, end) = if first < end { (first, end) } else { (0, 1) };
        Interval::new(ValidAt(first), ValidAt(end)).map_err(|_| Unavailable)
    }
}

/// One authenticated full-line revision in recording order.
pub struct MetricRow<'a> {
    /// Original applicability, never rounded to a neighbor.
    pub extent: TickExtent,
    /// Production time on the same timeline.
    pub produced: ProducedAt,
    /// Recording time, ordered by row position within each tie.
    pub recorded: RecordedAt,
    /// Signed assertion, hypothesis or withdrawal.
    pub attitude: Attitude,
    /// One-based earlier revision replaced in full.
    pub replaces: Option<NonZeroU32>,
    /// Source category checked independently of its logical force.
    pub basis: Basis,
    /// Authenticated lineage and all live access requirements.
    pub dependency: &'a Dependency,
}

impl MetricRow<'_> {
    fn projected(&self, window: TickWindow) -> Result<Assertion, Unavailable> {
        if !self.basis.admits(self.attitude) {
            return Err(Unavailable);
        }
        Assertion::new(
            self.extent.project(window)?,
            self.produced,
            self.recorded,
            self.attitude,
            self.replaces,
        )
        .map_err(|_| Unavailable)
    }
}

/// One authenticated history and exact coverage claim for a recording cut.
pub struct MetricSource<'a> {
    /// Model and scoped ground statement.
    pub statement: &'a Statement,
    /// Sealed prefix, including all ties for a timestamp-only cut.
    pub cut: Cut,
    /// Row count established independently of the supplied history.
    pub expected: u32,
    /// Explicit ascending input instants, including known empty ticks.
    pub coverage: &'a [ValidAt],
    /// Binds the clock, stable ground identity, cut, count and coverage.
    pub seal: &'a Dependency,
    /// Complete history, including retired and nonmatching revisions.
    pub rows: &'a [MetricRow<'a>],
}

/// Independently selected use site. The control dependency covers all fields.
#[derive(Clone, Copy)]
pub struct MetricQuery<'a> {
    /// Exact model and ground key.
    pub statement: &'a Statement,
    /// Requested sealed recording prefix.
    pub cut: Cut,
    /// Entire shifted demand.
    pub window: TickWindow,
}

/// Combine matching ticks independently for each signed literal.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TickQuantifier {
    /// At least one tick with an active witness.
    Any,
    /// All requested ticks have an active witness, possibly from different
    /// lines.
    Every,
}

/// Complete signed evidence including empty ticks and all active alternatives.
pub struct MetricEvidence<'a> {
    query: MetricQuery<'a>,
    points: Vec<(ValidAt, Assessment)>,
}

impl MetricEvidence<'_> {
    /// The verified declaration, recording cut and demand.
    #[must_use]
    pub const fn query(&self) -> &MetricQuery<'_> {
        &self.query
    }

    /// Every input tick with one-based original revision witnesses.
    #[must_use]
    pub fn points(&self) -> &[(ValidAt, Assessment)] {
        &self.points
    }

    /// Combines signed channels without treating absence as refutation.
    #[must_use]
    pub fn status(&self, quantifier: TickQuantifier) -> Status {
        let matches = |present: fn(&Assessment) -> bool| {
            let mut rows = self.points.iter().map(|(_, a)| present(a));
            match quantifier {
                TickQuantifier::Any => rows.any(std::convert::identity),
                TickQuantifier::Every => rows.all(std::convert::identity),
            }
        };
        Status::from_bits(
            matches(|a| !a.supports().is_empty()),
            matches(|a| !a.refutations().is_empty()),
        )
    }
}

impl<'a> MetricQuery<'a> {
    fn replay(
        &self,
        source: &MetricSource<'_>,
    ) -> Result<MetricEvidence<'a>, Unavailable> {
        let model = self.statement.model();
        if model.key().name().as_str().len() > 128 ||
            model.version().pre.as_str().len() > 128 ||
            model.version().build.as_str().len() > 128 ||
            source.statement != self.statement ||
            source.cut != self.cut ||
            source.coverage.len() != self.window.width ||
            !self.window.ticks().eq(source.coverage.iter().copied()) ||
            usize::try_from(source.expected).map_err(|_| Unavailable)? !=
                source.rows.len()
        {
            return Err(Unavailable);
        }
        let mut history = History::new(self.statement.clone());
        for row in source.rows {
            history
                .append(row.projected(self.window)?)
                .map_err(|_| Unavailable)?;
        }
        let prefix = history.authorized_prefix(self.cut)?;
        let mut points = Vec::with_capacity(self.window.width);
        for tick in self.window.ticks() {
            let assessment =
                prefix.assessment(ValidAt(self.window.rank(tick)?));
            points.push((tick, assessment));
        }
        Ok(MetricEvidence {
            query: *self,
            points,
        })
    }
}

impl Gate<'_> {
    /// Runs a retrospective point oracle after authorization and checks
    /// authority again before releasing the full witness set. The host
    /// authenticates the common clock, statement, stable key domain, row
    /// order, exact coverage and tie seal under one partition.
    ///
    /// # Errors
    ///
    /// Any failed check poisons the computation. Refuse more than 4,096
    /// revisions, 65,536 revision-tick visits or 512 aggregate flow names.
    pub fn evaluate_window<'a>(
        &self,
        context: &mut Computation,
        query: &MetricQuery<'a>,
        source: &MetricSource<'_>,
        authorize: impl FnMut(Stage, &BTreeSet<[u8; 32]>) -> Option<Partition>,
    ) -> Result<Reviewed<MetricEvidence<'a>>, Unavailable> {
        context.checked(|context| {
            if source.rows.len() > MAX_ROWS ||
                source
                    .rows
                    .len()
                    .checked_mul(query.window.width)
                    .is_none_or(|n| n > MAX_VISITS)
            {
                return Err(Unavailable);
            }
            let dependencies = std::iter::once(source.seal)
                .chain(source.rows.iter().map(|row| row.dependency));
            let mut budget = MetadataBudget::new();
            for flow in [
                context.current_label().map_err(|_| Unavailable)?,
                &self.control.flow,
            ]
            .into_iter()
            .chain(dependencies.clone().map(|d| &d.flow))
            {
                budget.flow(flow).map_err(|_| Unavailable)?;
            }
            self.review(context, dependencies, authorize, || {
                query.replay(source)
            })
        })
    }
}
