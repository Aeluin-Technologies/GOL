//! Exact arithmetic over bounded dimensions and affine coordinates.

use std::collections::BTreeMap;
use std::fmt;
use std::num::NonZeroU32;

use crate::{SymbolRef, knowledge_kernel};

/// Reasons why an exact measurement cannot be represented or converted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MeasurementError {
    /// An exponent would leave the signed byte range.
    Exponent,
    /// The denominator was zero.
    Denominator,
    /// A reduced numerator or denominator exceeds the profile limit.
    Precision,
    /// A unit must preserve order.
    Scale,
    /// Kind, revision or dimension differs from the requested unit.
    Incompatible,
}

impl fmt::Display for MeasurementError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::Exponent => "dimension exponent outside the supported range",
            Self::Denominator => "zero rational denominator",
            Self::Precision => "exact result outside the supported range",
            Self::Scale => "nonpositive unit scale",
            Self::Incompatible => "incompatible quantity kinds or dimensions",
        })
    }
}

impl std::error::Error for MeasurementError {}

/// Exponents of length, mass, time, electric current, temperature, amount
/// of substance and luminous intensity, in that order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Dimension([i8; 7]);

impl Dimension {
    /// Constructs a vector in the standard axis order.
    #[must_use]
    pub const fn new(exponents: [i8; 7]) -> Self {
        Self(exponents)
    }

    /// Returns exponents in the same order used by the source vocabulary.
    #[must_use]
    pub const fn exponents(self) -> [i8; 7] {
        self.0
    }

    /// Computes the dimension of a product.
    ///
    /// # Errors
    ///
    /// Rejects overflow on any axis.
    pub fn product(self, rhs: Self) -> Result<Self, MeasurementError> {
        self.combine(rhs, false)
    }

    /// Computes the dimension of a quotient.
    ///
    /// # Errors
    ///
    /// Rejects overflow on any axis.
    pub fn quotient(self, rhs: Self) -> Result<Self, MeasurementError> {
        self.combine(rhs, true)
    }

    fn combine(
        mut self,
        rhs: Self,
        divide: bool,
    ) -> Result<Self, MeasurementError> {
        for (lhs, right) in self.0.iter_mut().zip(rhs.0) {
            *lhs = knowledge_kernel::exponent(*lhs, right, divide)
                .ok_or(MeasurementError::Exponent)?;
        }
        Ok(self)
    }
}

/// A reduced fraction with positive denominator. Zero has denominator one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Rational {
    numerator: i64,
    denominator: NonZeroU32,
}

impl From<i64> for Rational {
    fn from(numerator: i64) -> Self {
        Self {
            numerator,
            denominator: NonZeroU32::MIN,
        }
    }
}

impl Rational {
    /// Reduces the fraction without rounding.
    ///
    /// # Errors
    ///
    /// A zero denominator is invalid.
    pub fn new(
        numerator: i64,
        denominator: u32,
    ) -> Result<Self, MeasurementError> {
        Self::reduce(i128::from(numerator), i128::from(denominator))
    }

    /// Returns the canonical numerator and positive denominator.
    #[must_use]
    pub const fn parts(self) -> (i64, u32) {
        (self.numerator, self.denominator.get())
    }

    fn wide(self) -> (i128, i128) {
        (
            i128::from(self.numerator),
            i128::from(self.denominator.get()),
        )
    }

    fn reduce(n: i128, d: i128) -> Result<Self, MeasurementError> {
        if d <= 0 {
            return Err(MeasurementError::Denominator);
        }
        let mut gcd = n.checked_abs().ok_or(MeasurementError::Precision)?;
        let mut remainder = d;
        while remainder != 0 {
            (gcd, remainder) = (remainder, gcd % remainder);
        }
        let numerator =
            i64::try_from(n / gcd).map_err(|_| MeasurementError::Precision)?;
        let denominator =
            u32::try_from(d / gcd).map_err(|_| MeasurementError::Precision)?;
        Ok(Self {
            numerator,
            denominator: NonZeroU32::new(denominator)
                .ok_or(MeasurementError::Denominator)?,
        })
    }

    // Products use at most 126 magnitude bits. Sums of two cross-products
    // use at most 96. Narrow only after reducing each elementary result.
    fn multiply(self, factor: Self) -> Result<Self, MeasurementError> {
        let (a, b) = self.parts();
        let (c, d) = factor.parts();
        Self::reduce(
            knowledge_kernel::product(a, c),
            i128::from(b) * i128::from(d),
        )
    }

    fn divide_by_scale(self, scale: Self) -> Result<Self, MeasurementError> {
        let (a, b) = self.wide();
        let (c, d) = scale.wide();
        Self::reduce(a * d, b * c)
    }

    fn shift(
        self,
        offset: Self,
        direction: Direction,
    ) -> Result<Self, MeasurementError> {
        let (a, b) = self.parts();
        let (c, d) = offset.parts();
        let numerator = knowledge_kernel::shift(
            a,
            b,
            c,
            d,
            matches!(direction, Direction::FromBase),
        );
        Self::reduce(numerator, i128::from(b) * i128::from(d))
    }
}

#[derive(Clone, Copy)]
enum Direction {
    ToBase,
    FromBase,
}

/// A unit resolved against a trusted quantity kind and its pinned dimension.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Unit {
    kind: SymbolRef,
    dimension: Dimension,
    scale: Rational,
    offset: Rational,
}

impl Unit {
    /// Specifies the affine map from local points to coherent coordinates.
    /// The caller validates the dimension and coefficients against a catalog.
    ///
    /// # Errors
    ///
    /// Zero and negative scales are invalid.
    pub fn new(
        kind: SymbolRef,
        dimension: Dimension,
        scale: Rational,
        offset: Rational,
    ) -> Result<Self, MeasurementError> {
        if scale.numerator <= 0 {
            return Err(MeasurementError::Scale);
        }
        Ok(Self {
            kind,
            dimension,
            scale,
            offset,
        })
    }

    /// Returns the exact nominal quantity kind.
    #[must_use]
    pub const fn kind(&self) -> &SymbolRef {
        &self.kind
    }

    /// Returns the physical dimension of this unit.
    #[must_use]
    pub const fn dimension(&self) -> Dimension {
        self.dimension
    }
}

/// Immutable catalog of at most 4,096 unit symbols in one authorized snapshot.
pub struct Catalog {
    units: BTreeMap<SymbolRef, Unit>,
}

impl Catalog {
    /// Indexes authenticated definitions and checks nominal coherence.
    /// The caller verifies the exact source pin and complete catalog.
    ///
    /// # Errors
    ///
    /// Rejects redefinitions, competing dimensions for a kind and capacity
    /// overflow. A new revision requires a fresh catalog.
    pub fn new(
        definitions: impl IntoIterator<Item = (SymbolRef, Unit)>,
    ) -> Result<Self, super::Unavailable> {
        let mut units = BTreeMap::new();
        let mut kinds = BTreeMap::new();
        for (symbol, unit) in definitions {
            if units.len() >= 4096 ||
                kinds
                    .insert(unit.kind.clone(), unit.dimension)
                    .is_some_and(|prior| prior != unit.dimension) ||
                units.insert(symbol, unit).is_some()
            {
                return Err(super::Unavailable);
            }
        }
        Ok(Self { units })
    }

    /// Looks up a unit at the exact declared module revision.
    ///
    /// # Errors
    ///
    /// Reports an unresolved symbol without guessing another revision.
    pub fn resolve(
        &self,
        symbol: &SymbolRef,
    ) -> Result<&Unit, super::Unavailable> {
        self.units.get(symbol).ok_or(super::Unavailable)
    }
}

/// Determines whether a change of origin affects the coordinate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Magnitude {
    /// Absolute position in an affine space.
    Point,
    /// Displacement with no dependence on the origin.
    Difference,
}

/// One exact coordinate in a borrowed unit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Quantity<'a> {
    unit: &'a Unit,
    value: Rational,
    magnitude: Magnitude,
}

impl<'a> Quantity<'a> {
    /// Pairs a coordinate and its interpretation with a resolved unit.
    #[must_use]
    pub const fn new(
        unit: &'a Unit,
        value: Rational,
        magnitude: Magnitude,
    ) -> Self {
        Self {
            unit,
            value,
            magnitude,
        }
    }

    /// Returns the exact coordinate in the current unit.
    #[must_use]
    pub const fn value(self) -> Rational {
        self.value
    }

    /// Returns the current unit.
    #[must_use]
    pub const fn unit(self) -> &'a Unit {
        self.unit
    }

    /// Returns the affine interpretation of the coordinate.
    #[must_use]
    pub const fn magnitude(self) -> Magnitude {
        self.magnitude
    }

    /// Converts through the coherent coordinate system, preserving the tag.
    ///
    /// # Errors
    ///
    /// Rejects differing quantity kinds, revisions or dimensions and
    /// any intermediate fraction outside the exact representation.
    pub fn convert(
        self,
        target: &Unit,
    ) -> Result<Quantity<'_>, MeasurementError> {
        if !knowledge_kernel::compatible(
            self.unit.kind == target.kind,
            self.unit.dimension == target.dimension,
        ) {
            return Err(MeasurementError::Incompatible);
        }
        let scaled = self.value.multiply(self.unit.scale)?;
        let adjusted = match self.magnitude {
            Magnitude::Point => scaled
                .shift(self.unit.offset, Direction::ToBase)?
                .shift(target.offset, Direction::FromBase)?,
            Magnitude::Difference => scaled,
        };
        Ok(Quantity::new(
            target,
            adjusted.divide_by_scale(target.scale)?,
            self.magnitude,
        ))
    }
}
