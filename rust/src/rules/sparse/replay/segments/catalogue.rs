//! Reconstruct canonical descriptors from authenticated GOLP page streams.
//! No address, ordinal, count or allocation comes from a catalogue claim.

use sha2::{Digest as _, Sha256};

use super::records::{Role, Table, count, take};
use super::{
    Digest, Error, Meter, StaticAdmission, StaticEvidence, StaticProofPin,
    StaticSegment, wire,
};
use crate::provenance::{Manifest, Scope};

fn hash(parts: &[&[u8]]) -> Digest {
    let mut hash = Sha256::new();
    for part in parts {
        hash.update(part);
    }
    hash.finalize().into()
}

struct Prefix<'a> {
    tenant: &'a Digest,
    revision: &'a Digest,
    compiler: Digest,
    checker: Digest,
    program: Digest,
}

impl<'a> Prefix<'a> {
    fn parse(prefix: &'a [u8]) -> Result<Self, Error> {
        let mut slots = prefix
            .strip_prefix(b"GSCQ\x01")
            .and_then(|b| b.strip_prefix(wire::HEADER))
            .and_then(|b| b.strip_prefix(&[1]))
            .ok_or(Error::Fidelity)?;
        if slots.len() != 384 || slots.as_chunks::<32>().0.contains(&[0; 32]) {
            return Err(Error::Scope);
        }
        let tenant = take(&mut slots)?;
        let revision = take(&mut slots)?;
        let _identities = take::<160>(&mut slots)?;
        let compiler = *take(&mut slots)?;
        let checker = *take(&mut slots)?;
        let program = *take(&mut slots)?;
        Ok(Self {
            tenant,
            revision,
            compiler,
            checker,
            program,
        })
    }

    fn descriptor<'b>(
        &self,
        role: Role,
        binding: &Digest,
        segment: StaticSegment<'b>,
        authorized: Option<&[u8]>,
        output: &mut Vec<u8>,
        meter: &mut Meter<'_>,
    ) -> Result<Table<'b>, Error> {
        let position = [role as u8, 0, 0];
        let (rows, data, child) = if segment.bytes.is_empty() {
            if !segment.manifest.is_empty() {
                return Err(Error::Fidelity);
            }
            (0, &[][..], [0; 32])
        } else {
            let domain =
                [b"GSC.segment.1".as_slice(), binding, &position].concat();
            let scope = Scope::new(self.tenant, self.revision, &domain)
                .map_err(|_| Error::Scope)?;
            let manifest = Manifest::parse(scope, segment.manifest)
                .map_err(|_| Error::Fidelity)?;
            if !manifest.matches_payload(segment.bytes, || meter.charge())? {
                return Err(Error::Fidelity);
            }
            let mut records = segment
                .bytes
                .strip_prefix(b"GSCS\x01")
                .and_then(|b| b.strip_prefix(&[role as u8]))
                .and_then(|b| b.strip_prefix(binding))
                .and_then(|b| b.strip_prefix(&[0, 0]))
                .ok_or(Error::Scope)?;
            let n = count(&mut records)?;
            if n == 0 {
                return Err(Error::Fidelity);
            }
            let digest = hash(&[b"GSC.child.1", segment.manifest]);
            if digest == [0; 32] {
                return Err(Error::Scope);
            }
            (n, records, digest)
        };
        // Byte equality to the independent records, combined with exact
        // framing and count validation, fixes their unique canonical packing.
        let mut approved = authorized;
        let table = Table {
            role,
            count: rows,
            data,
        };
        let (lo, hi) = table.scan(meter, |key, value, meter| {
            if let Some(expected) = &mut approved {
                meter.charge()?;
                *expected = expected
                    .strip_prefix(key)
                    .and_then(|tail| tail.strip_prefix(value))
                    .ok_or(Error::Scope)?;
            }
            Ok(())
        })?;
        if approved.is_some_and(|tail| !tail.is_empty()) {
            return Err(Error::Scope);
        }
        output.push(role as u8);
        output.extend(binding);
        output.extend([0, 0, 255, 255]);
        for n in [rows, segment.bytes.len()] {
            output.extend(
                u32::try_from(n).map_err(|_| Error::Limit)?.to_be_bytes(),
            );
        }
        for key in [lo, hi] {
            output.push(u8::try_from(key.len()).map_err(|_| Error::Limit)?);
            output.extend(key);
        }
        output.extend(child);
        Ok(table)
    }
}

fn bounds(
    approved: &StaticAdmission<'_>,
    evidence: &StaticEvidence<'_>,
    meter: &mut Meter<'_>,
) -> Result<(), Error> {
    if approved.prefix.len() != 399 ||
        !(858..=1178).contains(&evidence.catalogue.len()) ||
        approved.seals.len() > super::ROWS * 39 ||
        approved.occurrences.len() > super::ROWS * 108
    {
        return Err(Error::Limit);
    }
    let mut total = 0usize;
    let mut pages = 0usize;
    for segment in evidence.segments {
        total = total.checked_add(segment.bytes.len()).ok_or(Error::Limit)?;
        if total > 8_388_608 || segment.manifest.len() > 8233 {
            return Err(Error::Limit);
        }
        let addresses = segment.bytes.len().div_ceil(32768);
        let manifest_len = if addresses == 0 {
            0
        } else {
            41 + addresses * 32
        };
        if segment.manifest.len() != manifest_len {
            return Err(Error::Fidelity);
        }
        pages += addresses;
        meter.reserve(512, manifest_len, 4)?;
    }
    if pages > 260 {
        return Err(Error::Limit);
    }
    meter.reserve(4096, total, 1)?;
    meter.reserve(approved.seals.len(), approved.occurrences.len(), 1)?;
    if approved.catalogue == [0; 32] ||
        hash(&[b"GSC.catalogue.1", evidence.catalogue]) !=
            approved.catalogue
    {
        return Err(Error::Scope);
    }
    Ok(())
}

pub(super) fn authenticate<'a>(
    approved: &StaticAdmission<'_>,
    evidence: &StaticEvidence<'a>,
    meter: &mut Meter<'_>,
) -> Result<(StaticProofPin, [Table<'a>; 5]), Error> {
    bounds(approved, evidence, meter)?;
    let prefix = Prefix::parse(approved.prefix)?;
    let s0 = hash(&[b"GSC.scope.1", approved.prefix]);
    let [seals, occurrences, closure, witnesses, alternatives] =
        evidence.segments;
    let mut catalogue = Vec::with_capacity(1178);
    catalogue.extend(approved.prefix);
    let seals = prefix.descriptor(
        Role::Seals,
        &s0,
        seals,
        Some(approved.seals),
        &mut catalogue,
        meter,
    )?;
    let occurrences = prefix.descriptor(
        Role::Occurrences,
        &s0,
        occurrences,
        Some(approved.occurrences),
        &mut catalogue,
        meter,
    )?;
    let inputs = hash(&[
        b"GSC.input.1",
        &s0,
        catalogue.get(399..).ok_or(Error::Fidelity)?,
    ]);
    let scope = hash(&[b"GSC.bound.1", &s0, &inputs]);
    let pin = StaticProofPin::new(
        wire::HEADER,
        scope,
        prefix.compiler,
        prefix.checker,
        prefix.program,
    )?;
    let start = catalogue.len();
    let closure = prefix.descriptor(
        Role::Closure,
        &scope,
        closure,
        None,
        &mut catalogue,
        meter,
    )?;
    let witnesses = prefix.descriptor(
        Role::Witnesses,
        &scope,
        witnesses,
        None,
        &mut catalogue,
        meter,
    )?;
    let alternatives = prefix.descriptor(
        Role::Alternatives,
        &scope,
        alternatives,
        None,
        &mut catalogue,
        meter,
    )?;
    let model = hash(&[
        b"GSC.model.1",
        &scope,
        catalogue.get(start..).ok_or(Error::Fidelity)?,
    ]);
    catalogue.extend(inputs);
    catalogue.extend(model);
    if catalogue != evidence.catalogue {
        return Err(Error::Fidelity);
    }
    Ok((pin, [seals, occurrences, closure, witnesses, alternatives]))
}
