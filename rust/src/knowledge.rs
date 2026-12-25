//! Operations for the GOL foundation, measurement and evidence modules.
//!
//! The caller resolves the pinned catalog and authenticates the complete
//! partition. These mathematical operations make no network or policy calls.

mod history;
mod measurement;

pub use history::{
    Assertion, Attitude, History, HistoryError, Interval, ProducedAt,
    RecordedAt, Snapshot, Statement, Status, Unavailable, ValidAt,
};
pub use measurement::{
    Dimension, Magnitude, MeasurementError, Quantity, Rational, Unit,
};
