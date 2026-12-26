//! Range restriction, nominal typing and preflight cardinality checks.

use std::collections::BTreeMap;

use super::{
    Clause, Error, Literal, MAX_RULES, MAX_TUPLES, MAX_VARIABLES, Schema,
    Term, Variables,
};
use crate::knowledge_kernel::bounded_product;

pub(super) struct Plan {
    pub(super) predicates: BTreeMap<String, usize>,
    pub(super) clauses: BTreeMap<String, (Variables, usize)>,
}

impl Schema {
    fn check(
        &self,
        literal: &Literal,
        variables: &mut Variables,
        head: bool,
    ) -> Result<(), Error> {
        let sig = self
            .predicates
            .get(&literal.predicate)
            .ok_or(Error::Unknown)?;
        if head && sig.input {
            return Err(Error::Unsafe);
        }
        if sig.domains.len() != literal.arguments.len() {
            return Err(Error::Type);
        }
        for (term, domain) in literal.arguments.iter().zip(&sig.domains) {
            match term {
                Term::Variable(name) => bind(variables, name, domain, head)?,
                Term::Constant(value) => {
                    if !self
                        .domains
                        .get(domain)
                        .is_some_and(|values| values.contains(value))
                    {
                        return Err(Error::Unknown);
                    }
                },
            }
        }
        Ok(())
    }

    fn variables(&self, clause: &Clause) -> Result<Variables, Error> {
        let mut variables = Variables::new();
        for premise in &clause.body {
            self.check(premise, &mut variables, false)?;
        }
        self.check(&clause.head, &mut variables, true)?;
        Ok(variables)
    }

    fn product<'a>(
        &self,
        domains: impl Iterator<Item = &'a String>,
        limit: usize,
    ) -> Result<usize, Error> {
        let mut count = 1;
        for domain in domains {
            let width = self.domains.get(domain).ok_or(Error::Unknown)?.len();
            count =
                bounded_product(count, width, limit).ok_or(Error::Limit)?;
        }
        if count > limit {
            return Err(Error::Limit);
        }
        Ok(count)
    }

    pub(super) fn validate(
        &self,
    ) -> Result<BTreeMap<String, Variables>, Error> {
        if self.clauses.is_empty() ||
            !self.predicates.values().any(|sig| sig.input)
        {
            return Err(Error::Syntax);
        }
        for signature in self.predicates.values() {
            if signature
                .domains
                .iter()
                .any(|name| !self.domains.contains_key(name))
            {
                return Err(Error::Unknown);
            }
        }
        self.clauses
            .iter()
            .map(|(name, clause)| Ok((name.clone(), self.variables(clause)?)))
            .collect()
    }

    pub(super) fn plan(&self) -> Result<Plan, Error> {
        let checked = self.validate()?;
        let mut predicates = BTreeMap::new();
        let mut tuples = MAX_TUPLES / 2;
        for (name, sig) in &self.predicates {
            let count = self.product(sig.domains.iter(), tuples)?;
            tuples = tuples.checked_sub(count).ok_or(Error::Limit)?;
            predicates.insert(name.clone(), count);
        }
        let mut clauses = BTreeMap::new();
        let mut rules = MAX_RULES;
        for (name, variables) in checked {
            let count = self.product(variables.values(), rules)?;
            rules = rules.checked_sub(count).ok_or(Error::Limit)?;
            clauses.insert(name, (variables, count));
        }
        Ok(Plan {
            predicates,
            clauses,
        })
    }
}

fn bind(
    variables: &mut Variables,
    name: &str,
    domain: &str,
    head: bool,
) -> Result<(), Error> {
    match variables.get(name) {
        Some(known) if known != domain => Err(Error::Type),
        Some(_) => Ok(()),
        None if head => Err(Error::Unsafe),
        None if variables.len() >= MAX_VARIABLES => Err(Error::Limit),
        None => {
            variables.insert(name.to_owned(), domain.to_owned());
            Ok(())
        },
    }
}
