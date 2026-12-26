//! Preserve source IDs and all indexed body positions alongside the forest.
//! Logical conjunction deduplication happens only after positional checks.

use std::collections::{BTreeMap, BTreeSet};

use super::super::{Candidate, checker, join, source};
use super::forest::Forest;
use super::{
    EqualityEdit, Error, Ledger, Meter, Policy, SparseProgram, Term, Tuple,
};
use crate::rules::{Literal, MAX_SOURCE, Schema};

struct Rule {
    head: Literal,
    body: Vec<Literal>,
}

struct Projection<'a> {
    forest: Forest<'a>,
    facts: BTreeMap<Tuple, Vec<u64>>,
    rules: BTreeMap<&'a str, Rule>,
}

pub(super) fn derive(
    program: &SparseProgram,
    policy: &Policy<'_>,
    ledger: &Ledger<'_>,
    meter: &mut Meter<'_>,
) -> Result<Candidate, Error> {
    let projection = Projection::new(&program.schema, policy, ledger, meter)?;
    let mut facts = Vec::new();
    for row in projection.facts.keys() {
        meter.charge()?;
        meter.row(row)?;
        facts.push(row.clone());
    }
    let rules = projection
        .rules
        .iter()
        .map(|(&name, rule)| (name, &rule.head, rule.body.iter()));
    let result = join::derive_ordered(&rules, &facts, meter)?;
    projection.verify(&program.schema, policy, ledger, &result, meter)?;
    Ok(result)
}

impl<'a> Projection<'a> {
    fn new(
        schema: &'a Schema,
        policy: &Policy<'a>,
        ledger: &Ledger<'a>,
        meter: &mut Meter<'_>,
    ) -> Result<Self, Error> {
        let forest = Forest::build(policy.members, ledger, meter)?;
        forest.verify(policy.members, ledger, meter)?;
        let mut facts = BTreeMap::<_, Vec<_>>::new();
        for (&id, &edit) in &ledger.originals {
            meter.charge()?;
            if ledger.active(id) &&
                let EqualityEdit::Fact { tuple, .. } = edit
            {
                meter.row(tuple)?;
                let mut row = tuple.clone();
                for (slot, value) in row.values.iter_mut().enumerate() {
                    if policy
                        .positions
                        .contains(&(row.predicate.as_str(), slot))
                    {
                        *value = forest.root(value)?.to_owned();
                    }
                }
                facts.entry(row).or_default().push(id);
            }
        }
        let mut rules = BTreeMap::new();
        for (name, rule) in &schema.clauses {
            let head = literal(&rule.head, policy, &forest, meter)?;
            let body = rule
                .body
                .iter()
                .map(|atom| literal(atom, policy, &forest, meter))
                .collect::<Result<_, _>>()?;
            rules.insert(name.as_str(), Rule { head, body });
        }
        Ok(Self {
            forest,
            facts,
            rules,
        })
    }

    fn verify(
        &self,
        schema: &Schema,
        policy: &Policy<'_>,
        ledger: &Ledger<'_>,
        model: &Candidate,
        meter: &mut Meter<'_>,
    ) -> Result<(), Error> {
        let facts = self.verify_facts(policy, ledger, meter)?;
        meter.reserve(MAX_SOURCE, 0, 0)?;
        let source = schema.source();
        meter.reserve(0, source.len(), 32)?;
        let mut logical = source::parse(&source)?;
        for (name, rule) in &mut logical.clauses {
            let retained =
                self.rules.get(name.as_str()).ok_or(Error::Fidelity)?;
            if rule.body.len() != retained.body.len() {
                return Err(Error::Fidelity);
            }
            self.verify_literal(
                &mut rule.head,
                &retained.head,
                policy,
                meter,
            )?;
            let mut body = BTreeSet::new();
            for (mut atom, expected) in std::mem::take(&mut rule.body)
                .into_iter()
                .zip(&retained.body)
            {
                self.verify_literal(&mut atom, expected, policy, meter)?;
                body.insert(atom);
            }
            rule.body = body;
        }
        logical.validate()?;
        checker::verify(&logical, &facts, model, meter)?;
        self.verify_paths(schema, policy, model, meter)
    }

    fn verify_literal(
        &self,
        original: &mut Literal,
        target: &Literal,
        policy: &Policy<'_>,
        meter: &mut Meter<'_>,
    ) -> Result<(), Error> {
        meter.charge()?;
        for (i, term) in original.arguments.iter_mut().enumerate() {
            if policy.positions.contains(&(original.predicate.as_str(), i)) &&
                let Term::Constant(value) = term
            {
                *value = self.forest.root(value)?.to_owned();
            }
        }
        if original != target {
            return Err(Error::Fidelity);
        }
        Ok(())
    }

    fn verify_facts(
        &self,
        policy: &Policy<'_>,
        ledger: &Ledger<'_>,
        meter: &mut Meter<'_>,
    ) -> Result<Vec<Tuple>, Error> {
        let mut seen = BTreeSet::new();
        let mut facts = Vec::new();
        for (row, ids) in &self.facts {
            if ids.is_empty() {
                return Err(Error::Fidelity);
            }
            for &id in ids {
                meter.charge()?;
                if !seen.insert(id) || !ledger.active(id) {
                    return Err(Error::Fidelity);
                }
                let Some(EqualityEdit::Fact { tuple, .. }) =
                    ledger.originals.get(&id)
                else {
                    return Err(Error::Fidelity);
                };
                self.check_row(tuple, row, policy)?;
            }
            meter.charge()?;
            meter.row(row)?;
            facts.push(row.clone());
        }
        for (&id, edit) in &ledger.originals {
            meter.charge()?;
            if ledger.active(id) &&
                matches!(edit, EqualityEdit::Fact { .. }) &&
                !seen.contains(&id)
            {
                return Err(Error::Fidelity);
            }
        }
        Ok(facts)
    }

    fn check_row(
        &self,
        raw: &Tuple,
        target: &Tuple,
        policy: &Policy<'_>,
    ) -> Result<(), Error> {
        if raw.predicate() != target.predicate() ||
            raw.polarity() != target.polarity() ||
            raw.values.len() != target.values.len()
        {
            return Err(Error::Fidelity);
        }
        for (i, (value, actual)) in
            raw.values.iter().zip(&target.values).enumerate()
        {
            let expected = if policy.positions.contains(&(raw.predicate(), i))
            {
                self.forest.root(value)?
            } else {
                value.as_str()
            };
            if actual != expected {
                return Err(Error::Fidelity);
            }
        }
        Ok(())
    }

    /// The rule and assignment locate every raw argument. Its path is
    /// shared by all uses of the same original key.
    fn verify_paths(
        &self,
        schema: &Schema,
        policy: &Policy<'_>,
        model: &Candidate,
        meter: &mut Meter<'_>,
    ) -> Result<(), Error> {
        for key in &model.supports {
            let raw = schema.clauses.get(key.rule()).ok_or(Error::Fidelity)?;
            let normalized =
                self.rules.get(key.rule()).ok_or(Error::Fidelity)?;
            for (original, actual) in raw
                .body
                .iter()
                .zip(&normalized.body)
                .chain([(&raw.head, &normalized.head)])
            {
                meter.charge()?;
                let tuple = checker::reconstruct(original, key.bindings())?;
                let target = checker::reconstruct(actual, key.bindings())?;
                self.check_row(&tuple, &target, policy)?;
                if !model.rows.contains_key(&target) {
                    return Err(Error::Fidelity);
                }
            }
        }
        Ok(())
    }
}

fn literal(
    original: &Literal,
    policy: &Policy<'_>,
    forest: &Forest<'_>,
    meter: &mut Meter<'_>,
) -> Result<Literal, Error> {
    meter.charge()?;
    meter.reserve(256, original.arguments.len(), 160)?;
    let mut arguments = Vec::new();
    for (slot, term) in original.arguments.iter().enumerate() {
        let enabled = policy
            .positions
            .contains(&(original.predicate.as_str(), slot));
        arguments.push(match term {
            Term::Variable(name) => Term::Variable(name.clone()),
            Term::Constant(key) if enabled => {
                Term::Constant(forest.root(key)?.to_owned())
            },
            Term::Constant(key) => Term::Constant(key.clone()),
        });
    }
    Ok(Literal {
        predicate: original.predicate.clone(),
        polarity: original.polarity,
        arguments,
    })
}
