//! Finite typed relational rules, signed atoms and checked grounding.
//!
//! The caller authenticates the enclosing module, revision and complete
//! input relation set before evaluation. A verified program grants no access.
//! Both polarities are positive atoms. Absence implies neither polarity.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::deduction::{Atom, Rule, RuleId, Scope, Snapshot};

mod audit;
mod expand;
mod source;
mod sparse;
pub use sparse::SparseProgram;
pub use sparse::dynamic::{ProjectedCut, ProjectedFact, ProjectionPlan};
pub use sparse::equality::{EqualityEdit, EqualityPlan};
pub use sparse::replay::{
    StaticAdmission, StaticEvidence, StaticProof, StaticProofPin,
    StaticSegment,
};
mod typing;
mod wire;

const MAX_SOURCE: usize = 65_536;
const MAX_TUPLES: usize = 16_384;
const MAX_RULES: usize = 4_096;
const MAX_ARITY: usize = 8;
const MAX_DOMAIN: usize = 256;
const MAX_VARIABLES: usize = 16;
const MAX_BODY: usize = 32;

/// Errors are deliberately free of source text and tuple values.
/// Even a category may require authorization before disclosure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// Invalid or incomplete relational syntax.
    Syntax,
    /// Repeated name, domain element, source premise or fact.
    Duplicate,
    /// Unknown identifier or nominal domain member.
    Unknown,
    /// Arity or nominal domain mismatch.
    Type,
    /// Unbound output variable or attempt to derive an input relation.
    Unsafe,
    /// The program exceeds the finite profile.
    Limit,
    /// An executable clause, dictionary, origin or wire image is invalid.
    Fidelity,
    /// Unknown input atom or assertion of a derived relation.
    Input,
    /// The supplied program commitment differs from the checked program.
    Scope,
}

impl fmt::Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "relational program error ({self:?})")
    }
}

impl std::error::Error for Error {}

/// Independent evidence channels. Refutation never uses a failed lookup.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Polarity {
    /// Explicit positive evidence.
    Support,
    /// Explicit opposing evidence.
    Refute,
}

/// A fully resolved tuple within a single program.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Tuple {
    predicate: String,
    values: Vec<String>,
    polarity: Polarity,
}

impl Tuple {
    /// Relation declared by the source.
    pub fn predicate(&self) -> &str {
        &self.predicate
    }

    /// Arguments in signature order, including repeated values.
    pub fn values(&self) -> &[String] {
        &self.values
    }

    /// Evidence channel for this tuple.
    pub fn polarity(&self) -> Polarity {
        self.polarity
    }
}

/// A source rule identifier and the exact assignment that produced a clause.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Origin {
    rule: String,
    bindings: BTreeMap<String, String>,
}

impl Origin {
    /// Unique source rule name.
    pub fn rule(&self) -> &str {
        &self.rule
    }

    /// Variable names without the question mark, in lexical order.
    pub fn bindings(&self) -> &BTreeMap<String, String> {
        &self.bindings
    }
}

#[derive(Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Term {
    Constant(String),
    Variable(String),
}

#[derive(Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Literal {
    predicate: String,
    polarity: Polarity,
    arguments: Vec<Term>,
}

#[derive(Debug, Eq, PartialEq)]
struct Clause {
    head: Literal,
    body: BTreeSet<Literal>,
}

#[derive(Debug, Eq, PartialEq)]
struct Signature {
    input: bool,
    domains: Vec<String>,
}

#[derive(Debug, Default, Eq, PartialEq)]
struct Schema {
    domains: BTreeMap<String, BTreeSet<String>>,
    predicates: BTreeMap<String, Signature>,
    clauses: BTreeMap<String, Clause>,
}

type Variables = BTreeMap<String, String>;

/// Immutable profile 1 program. Atom and clause identifiers have meaning
/// only under this program's commitment and the enclosing authority.
#[derive(Debug)]
pub struct Program {
    schema: Schema,
    keys: BTreeMap<Tuple, Atom>,
    dictionary: Vec<Tuple>,
    rules: Vec<Rule>,
    origins: Vec<Origin>,
    encoding: Vec<u8>,
}

impl Program {
    /// Compiles the contents of a GOL rules block. Checks product sizes
    /// before materialization, then audits the resulting finite grounding.
    ///
    /// # Errors
    ///
    /// Rejects syntax, name, arity, nominal type, safety and budget errors
    /// as well as a grounding that fails independent replay.
    pub fn compile(body: &str) -> Result<Self, Error> {
        let schema = source::parse(body)?;
        let plan = schema.plan()?;
        let mut program = Self::expand(schema, &plan)?;
        program.audit()?;
        program.encoding = program.encode(&plan)?;
        Ok(program)
    }

    /// All input and derived relations, even when they have no facts.
    /// Include controls and labels for all these relations before inference.
    pub fn predicates(&self) -> impl Iterator<Item = &str> {
        self.schema.predicates.keys().map(String::as_str)
    }

    /// Whether a relation can be supplied as an extensional input.
    pub fn is_input(&self, predicate: &str) -> Option<bool> {
        self.schema.predicates.get(predicate).map(|p| p.input)
    }

    /// Ordered nominal domains of a declared relation.
    pub fn signature(&self, predicate: &str) -> Option<&[String]> {
        self.schema
            .predicates
            .get(predicate)
            .map(|p| p.domains.as_slice())
    }

    /// All declared constants of a nominal domain.
    pub fn domain(&self, name: &str) -> Option<&BTreeSet<String>> {
        self.schema.domains.get(name)
    }

    /// Resolves an assertion or query against the typed dictionary.
    ///
    /// # Errors
    ///
    /// Rejects undeclared predicates, wrong arity and out-of-domain values.
    pub fn atom(
        &self,
        name: &str,
        values: &[&str],
        polarity: Polarity,
    ) -> Result<Atom, Error> {
        let signature = self.signature(name).ok_or(Error::Unknown)?;
        if values.len() != signature.len() {
            return Err(Error::Type);
        }
        if values.iter().any(|v| v.len() > source::MAX_NAME) {
            return Err(Error::Limit);
        }
        let tuple = Tuple {
            predicate: name.to_owned(),
            values: values.iter().map(|value| (*value).to_owned()).collect(),
            polarity,
        };
        self.keys.get(&tuple).copied().ok_or(Error::Unknown)
    }

    /// Resolve a local atom back to its signed tuple.
    pub fn tuple(&self, atom: Atom) -> Option<&Tuple> {
        self.dictionary.get(usize::from(atom.0))
    }

    /// Complete dictionary in ascending identifier order.
    pub fn tuples(&self) -> impl Iterator<Item = (Atom, &Tuple)> {
        (0..=u16::MAX).map(Atom).zip(&self.dictionary)
    }

    /// All clauses, including cyclic clauses and alternative grounds.
    pub fn rules(&self) -> &[Rule] {
        &self.rules
    }

    /// Resolve a ground witness back to the source rule and substitution.
    pub fn origin(&self, id: RuleId) -> Option<&Origin> {
        self.origins.get(usize::from(id.0))
    }

    /// Build a complete snapshot from an authenticated set of input facts.
    /// The host must bind all atom keys to this dictionary before use.
    ///
    /// # Errors
    ///
    /// Refuses a foreign program digest, more than 4,096 facts, repeated
    /// assertions, undeclared tuples and directly asserted conclusions.
    pub fn snapshot(
        &self,
        scope: Scope,
        facts: &[Atom],
    ) -> Result<Snapshot, Error> {
        if facts.len() > 4096 {
            return Err(Error::Limit);
        }
        if scope.program() != &self.digest()? {
            return Err(Error::Scope);
        }
        for &fact in facts {
            let tuple = self.tuple(fact).ok_or(Error::Input)?;
            if self.is_input(tuple.predicate()) != Some(true) {
                return Err(Error::Input);
            }
        }
        Snapshot::new(scope, facts, &self.rules).map_err(|_| Error::Duplicate)
    }
}
