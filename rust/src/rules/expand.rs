//! Deterministic mixed-radix expansion of a preflighted plan.

use std::collections::{BTreeMap, BTreeSet};

use super::typing::Plan;
use super::{Error, Literal, Origin, Polarity, Program, Schema, Term, Tuple};
use crate::deduction::{Atom, Rule, RuleId};
use crate::knowledge_kernel::coordinate;

impl Schema {
    fn point<'a>(
        &self,
        domains: impl DoubleEndedIterator<Item = &'a String>,
        mut rank: usize,
    ) -> Result<Vec<String>, Error> {
        let mut values = Vec::new();
        for domain in domains.rev() {
            let members = self.domains.get(domain).ok_or(Error::Fidelity)?;
            let (rest, position) =
                coordinate(rank, members.len()).ok_or(Error::Fidelity)?;
            values.push(
                members.iter().nth(position).ok_or(Error::Fidelity)?.clone(),
            );
            rank = rest;
        }
        if rank != 0 {
            return Err(Error::Fidelity);
        }
        values.reverse();
        Ok(values)
    }
}

impl Program {
    fn register(&mut self, tuple: Tuple) -> Result<(), Error> {
        let id = Atom(
            u16::try_from(self.dictionary.len()).map_err(|_| Error::Limit)?,
        );
        if self.keys.insert(tuple.clone(), id).is_some() {
            return Err(Error::Fidelity);
        }
        self.dictionary.push(tuple);
        Ok(())
    }

    fn dictionary(&mut self, plan: &Plan) -> Result<(), Error> {
        for (name, count) in &plan.predicates {
            for rank in 0..*count {
                let domains = self.signature(name).ok_or(Error::Fidelity)?;
                let values = self.schema.point(domains.iter(), rank)?;
                self.register(Tuple {
                    predicate: name.clone(),
                    values: values.clone(),
                    polarity: Polarity::Support,
                })?;
                self.register(Tuple {
                    predicate: name.clone(),
                    values,
                    polarity: Polarity::Refute,
                })?;
            }
        }
        Ok(())
    }

    fn resolve(
        &self,
        literal: &Literal,
        origin: &Origin,
    ) -> Result<Atom, Error> {
        let values = literal
            .arguments
            .iter()
            .map(|term| match term {
                Term::Constant(value) => Ok(value.as_str()),
                Term::Variable(name) => origin
                    .bindings
                    .get(name)
                    .map(String::as_str)
                    .ok_or(Error::Fidelity),
            })
            .collect::<Result<Vec<_>, _>>()?;
        self.atom(&literal.predicate, &values, literal.polarity)
    }

    fn instantiate(&self, origin: &Origin) -> Result<Rule, Error> {
        let id =
            RuleId(u16::try_from(self.rules.len()).map_err(|_| Error::Limit)?);
        let clause = self
            .schema
            .clauses
            .get(&origin.rule)
            .ok_or(Error::Fidelity)?;
        let head = self.resolve(&clause.head, origin)?;
        // Distinct source terms may coincide under a substitution.
        let premises = clause
            .body
            .iter()
            .map(|literal| self.resolve(literal, origin))
            .collect::<Result<BTreeSet<_>, _>>()?;
        let body = premises.into_iter().collect::<Vec<_>>();
        Rule::new(id, &body, head).map_err(|_| Error::Fidelity)
    }

    pub(super) fn expand(schema: Schema, plan: &Plan) -> Result<Self, Error> {
        let mut program = Self {
            schema,
            dictionary: Vec::new(),
            keys: BTreeMap::new(),
            rules: Vec::new(),
            origins: Vec::new(),
            encoding: Vec::new(),
        };
        program.dictionary(plan)?;
        for (rule, (variables, count)) in &plan.clauses {
            for rank in 0..*count {
                let point = program.schema.point(variables.values(), rank)?;
                let origin = Origin {
                    rule: rule.clone(),
                    bindings: variables.keys().cloned().zip(point).collect(),
                };
                program.rules.push(program.instantiate(&origin)?);
                program.origins.push(origin);
            }
        }
        Ok(program)
    }
}
