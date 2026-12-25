//! Bounded ground deduction over a single authorized snapshot.
//!
//! The host authenticates the tenant, program, dictionary, facts and revision
//! independently. Only [`verify`] constructs certified models. Neither a model
//! nor a certificate confers any authority to access or publish data. Observe
//! all input, branch and lookup labels even for empty results and errors.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

mod checker;
mod engine;

pub use checker::{Model, verify};
pub use engine::{Engine, Reference};

const MAX_FACTS: usize = 4096;
const MAX_RULES: usize = 4096;
const MAX_PREMISES: usize = 32;

/// Nominal tuple key within the pinned ground dictionary.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Atom(pub u16);

/// Stable ground rule key within the pinned program.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct RuleId(pub u16);

/// Reason an input or a certificate cannot be used in this profile.
/// The host controls whether diagnostics may be released.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// A size or arity violates the profile bounds.
    Limit,
    /// Repeated premise, fact or rule identifier.
    Duplicate,
    /// Missing scope component, stale input or incompatible scope.
    Scope,
    /// Unknown rule, missing premise, redundant step or incomplete closure.
    Proof,
}

impl fmt::Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::Limit => "ground profile limit violated",
            Self::Duplicate => "duplicate ground input",
            Self::Scope => "incompatible ground scope",
            Self::Proof => "invalid ground derivation",
        })
    }
}

impl std::error::Error for Error {}

/// Host-supplied identity of one immutable ground database.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Scope {
    tenant: [u8; 32],
    program: [u8; 32],
    revision: u64,
}

impl Scope {
    /// Binds opaque commitments to a positive snapshot revision.
    ///
    /// # Errors
    ///
    /// Rejects an all-zero commitment or revision zero.
    pub fn new(
        tenant: [u8; 32],
        program: [u8; 32],
        revision: u64,
    ) -> Result<Self, Error> {
        if tenant == [0; 32] || program == [0; 32] || revision == 0 {
            return Err(Error::Scope);
        }
        Ok(Self {
            tenant,
            program,
            revision,
        })
    }

    /// Tenant commitment established by the host.
    pub fn tenant(&self) -> &[u8; 32] {
        &self.tenant
    }

    /// Commitment to the profile, nominal dictionary and rules.
    pub fn program(&self) -> &[u8; 32] {
        &self.program
    }

    /// Positive logical revision within the tenant and program.
    pub fn revision(&self) -> u64 {
        self.revision
    }
}

fn distinct(atoms: &[Atom]) -> Result<BTreeSet<Atom>, Error> {
    let set = atoms.iter().copied().collect::<BTreeSet<_>>();
    if set.len() != atoms.len() {
        return Err(Error::Duplicate);
    }
    Ok(set)
}

/// A ground definite clause. Every body member is required for its head.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Rule {
    id: RuleId,
    body: BTreeSet<Atom>,
    head: Atom,
}

impl Rule {
    /// Builds a bounded conjunction. Supply unconditional inputs as facts.
    ///
    /// # Errors
    ///
    /// Rejects bodies outside 1..=32 premises or containing duplicates.
    pub fn new(id: RuleId, body: &[Atom], head: Atom) -> Result<Self, Error> {
        if !(1..=MAX_PREMISES).contains(&body.len()) {
            return Err(Error::Limit);
        }
        Ok(Self {
            id,
            body: distinct(body)?,
            head,
        })
    }

    /// Key used by proof steps and alternative supports.
    pub fn id(&self) -> RuleId {
        self.id
    }

    /// Conjunctive premises.
    pub fn body(&self) -> &BTreeSet<Atom> {
        &self.body
    }

    /// Sole conclusion.
    pub fn head(&self) -> Atom {
        self.head
    }
}

/// Complete finite input, bounded before copying or expanding rules.
#[derive(Clone, Debug)]
pub struct Snapshot {
    scope: Scope,
    facts: BTreeSet<Atom>,
    rules: BTreeMap<RuleId, Rule>,
}

impl Snapshot {
    /// Copies the exact ground input supplied by the authority.
    ///
    /// # Errors
    ///
    /// Rejects more than 4,096 facts or 4,096 rules, repeated facts,
    /// and duplicate rule keys.
    pub fn new(
        scope: Scope,
        facts: &[Atom],
        rules: &[Rule],
    ) -> Result<Self, Error> {
        if facts.len() > MAX_FACTS || rules.len() > MAX_RULES {
            return Err(Error::Limit);
        }
        let facts = distinct(facts)?;
        let mut indexed = BTreeMap::new();
        for rule in rules {
            if indexed.insert(rule.id, rule.clone()).is_some() {
                return Err(Error::Duplicate);
            }
        }
        Ok(Self {
            scope,
            facts,
            rules: indexed,
        })
    }

    /// Independent scope against which to replay certificates.
    pub fn scope(&self) -> Scope {
        self.scope
    }

    /// Extensional facts before applying rules.
    pub fn facts(&self) -> &BTreeSet<Atom> {
        &self.facts
    }

    /// Ground rules, including disabled clauses.
    pub fn rules(&self) -> &BTreeMap<RuleId, Rule> {
        &self.rules
    }

    fn rule(&self, id: RuleId) -> Result<&Rule, Error> {
        self.rules.get(&id).ok_or(Error::Proof)
    }
}

/// Untrusted ordered first witnesses. Replay with [`verify`] before use.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Certificate {
    scope: Scope,
    steps: Vec<RuleId>,
}

impl Certificate {
    /// Imports a trace from a potentially untrusted generator.
    ///
    /// # Errors
    ///
    /// Rejects more than 4,096 steps. Semantic checks occur during replay.
    pub fn new(scope: Scope, steps: &[RuleId]) -> Result<Self, Error> {
        if steps.len() > MAX_RULES {
            return Err(Error::Limit);
        }
        Ok(Self {
            scope,
            steps: steps.to_vec(),
        })
    }

    /// Scope asserted by the generator.
    pub fn scope(&self) -> Scope {
        self.scope
    }

    /// Ordered rule keys. Facts are supplied independently.
    pub fn steps(&self) -> &[RuleId] {
        &self.steps
    }
}
