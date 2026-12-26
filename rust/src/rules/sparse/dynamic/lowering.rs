//! Resolve raw keys only within their admitted cut. Generated symbols
//! are checked anew on each cut, never persisted dictionary identifiers.
use std::collections::{BTreeMap, BTreeSet};

use super::super::{
    Candidate, Error, Meter, ROWS, SparseProgram, Tuple, checker, join, source,
};
use super::{ProjectedCut, ProjectedFact};
use crate::knowledge::{DomainManifest, FiniteDomain, Reviewed};
use crate::rules::{MAX_DOMAIN, MAX_SOURCE};

type Lowered = (SparseProgram, BTreeMap<Vec<u8>, String>, Vec<Tuple>);

pub(super) struct Checked {
    pub(super) model: Candidate,
    bindings: BTreeMap<Vec<u8>, String>,
    facts: Vec<Tuple>,
    #[cfg(test)]
    pub(super) reused: bool,
}

impl Checked {
    /// Compare both directions. Replacing a key at an unchanged ordinal
    /// is as significant as moving a key to another generated name.
    fn compatible(
        &self,
        next: &BTreeMap<Vec<u8>, String>,
        meter: &mut Meter<'_>,
    ) -> Result<bool, Error> {
        meter.reserve(0, self.bindings.len(), 128)?;
        let mut inverse = BTreeMap::new();
        for (key, name) in &self.bindings {
            meter.charge()?;
            inverse.insert(name, key);
        }
        for (key, name) in next {
            meter.charge()?;
            if self.bindings.get(key).is_some_and(|old| old != name) ||
                inverse.get(name).is_some_and(|old| *old != key)
            {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

impl SparseProgram {
    #[cfg(test)]
    pub(super) fn specialize(
        &self,
        constants: &[(&str, &[u8])],
        cut: &ProjectedCut<'_>,
        review: &Reviewed<FiniteDomain<'_>>,
        meter: &mut Meter<'_>,
    ) -> Result<Candidate, Error> {
        Ok(self.advance(constants, cut, review, None, meter)?.model)
    }

    pub(super) fn advance(
        &self,
        constants: &[(&str, &[u8])],
        cut: &ProjectedCut<'_>,
        review: &Reviewed<FiniteDomain<'_>>,
        previous: Option<Checked>,
        meter: &mut Meter<'_>,
    ) -> Result<Checked, Error> {
        let (program, bindings, facts) =
            self.lower(constants, cut, review, meter)?;
        let retained = match previous {
            Some(old) if old.compatible(&bindings, meter)? => Some(old),
            _ => None,
        };
        #[cfg(test)]
        let reused = retained.is_some();
        let model = if let Some(old) = retained {
            super::repair::update(
                &program.schema,
                old.model,
                &old.facts,
                &facts,
                meter,
            )?
        } else {
            join::derive(&program.schema, &facts, meter)?
        };
        checker::verify(&program.schema, &facts, &model, meter)?;
        meter.charge()?;
        Ok(Checked {
            model,
            bindings,
            facts,
            #[cfg(test)]
            reused,
        })
    }

    fn lower(
        &self,
        constants: &[(&str, &[u8])],
        cut: &ProjectedCut<'_>,
        review: &Reviewed<FiniteDomain<'_>>,
        meter: &mut Meter<'_>,
    ) -> Result<Lowered, Error> {
        meter.charge()?;
        if self.schema.domains.len() != 1 ||
            cut.manifest.inverse.len() > MAX_DOMAIN ||
            cut.facts.len() > ROWS
        {
            return Err(Error::Limit);
        }
        let dictionary = LocalNames::build(
            self,
            constants,
            cut.manifest,
            review.value(),
            meter,
        )?;
        // Reparse the already checked source, never user-supplied key bytes.
        // Validate again after replacing membership so missing constants fail.
        meter.reserve(MAX_SOURCE, 0, 0)?;
        let text = self.schema.source();
        meter.reserve(0, text.len(), 32)?;
        let mut schema = source::parse(&text)?;
        let members =
            schema.domains.values_mut().next().ok_or(Error::Unknown)?;
        members.clear();
        members.extend(dictionary.names.iter().cloned());
        schema.validate()?;
        let program = Self { schema };
        let mut facts = BTreeSet::new();
        for row in cut.facts {
            meter.charge()?;
            let tuple = dictionary.tuple(&program, row, meter)?;
            if !facts.insert(tuple) {
                return Err(Error::Duplicate);
            }
        }
        meter.reserve(0, dictionary.names.len(), 256)?;
        let mut bindings = BTreeMap::new();
        for (key, name) in cut.manifest.inverse.iter().zip(dictionary.names) {
            meter.charge()?;
            meter.reserve(0, key.len(), 1)?;
            bindings.insert(key.to_vec(), name);
        }
        meter.reserve(0, facts.len(), 128)?;
        Ok((program, bindings, facts.into_iter().collect()))
    }
}

struct LocalNames<'a, 'b> {
    domain: &'a FiniteDomain<'b>,
    manifest: &'a DomainManifest<'b>,
    names: Vec<String>,
}

impl<'a, 'b> LocalNames<'a, 'b> {
    fn build(
        program: &SparseProgram,
        constants: &[(&str, &[u8])],
        manifest: &'a DomainManifest<'b>,
        domain: &'a FiniteDomain<'b>,
        meter: &mut Meter<'_>,
    ) -> Result<Self, Error> {
        let template =
            program.schema.domains.values().next().ok_or(Error::Type)?;
        meter.reserve(0, manifest.inverse.len(), 512)?;
        meter.reserve(0, constants.len(), 256)?;
        let mut bound = BTreeMap::new();
        let mut seen = BTreeSet::new();
        for &(name, key) in constants {
            meter.charge()?;
            meter.reserve(0, key.len(), 1)?;
            if !template.contains(name) || !seen.insert(name) {
                return Err(Error::Unknown);
            }
            let code =
                domain.encode(manifest, key).map_err(|_| Error::Unknown)?;
            if bound.insert(code.ordinal(), name).is_some() {
                return Err(Error::Duplicate);
            }
        }
        let mut names = Vec::new();
        let mut next = 0usize;
        for key in manifest.inverse {
            meter.charge()?;
            let code =
                domain.encode(manifest, key).map_err(|_| Error::Unknown)?;
            let name = if let Some(name) = bound.get(&code.ordinal()) {
                (*name).to_owned()
            } else {
                loop {
                    meter.charge()?;
                    let name = format!("D{next}");
                    next = next.checked_add(1).ok_or(Error::Limit)?;
                    if !template.contains(&name) {
                        break name;
                    }
                }
            };
            names.push(name);
        }
        Ok(Self {
            domain,
            manifest,
            names,
        })
    }

    fn tuple(
        &self,
        program: &SparseProgram,
        row: &ProjectedFact<'_>,
        meter: &mut Meter<'_>,
    ) -> Result<Tuple, Error> {
        let signature = program
            .schema
            .predicates
            .get(row.predicate)
            .filter(|s| s.input)
            .ok_or(Error::Input)?;
        if signature.domains.len() != row.keys.len() {
            return Err(Error::Type);
        }
        meter.reserve(256, row.keys.len(), 128)?;
        let mut values = Vec::new();
        for &key in row.keys {
            meter.charge()?;
            meter.reserve(0, key.len(), 1)?;
            let code = self
                .domain
                .encode(self.manifest, key)
                .map_err(|_| Error::Unknown)?;
            if self.domain.decode(code).map_err(|_| Error::Fidelity)? != key {
                return Err(Error::Fidelity);
            }
            let ordinal =
                usize::try_from(code.ordinal()).map_err(|_| Error::Limit)?;
            values.push(
                self.names.get(ordinal).ok_or(Error::Fidelity)?.as_str(),
            );
        }
        program.input(row.predicate, &values, row.polarity)
    }
}
