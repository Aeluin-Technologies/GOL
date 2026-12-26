//! Type-checked relational templates without Cartesian instantiation.

pub(super) mod replay;

use std::collections::{BTreeMap, BTreeSet};

use super::{Error, Origin, Polarity, Schema, Tuple, source};

mod checker;
pub(super) mod dynamic;
pub(super) mod equality;
mod index;
mod join;
mod maintenance;
mod postings;
mod wire;

// Physical work limits are on realized data, including the independent replay.
// String sizes, arity, variable and occurrence counts are bounded by the
// parser.
const ROWS: usize = 16_384;
const SUPPORTS: usize = 65_536;
const WORK: usize = 4_000_000;
const LOGICAL_BYTES: usize = 128 * 1024 * 1024;

struct Meter<'a> {
    remaining: usize,
    bytes: usize,
    cancelled: &'a dyn Fn() -> bool,
}

impl Meter<'_> {
    // Deterministic reservations for both phases. Each argument includes
    // owned strings, table slots, postings and sorted replay references.
    // These are logical byte charges, independent of allocator and host RSS.
    fn reserve(
        &mut self,
        fixed: usize,
        count: usize,
        unit: usize,
    ) -> Result<(), Error> {
        let cost = count
            .checked_mul(unit)
            .and_then(|n| n.checked_add(fixed))
            .ok_or(Error::Limit)?;
        self.bytes = self.bytes.checked_sub(cost).ok_or(Error::Limit)?;
        Ok(())
    }

    fn row(&mut self, tuple: &Tuple) -> Result<(), Error> {
        self.reserve(2048, tuple.values.len(), 640)
    }

    fn support(&mut self, count: usize) -> Result<(), Error> {
        // The support and up to two first-witness copies, including map nodes.
        self.reserve(2048, count, 768)
    }

    fn charge(&mut self) -> Result<(), Error> {
        self.remaining = self.remaining.checked_sub(1).ok_or(Error::Limit)?;
        if (self.cancelled)() {
            return Err(Error::Limit);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Step {
    depth: usize,
    witness: Option<Origin>,
}

#[derive(Default)]
struct Candidate {
    rows: BTreeMap<Tuple, Step>,
    supports: BTreeSet<Origin>,
}

/// In-memory relational schema. No publication or authorization capability.
#[derive(Debug, Eq, PartialEq)]
pub struct SparseProgram {
    schema: Schema,
}

impl SparseProgram {
    /// Checks the entire block including unused signatures without allocating
    /// absent tuples or clauses for unmatched substitutions.
    ///
    /// # Errors
    ///
    /// Returns a syntax, nominal typing, range restriction or budget error.
    pub fn compile(body: &str) -> Result<Self, Error> {
        let schema = source::parse(body)?;
        schema.validate()?;
        Ok(Self { schema })
    }

    /// Builds a signed extensional tuple. Evaluation validates it again under
    /// the receiving schema, even when constructed by another program.
    ///
    /// # Errors
    ///
    /// Refuses output relations, unknown values and arity mismatches.
    pub fn input(
        &self,
        predicate: &str,
        values: &[&str],
        polarity: Polarity,
    ) -> Result<Tuple, Error> {
        self.check_input(predicate, values.iter().copied())?;
        Ok(Tuple {
            predicate: predicate.to_owned(),
            values: values.iter().map(|v| (*v).to_owned()).collect(),
            polarity,
        })
    }

    fn check_input<'a>(
        &self,
        name: &str,
        values: impl ExactSizeIterator<Item = &'a str>,
    ) -> Result<(), Error> {
        let sig = self
            .schema
            .predicates
            .get(name)
            .filter(|s| s.input)
            .ok_or(Error::Input)?;
        self.check_values(sig, values)
    }

    fn check_values<'a>(
        &self,
        sig: &super::Signature,
        values: impl ExactSizeIterator<Item = &'a str>,
    ) -> Result<(), Error> {
        if sig.domains.len() != values.len() {
            return Err(Error::Type);
        }
        for (domain, value) in sig.domains.iter().zip(values) {
            if !self
                .schema
                .domains
                .get(domain)
                .is_some_and(|members| members.contains(value))
            {
                return Err(Error::Unknown);
            }
        }
        Ok(())
    }

    /// Runs an in-memory consistency audit on a single caller-admitted input
    /// set. The caller must protect even success, failure and timing as flows
    /// from the whole program and all relations, including empty inputs.
    /// No derived rows, authorization, receipt or publication are released.
    ///
    /// # Errors
    ///
    /// Rejects invalid or repeated inputs, budget exhaustion, cancellation
    /// and disagreement between indexed deduction and independent replay.
    pub fn audit(
        &self,
        facts: &[Tuple],
        cancelled: &dyn Fn() -> bool,
    ) -> Result<(), Error> {
        self.solve(facts, cancelled).map(drop)
    }

    fn solve(
        &self,
        facts: &[Tuple],
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Candidate, Error> {
        if facts.len() > ROWS {
            return Err(Error::Limit);
        }
        let mut meter = Meter {
            remaining: WORK,
            bytes: LOGICAL_BYTES,
            cancelled,
        };
        meter.charge()?;
        for fact in facts {
            meter.charge()?;
            self.check_input(
                fact.predicate(),
                fact.values().iter().map(String::as_str),
            )?;
        }
        let candidate = join::derive(&self.schema, facts, &mut meter)?;
        checker::verify(&self.schema, facts, &candidate, &mut meter)?;
        meter.charge()?;
        Ok(candidate)
    }
}

#[cfg(test)]
mod tests;
