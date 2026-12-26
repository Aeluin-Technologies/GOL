//! Resolve raw keys only within their admitted cut. Generated symbols
//! are single-cut substitutions, never persisted dictionary identifiers.
use std::collections::{BTreeMap, BTreeSet};

use super::super::{
    Candidate, Error, Meter, ROWS, SparseProgram, Tuple, checker, join, source,
};
use super::{ProjectedCut, ProjectedFact};
use crate::knowledge::{DomainManifest, FiniteDomain, Reviewed};
use crate::rules::{MAX_DOMAIN, MAX_SOURCE};

impl SparseProgram {
    pub(super) fn specialize(
        &self,
        constants: &[(&str, &[u8])],
        cut: &ProjectedCut<'_>,
        review: &Reviewed<FiniteDomain<'_>>,
        meter: &mut Meter<'_>,
    ) -> Result<Candidate, Error> {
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
        let mut facts = Vec::new();
        for row in cut.facts {
            meter.charge()?;
            let tuple = dictionary.tuple(&program, row, meter)?;
            facts.push(tuple);
        }
        let model = join::derive(&program.schema, &facts, meter)?;
        checker::verify(&program.schema, &facts, &model, meter)?;
        meter.charge()?;
        Ok(model)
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
