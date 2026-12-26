//! Check completeness by cardinality and injectivity, without calling the
//! mixed-radix decoder or the forward literal resolver.

use std::collections::BTreeMap;

use super::{Clause, Error, Literal, Origin, Program, Term, Tuple};
use crate::deduction::{Atom, Rule};

fn ensure(condition: bool) -> Result<(), Error> {
    condition.then_some(()).ok_or(Error::Fidelity)
}

type Domains<'a> = BTreeMap<&'a str, &'a str>;

impl Program {
    fn count<'a>(
        &self,
        domains: impl Iterator<Item = &'a str>,
    ) -> Result<usize, Error> {
        let mut total = 1usize;
        for domain in domains {
            let width = self.domain(domain).ok_or(Error::Fidelity)?.len();
            total = total.checked_mul(width).ok_or(Error::Fidelity)?;
        }
        Ok(total)
    }

    fn member(&self, domain: &str, value: &str) -> Result<(), Error> {
        ensure(
            self.domain(domain)
                .is_some_and(|members| members.contains(value)),
        )
    }

    fn audit_tuple(&self, tuple: &Tuple) -> Result<(), Error> {
        let signature =
            self.signature(&tuple.predicate).ok_or(Error::Fidelity)?;
        ensure(signature.len() == tuple.values.len())?;
        for (domain, value) in signature.iter().zip(&tuple.values) {
            self.member(domain, value)?;
        }
        Ok(())
    }

    fn audit_dictionary(&self) -> Result<(), Error> {
        let mut count = 0usize;
        for signature in self.schema.predicates.values() {
            let size =
                self.count(signature.domains.iter().map(String::as_str))?;
            count = count.checked_add(size).ok_or(Error::Fidelity)?;
        }
        ensure(count.checked_mul(2) == Some(self.dictionary.len()))?;
        ensure(self.keys.len() == self.dictionary.len())?;
        // The inverse index is a sorted set. Matching each rank rules out
        // repeated dictionary entries and alternative identifier assignments.
        for (position, (tuple, &atom)) in self.keys.iter().enumerate() {
            ensure(usize::from(atom.0) == position)?;
            ensure(self.tuple(atom) == Some(tuple))?;
            self.audit_tuple(tuple)?;
        }
        Ok(())
    }

    fn inspect<'a>(
        &'a self,
        literal: &'a Literal,
        body: bool,
        variables: &mut Domains<'a>,
    ) -> Result<(), Error> {
        let signature =
            self.signature(&literal.predicate).ok_or(Error::Fidelity)?;
        ensure(signature.len() == literal.arguments.len())?;
        for (term, domain) in literal.arguments.iter().zip(signature) {
            match term {
                Term::Constant(value) => self.member(domain, value)?,
                Term::Variable(name) => {
                    if let Some(previous) = variables.insert(name, domain) {
                        ensure(previous == domain)?;
                    } else {
                        ensure(body)?;
                    }
                },
            }
        }
        Ok(())
    }

    fn domains<'a>(
        &'a self,
        clause: &'a Clause,
    ) -> Result<Domains<'a>, Error> {
        let mut variables = Domains::new();
        for premise in &clause.body {
            self.inspect(premise, true, &mut variables)?;
        }
        ensure(self.is_input(&clause.head.predicate) == Some(false))?;
        self.inspect(&clause.head, false, &mut variables)?;
        Ok(variables)
    }

    fn matches(&self, literal: &Literal, origin: &Origin, atom: Atom) -> bool {
        let Some(tuple) = self.tuple(atom) else {
            return false;
        };
        tuple.predicate == literal.predicate &&
            tuple.polarity == literal.polarity &&
            tuple.values.len() == literal.arguments.len() &&
            literal.arguments.iter().zip(&tuple.values).all(
                |(term, value)| match term {
                    Term::Variable(name) => {
                        origin.bindings.get(name) == Some(value)
                    },
                    Term::Constant(expected) => expected == value,
                },
            )
    }

    fn check_instance(
        &self,
        rule: &Rule,
        origin: &Origin,
        source: &Clause,
    ) -> Result<(), Error> {
        ensure(self.matches(&source.head, origin, rule.head()))?;
        // Check both inclusions. Two distinct literals may instantiate to
        // the same premise. The semantic conjunction is a set.
        for literal in &source.body {
            ensure(
                rule.body()
                    .iter()
                    .any(|&a| self.matches(literal, origin, a)),
            )?;
        }
        for &atom in rule.body() {
            ensure(source.body.iter().any(|l| self.matches(l, origin, atom)))?;
        }
        Ok(())
    }

    fn check_bindings(
        &self,
        variables: &Domains<'_>,
        origin: &Origin,
    ) -> Result<(), Error> {
        ensure(variables.len() == origin.bindings.len())?;
        for (&name, &domain) in variables {
            let value = origin.bindings.get(name).ok_or(Error::Fidelity)?;
            self.member(domain, value)?;
        }
        Ok(())
    }

    pub(super) fn audit(&self) -> Result<(), Error> {
        self.audit_dictionary()?;
        ensure(self.origins.len() == self.rules.len())?;
        let mut rows = self.rules.iter().zip(&self.origins).enumerate();
        for (name, clause) in &self.schema.clauses {
            let variables = self.domains(clause)?;
            let count = self.count(variables.values().copied())?;
            let mut previous: Option<&Origin> = None;
            for _ in 0..count {
                let (index, (rule, origin)) =
                    rows.next().ok_or(Error::Fidelity)?;
                ensure(usize::from(rule.id().0) == index)?;
                ensure(origin.rule == *name)?;
                self.check_bindings(&variables, origin)?;
                ensure(
                    previous.is_none_or(|old| old.bindings < origin.bindings),
                )?;
                self.check_instance(rule, origin, clause)?;
                previous = Some(origin);
            }
        }
        ensure(rows.next().is_none())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deduction::RuleId;

    const BODY: &str =
        "domain D=A|B;input E(D);output R(D);rule a:R(?x):-E(?x);";

    #[test]
    fn inverse_check_rejects_the_wrong_execution_or_dictionary()
    -> Result<(), Error> {
        let mut program = Program::compile(BODY)?;
        let rule = program.rules.first_mut().ok_or(Error::Fidelity)?;
        *rule = Rule::new(RuleId(0), &[Atom(1)], Atom(4))
            .map_err(|_| Error::Fidelity)?;
        assert_eq!(program.audit(), Err(Error::Fidelity));
        let mut program = Program::compile(BODY)?;
        program.dictionary.reverse();
        assert_eq!(program.audit(), Err(Error::Fidelity));
        Ok(())
    }

    #[test]
    fn substitutions_must_be_exhaustive_and_injective() -> Result<(), Error> {
        let mut program = Program::compile(BODY)?;
        let second = program.origins.last_mut().ok_or(Error::Fidelity)?;
        second.bindings.insert("x".into(), "A".into());
        assert_eq!(program.audit(), Err(Error::Fidelity));
        let mut program = Program::compile(BODY)?;
        program.origins.truncate(1);
        program.rules.truncate(1);
        assert_eq!(program.audit(), Err(Error::Fidelity));
        Ok(())
    }
}
