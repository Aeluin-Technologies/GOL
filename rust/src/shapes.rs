//! Versioned, immutable structural contracts with explicit nominal ancestry.
//!
//! Every reference is local to one pinned module. A declaration gives the
//! minimum obligations of all its inhabitants. Validation is performed inside
//! the trusted reader. It never grants access or proves snapshot freshness.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::authorization::Flow;
use crate::{Classification, ModuleVersion, Name, QualifiedName, SymbolRef};

mod canonical;
mod check;
mod parser;
mod values;

const MAX_BODY: usize = 65_536;
const MAX_TYPES: usize = 128;
const MAX_FIELDS: usize = 32;
const MAX_NAME: usize = 128;

type Fields = BTreeMap<Name, Name>;
type Declarations = BTreeMap<Name, Declaration>;
type Relations = BTreeMap<Name, BTreeSet<Name>>;

/// A bounded diagnostic for trusted compilation and validation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// Unknown syntax, malformed annotation or invalid module pin.
    Syntax,
    /// Repeated declaration, field, variant, policy item or instantiation.
    Duplicate,
    /// A declaration references an unknown or inappropriate type.
    Reference,
    /// A refinement, contract or generic argument is incompatible.
    Incompatible,
    /// Cyclic ancestry or a concrete type without a finite inhabitant.
    Uninhabited,
    /// Source, schema or value exceeds the profile budget.
    Limit,
    /// A typed value violates its declared representation or constraints.
    Value,
    /// An encoded schema is malformed, noncanonical or unsupported.
    Encoding,
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "GOL type contract rejected ({self:?})")
    }
}

impl std::error::Error for Error {}

/// Static or observed constraints, including all conjunctive guard names.
/// The host binds guards to versioned authorities and live concrete objects.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Requirements {
    /// Effective IFC floor. A subject's clearance is independent.
    pub flow: Flow,
    /// Every guard must remain authorized, including indirect dependencies.
    pub obligations: BTreeSet<QualifiedName>,
}

impl Default for Requirements {
    fn default() -> Self {
        Self {
            flow: Flow::new(Classification::Public),
            obligations: BTreeSet::new(),
        }
    }
}

impl Requirements {
    /// Joins observed data and control, preserving both sets of obligations.
    #[must_use]
    pub fn join(&self, other: &Self) -> Self {
        Self {
            flow: self.flow.join(&other.flow),
            obligations: self
                .obligations
                .union(&other.obligations)
                .cloned()
                .collect(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Declaration {
    kind: Kind,
    policy: Requirements,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum Kind {
    Refine {
        base: Name,
        low: i64,
        high: i64,
    },
    Record {
        interface: bool,
        extends: Option<Name>,
        implements: BTreeSet<Name>,
        fields: Fields,
    },
    Union(Fields),
    Template {
        parameter: Name,
        bound: Name,
        fields: Fields,
    },
    Instance {
        template: Name,
        argument: Name,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum Layout {
    Integer(i64, i64),
    Boolean,
    Text,
    Record(Fields),
    Interface(Fields),
    Union(Fields),
}

impl Layout {
    fn fields(&self) -> Option<&Fields> {
        match self {
            Self::Interface(fields) | Self::Record(fields) => Some(fields),
            _ => None,
        }
    }
}

/// A checked, finite family of types. Compiler outputs have no unchecked
/// deserialization path. All lookups take names local to this exact schema.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Schema {
    module: ModuleVersion,
    declarations: Declarations,
    layouts: BTreeMap<Name, Layout>,
    supers: Relations,
    requirements: BTreeMap<Name, Requirements>,
}

impl Schema {
    /// Compiles the body of a native GOL types block. References may point
    /// forward. An abstract interface has no direct runtime representation.
    ///
    /// # Errors
    ///
    /// Rejects malformed declarations, unresolved names, invalid subtyping,
    /// uninhabited concrete types and work beyond the bounded profile.
    pub fn compile(body: &str) -> Result<Self, Error> {
        let (module, declarations) = parser::parse(body)?;
        let mut schema = Self {
            module,
            declarations,
            layouts: BTreeMap::new(),
            supers: Relations::new(),
            requirements: BTreeMap::new(),
        };
        schema.check()?;
        Ok(schema)
    }

    /// The exact scope of all nominal names and guards.
    #[must_use]
    pub fn module(&self) -> &ModuleVersion {
        &self.module
    }

    /// Checks immutable value substitutability in this closed schema.
    /// Access, permitted destinations and control dependencies are separate.
    #[must_use]
    pub fn assignable(&self, producer: &str, consumer: &str) -> bool {
        self.supers
            .get(producer)
            .is_some_and(|targets| targets.contains(consumer))
    }

    /// Checks external symbol pins before testing local substitutability.
    /// Callers must also authenticate the content commitment for this module.
    #[must_use]
    pub fn assignable_pinned(
        &self,
        producer: &SymbolRef,
        consumer: &SymbolRef,
    ) -> bool {
        [producer, consumer].into_iter().all(|symbol| {
            symbol.key().ontology() == self.module.ontology() &&
                symbol.version() == self.module.version()
        }) && self.assignable(
            producer.key().name().as_str(),
            consumer.key().name().as_str(),
        )
    }

    /// Enumerates every declared policy in nominal order, including unused
    /// templates. Use during admission to resolve guards and check authority.
    /// Built-in primitives have no authored policies.
    pub fn policies(&self) -> impl Iterator<Item = &Requirements> {
        self.declarations
            .values()
            .map(|declaration| &declaration.policy)
    }

    /// Checked closed integer interval, including the primitive integer.
    pub(crate) fn integer_bounds(&self, name: &Name) -> Option<(i64, i64)> {
        match self.layouts.get(name)? {
            Layout::Integer(low, high) => Some((*low, *high)),
            _ => None,
        }
    }

    /// Declared discriminants and payloads of this exact closed union.
    pub(crate) fn union_variants(
        &self,
        name: &Name,
    ) -> Option<&BTreeMap<Name, Name>> {
        match self.layouts.get(name)? {
            Layout::Union(variants) => Some(variants),
            _ => None,
        }
    }

    /// Exact materialized fields for a concrete record in this schema.
    /// Interfaces and non-record layouts cannot be constructed directly.
    pub(crate) fn record_fields(
        &self,
        name: &Name,
    ) -> Option<&BTreeMap<Name, Name>> {
        match self.layouts.get(name)? {
            Layout::Record(fields) => Some(fields),
            _ => None,
        }
    }

    /// Includes open declarations without layouts and built-in primitives
    /// without declarations when checking for ambiguous local names.
    pub(crate) fn contains_type_name(&self, name: &str) -> bool {
        self.declarations.contains_key(name) || self.layouts.contains_key(name)
    }

    /// Enumerates the effective floor of each ground type in name order.
    /// This includes primitives and interfaces but excludes open templates.
    pub fn floors(&self) -> impl Iterator<Item = (&Name, &Requirements)> {
        self.requirements.iter()
    }

    /// Includes all statically reachable members, discriminators, possible
    /// implementations and generic arguments before dispatch or inspection.
    ///
    /// # Errors
    ///
    /// Unknown names and unapplied generic constructors have no value layout.
    pub fn requirements(&self, name: &str) -> Result<&Requirements, Error> {
        self.requirements.get(name).ok_or(Error::Reference)
    }
}
