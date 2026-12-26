//! Rebuild typed rows and substitutions without trusting producer ordinals.

use std::collections::{BTreeMap, BTreeSet};

use super::records::{Table, count, take};
use super::{Candidate, Error, Meter, Origin, SparseProgram, Step, Tuple};
use crate::rules::{Polarity, Signature, Variables};

struct Dictionary<'a> {
    domains: BTreeMap<&'a str, Vec<&'a str>>,
    predicates: Vec<(&'a str, &'a Signature)>,
    rules: Vec<(String, Variables)>,
}

fn index(data: &mut &[u8]) -> Result<usize, Error> {
    Ok(usize::from(u16::from_be_bytes(*take(data)?)))
}

fn polarity(sign: u8) -> Result<Polarity, Error> {
    match sign {
        0 => Ok(Polarity::Support),
        1 => Ok(Polarity::Refute),
        _ => Err(Error::Fidelity),
    }
}

impl<'a> Dictionary<'a> {
    fn new(
        program: &'a SparseProgram,
        meter: &mut Meter<'_>,
    ) -> Result<Self, Error> {
        let schema = &program.schema;
        let mut domains = BTreeMap::new();
        for (name, values) in &schema.domains {
            meter.spend(1 + values.len())?;
            meter.reserve(512, values.len(), 32)?;
            domains.insert(
                name.as_str(),
                values.iter().map(String::as_str).collect(),
            );
        }
        meter.spend(schema.predicates.len())?;
        meter.reserve(0, schema.predicates.len(), 64)?;
        let predicates = schema
            .predicates
            .iter()
            .map(|(name, sig)| (name.as_str(), sig))
            .collect();
        // The validator builds complete variable maps. Reserve the GOLD
        // width ceiling before constructing any of them.
        meter.reserve(
            0,
            schema.clauses.len(),
            512 * (1 + crate::rules::MAX_VARIABLES),
        )?;
        let rules = schema.validate()?.into_iter().collect::<Vec<_>>();
        for (_, vars) in &rules {
            meter.spend(1 + vars.len())?;
        }
        Ok(Self {
            domains,
            predicates,
            rules,
        })
    }

    fn member(&self, domain: &str, ordinal: u8) -> Result<String, Error> {
        self.domains
            .get(domain)
            .and_then(|v| v.get(usize::from(ordinal)))
            .map(|s| (*s).to_owned())
            .ok_or(Error::Unknown)
    }

    fn atom(
        &self,
        mut data: &[u8],
        meter: &mut Meter<'_>,
    ) -> Result<(usize, Tuple), Error> {
        let predicate = index(&mut data)?;
        let (name, sig) =
            self.predicates.get(predicate).ok_or(Error::Unknown)?;
        let [arity] = *take(&mut data)?;
        let (&sign, args) = data.split_last().ok_or(Error::Fidelity)?;
        if args.len() != usize::from(arity) || args.len() != sig.domains.len()
        {
            return Err(Error::Type);
        }
        let polarity = polarity(sign)?;
        meter.spend(args.len())?;
        meter.reserve(2048, args.len(), 640)?;
        let values = sig
            .domains
            .iter()
            .zip(args)
            .map(|(d, &i)| self.member(d, i))
            .collect::<Result<_, _>>()?;
        Ok((
            predicate,
            Tuple {
                predicate: (*name).to_owned(),
                values,
                polarity,
            },
        ))
    }

    fn substitution(
        &self,
        mut data: &[u8],
        meter: &mut Meter<'_>,
    ) -> Result<Origin, Error> {
        let (rule, variables) =
            self.rules.get(index(&mut data)?).ok_or(Error::Unknown)?;
        let [width] = *take(&mut data)?;
        if usize::from(width) != variables.len() ||
            data.len() != variables.len()
        {
            return Err(Error::Type);
        }
        meter.spend(variables.len())?;
        meter.support(variables.len())?;
        let mut bindings = Variables::new();
        for ((var, domain), &ordinal) in variables.iter().zip(data) {
            bindings.insert(var.clone(), self.member(domain, ordinal)?);
        }
        Ok(Origin {
            rule: rule.clone(),
            bindings,
        })
    }

    fn inputs(
        &self,
        seals: Table<'_>,
        occurrences: Table<'_>,
        meter: &mut Meter<'_>,
    ) -> Result<Vec<Tuple>, Error> {
        let mut counts = BTreeMap::new();
        let mut required = self
            .predicates
            .iter()
            .enumerate()
            .filter(|(_, (_, sig))| sig.input)
            .flat_map(|(i, _)| {
                [(i, Polarity::Support), (i, Polarity::Refute)]
            });
        let mut sum = 0usize;
        seals.scan(meter, |mut key, mut value, meter| {
            let predicate = index(&mut key)?;
            let [sign] = *take(&mut key)?;
            let pair = (predicate, polarity(sign)?);
            let n = count(&mut value)?;
            if required.next() != Some(pair) || value == [0; 32] {
                return Err(Error::Scope);
            }
            sum = sum.checked_add(n).ok_or(Error::Limit)?;
            meter.reserve(512, 0, 0)?;
            counts.insert(pair, n);
            Ok(())
        })?;
        if required.next().is_some() || sum != occurrences.count {
            return Err(Error::Scope);
        }
        let mut facts = BTreeSet::new();
        occurrences.scan(meter, |key, mut value, meter| {
            if key == [0; 32] ||
                *take::<32>(&mut value)? == [0; 32] ||
                *take::<32>(&mut value)? == [0; 32]
            {
                return Err(Error::Scope);
            }
            let (id, tuple) = self.atom(value, meter)?;
            let n = counts
                .get_mut(&(id, tuple.polarity()))
                .ok_or(Error::Input)?;
            *n = n.checked_sub(1).ok_or(Error::Scope)?;
            if !facts.contains(&tuple) {
                meter.row(&tuple)?;
                facts.insert(tuple);
            }
            Ok(())
        })?;
        for &count in counts.values() {
            meter.charge()?;
            if count != 0 {
                return Err(Error::Scope);
            }
        }
        let mut inputs = Vec::with_capacity(facts.len());
        for tuple in facts {
            meter.charge()?;
            inputs.push(tuple);
        }
        Ok(inputs)
    }
}

pub(super) fn decode(
    program: &SparseProgram,
    tables: [Table<'_>; 5],
    meter: &mut Meter<'_>,
) -> Result<(Vec<Tuple>, Candidate), Error> {
    let dictionary = Dictionary::new(program, meter)?;
    let [seals, occurrences, closure, witnesses, alternatives] = tables;
    let facts = dictionary.inputs(seals, occurrences, meter)?;
    let derived = closure
        .count
        .checked_sub(facts.len())
        .ok_or(Error::Fidelity)?;
    if derived != witnesses.count {
        return Err(Error::Fidelity);
    }
    let mut candidate = Candidate::default();
    let mut expected = BTreeSet::new();
    closure.scan(meter, |key, mut value, meter| {
        let (id, tuple) = dictionary.atom(key, meter)?;
        let depth = index(&mut value)?;
        let (_, signature) =
            dictionary.predicates.get(id).ok_or(Error::Unknown)?;
        if depth > derived || signature.input != (depth == 0) {
            return Err(Error::Fidelity);
        }
        if depth > 0 {
            expected.insert((depth, key));
        }
        candidate.rows.insert(
            tuple,
            Step {
                depth,
                witness: None,
            },
        );
        Ok(())
    })?;
    if expected.len() != derived {
        return Err(Error::Fidelity);
    }
    alternatives.scan(meter, |key, _, meter| {
        let origin = dictionary.substitution(key, meter)?;
        if !candidate.supports.insert(origin) {
            return Err(Error::Duplicate);
        }
        Ok(())
    })?;
    meter.reserve(0, candidate.supports.len(), 16)?;
    let mut supports = Vec::with_capacity(candidate.supports.len());
    for origin in &candidate.supports {
        meter.charge()?;
        supports.push(origin);
    }
    let mut required = expected.into_iter();
    let mut matched = Vec::new();
    witnesses.scan(meter, |mut key, mut value, meter| {
        let depth = index(&mut key)?;
        meter.charge()?;
        if required.next() != Some((depth, key)) {
            return Err(Error::Fidelity);
        }
        let (_, atom) = dictionary.atom(key, meter)?;
        let witness =
            *supports.get(count(&mut value)?).ok_or(Error::Fidelity)?;
        meter.support(witness.bindings().len())?;
        matched.push((atom, witness));
        Ok(())
    })?;
    if required.next().is_some() {
        return Err(Error::Fidelity);
    }
    for (tuple, origin) in matched {
        meter.charge()?;
        candidate
            .rows
            .get_mut(&tuple)
            .ok_or(Error::Fidelity)?
            .witness = Some(origin.clone());
    }
    Ok((facts, candidate))
}
