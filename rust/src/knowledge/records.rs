//! Checked bindings for the flat GOL operations profile.
//!
//! The host must authenticate the schema and version, authorize all fields,
//! verify entity links, and validate the instance before decoding it. No
//! supplied assertion tag or source symbol establishes authority.

use std::fmt::Display;
use std::num::{NonZeroU32, NonZeroU64};
use std::str::FromStr;

use super::foundation::local_key;
use super::{
    Assertion, Attitude, Basis, Dimension, Interval, Magnitude, ProducedAt,
    Quantity, Rational, RecordedAt, Statement, Unavailable, Unit, ValidAt,
};
use crate::instance::InstanceBody;
use crate::{ModuleVersion, QualifiedName, SymbolRef};

pub(super) struct Fields<'a>(&'a InstanceBody);

impl<'a> Fields<'a> {
    pub(super) fn new(
        body: &'a InstanceBody,
        count: usize,
    ) -> Result<Self, Unavailable> {
        if !body.roles.is_empty() || body.fields.len() != count {
            return Err(Unavailable);
        }
        Ok(Self(body))
    }

    pub(super) fn text(&self, key: &str) -> Result<&'a str, Unavailable> {
        self.0
            .fields
            .get(key)
            .and_then(serde_json::Value::as_str)
            .filter(|text| (1..=256).contains(&text.len()))
            .ok_or(Unavailable)
    }

    fn decimal<T: FromStr + Display>(
        &self,
        key: &str,
    ) -> Result<T, Unavailable> {
        let text = self.text(key)?;
        let value = text.parse::<T>().map_err(|_| Unavailable)?;
        if value.to_string() != text {
            return Err(Unavailable);
        }
        Ok(value)
    }

    pub(super) fn symbol(
        &self,
        module: &str,
        version: &str,
        name: &str,
    ) -> Result<SymbolRef, Unavailable> {
        let module = ModuleVersion::new(
            self.text(module)?.parse().map_err(|_| Unavailable)?,
            self.text(version)?.parse().map_err(|_| Unavailable)?,
        );
        Ok(module
            .reference(self.text(name)?.parse().map_err(|_| Unavailable)?))
    }

    fn statement(&self) -> Result<Statement, Unavailable> {
        Ok(Statement::new(
            self.symbol("modelModule", "modelVersion", "modelName")?,
            self.decimal::<NonZeroU64>("statementId")?,
        ))
    }

    fn unit(&self) -> Result<SymbolRef, Unavailable> {
        self.symbol("unitModule", "unitVersion", "unitName")
    }

    fn fraction(
        &self,
        numerator: &str,
        denominator: &str,
    ) -> Result<Rational, Unavailable> {
        let parts = (self.decimal(numerator)?, self.decimal(denominator)?);
        let value =
            Rational::new(parts.0, parts.1).map_err(|_| Unavailable)?;
        if value.parts() != parts {
            return Err(Unavailable);
        }
        Ok(value)
    }

    fn timing(
        &self,
    ) -> Result<(Interval, ProducedAt, RecordedAt), Unavailable> {
        let interval = Interval::new(
            ValidAt(self.decimal("startMicros")?),
            ValidAt(self.decimal("endMicros")?),
        )
        .map_err(|_| Unavailable)?;
        let produced = ProducedAt(self.decimal("producedMicros")?);
        let recorded = RecordedAt(self.decimal("recordedMicros")?);
        if produced.0 > recorded.0 {
            return Err(Unavailable);
        }
        Ok((interval, produced, recorded))
    }

    fn basis(&self) -> Result<Basis, Unavailable> {
        match self.text("basis")? {
            "Assertion" => Ok(Basis::Assertion),
            "Observation" => Ok(Basis::Observation),
            "Hypothesis" => Ok(Basis::Hypothesis),
            "Proof" => Ok(Basis::Proof),
            "Refutation" => Ok(Basis::Refutation),
            "Prediction" => Ok(Basis::Prediction),
            "Intervention" => Ok(Basis::Intervention),
            "Retraction" => Ok(Basis::Retraction),
            _ => Err(Unavailable),
        }
    }

    fn attitude(&self) -> Result<Attitude, Unavailable> {
        match self.text("attitude")? {
            "Support" => Ok(Attitude::Support),
            "Refute" => Ok(Attitude::Refute),
            "Hypothesis" => Ok(Attitude::Hypothesis),
            "Withdraw" => Ok(Attitude::Withdraw),
            _ => Err(Unavailable),
        }
    }
}

/// A decoded `gol.operations.UnitDefinition` at a pinned catalog revision.
pub struct UnitDefinition {
    symbol: SymbolRef,
    unit: Unit,
}

impl UnitDefinition {
    /// Reads exact exponents, coefficients and nominal quantity kind.
    ///
    /// # Errors
    ///
    /// Rejects wrong shapes, numeric widths, noncanonical fractions,
    /// invalid symbols and nonpositive scales.
    pub fn decode(body: &InstanceBody) -> Result<Self, Unavailable> {
        let f = Fields::new(body, 17)?;
        let dimension = Dimension::new([
            f.decimal("length")?,
            f.decimal("mass")?,
            f.decimal("time")?,
            f.decimal("current")?,
            f.decimal("temperature")?,
            f.decimal("amount")?,
            f.decimal("luminousIntensity")?,
        ]);
        let unit = Unit::new(
            f.symbol("kindModule", "kindVersion", "kindName")?,
            dimension,
            f.fraction("scaleNumerator", "scaleDenominator")?,
            f.fraction("offsetNumerator", "offsetDenominator")?,
        )
        .map_err(|_| Unavailable)?;
        Ok(Self {
            symbol: f.unit()?,
            unit,
        })
    }

    /// Returns the nominal unit symbol.
    #[must_use]
    pub const fn symbol(&self) -> &SymbolRef {
        &self.symbol
    }

    /// Returns the exact conversion parameters.
    #[must_use]
    pub const fn unit(&self) -> &Unit {
        &self.unit
    }

    /// Transfers the validated definition to a catalog constructor.
    #[must_use]
    pub fn into_entry(self) -> (SymbolRef, Unit) {
        (self.symbol, self.unit)
    }
}

/// A decoded `gol.operations.ObservationRecord` before catalog resolution.
pub struct ObservationRecord {
    issuer: QualifiedName,
    observation: Box<str>,
    quality: Box<str>,
    procedure: Box<str>,
    unit: SymbolRef,
    value: Rational,
    magnitude: Magnitude,
    timing: (Interval, ProducedAt, RecordedAt),
}

impl ObservationRecord {
    /// Reads a measurement from a previously admitted operational entity.
    ///
    /// # Errors
    ///
    /// Rejects malformed identities, times, revisions and coordinates.
    pub fn decode(body: &InstanceBody) -> Result<Self, Unavailable> {
        let f = Fields::new(body, 14)?;
        Ok(Self {
            issuer: f.text("issuer")?.parse().map_err(|_| Unavailable)?,
            observation: local_key(f.text("observationId")?)?,
            quality: local_key(f.text("qualityId")?)?,
            procedure: local_key(f.text("procedureId")?)?,
            unit: f.unit()?,
            value: f.fraction("numerator", "denominator")?,
            magnitude: match f.text("magnitude")? {
                "Point" => Magnitude::Point,
                "Difference" => Magnitude::Difference,
                _ => return Err(Unavailable),
            },
            timing: f.timing()?,
        })
    }

    /// Returns the issuer and local observation, quality and procedure keys.
    #[must_use]
    pub fn identities(&self) -> (&QualifiedName, &str, &str, &str) {
        (
            &self.issuer,
            &self.observation,
            &self.quality,
            &self.procedure,
        )
    }

    /// Returns validity, production and recording on the caller's timeline.
    #[must_use]
    pub const fn timing(&self) -> (Interval, ProducedAt, RecordedAt) {
        self.timing
    }

    /// Returns the required unit symbol including its exact version.
    #[must_use]
    pub const fn unit(&self) -> &SymbolRef {
        &self.unit
    }

    /// Resolves the canonical coordinate against the exact catalog entry.
    ///
    /// # Errors
    ///
    /// A different unit or revision is never an implicit conversion.
    pub fn quantity<'a>(
        &self,
        definition: &'a UnitDefinition,
    ) -> Result<Quantity<'a>, Unavailable> {
        if self.unit != definition.symbol {
            return Err(Unavailable);
        }
        Ok(Quantity::new(&definition.unit, self.value, self.magnitude))
    }
}

/// A decoded `gol.operations.EvidenceRevision`. Appending to the pinned
/// history additionally checks sequence, predecessor and recording order.
pub struct Revision {
    statement: Statement,
    index: NonZeroU32,
    basis: Basis,
    assertion: Assertion,
}

impl Revision {
    /// Reads one assertion, including its epistemic contribution.
    ///
    /// # Errors
    ///
    /// Rejects invalid keys and times, cyclic correction references,
    /// contradictory category tags and noncanonical values.
    pub fn decode(body: &InstanceBody) -> Result<Self, Unavailable> {
        let optional = body.fields.get("replaces");
        let f = Fields::new(body, 11 + usize::from(optional.is_some()))?;
        let statement = f.statement()?;
        let index = f.decimal::<NonZeroU32>("revision")?;
        let replaces = optional
            .filter(|v| !v.is_null())
            .map(|_| f.decimal::<NonZeroU32>("replaces"))
            .transpose()?;
        if index.get() > 4096 || replaces.is_some_and(|prior| prior >= index) {
            return Err(Unavailable);
        }
        let basis = f.basis()?;
        let attitude = f.attitude()?;
        if !basis.admits(attitude) {
            return Err(Unavailable);
        }
        let (validity, produced, recorded) = f.timing()?;
        let assertion =
            Assertion::new(validity, produced, recorded, attitude, replaces)
                .map_err(|_| Unavailable)?;
        Ok(Self {
            statement,
            index,
            basis,
            assertion,
        })
    }

    /// Returns the pinned model and proposition.
    #[must_use]
    pub const fn statement(&self) -> &Statement {
        &self.statement
    }

    /// Returns the one-based local revision.
    #[must_use]
    pub const fn index(&self) -> NonZeroU32 {
        self.index
    }

    /// Returns the claimed source category, pending external verification.
    #[must_use]
    pub const fn basis(&self) -> Basis {
        self.basis
    }

    /// Returns the typed temporal contribution.
    #[must_use]
    pub const fn assertion(&self) -> Assertion {
        self.assertion
    }
}

impl super::SecuredHistory {
    /// Starts reconstruction against an authenticated
    /// `gol.operations.HistorySnapshot` record. The commitment is the
    /// lowercase hex snapshot pin established independently by the host.
    ///
    /// # Errors
    ///
    /// Refuses a different commitment, malformed identity, unexpected
    /// fields or too many revisions.
    pub fn from_manifest(
        body: &InstanceBody,
        boundary: super::Dependency,
    ) -> Result<Self, Unavailable> {
        use std::fmt::Write as _;
        let fields = Fields::new(body, 6)?;
        let mut expected = String::with_capacity(64);
        for byte in boundary.partition().commitments().1 {
            write!(expected, "{byte:02x}").map_err(|_| Unavailable)?;
        }
        if fields.text("commitment")? != expected {
            return Err(Unavailable);
        }
        Self::new(
            fields.statement()?,
            boundary,
            fields.decimal("revisionCount")?,
        )
    }
}
