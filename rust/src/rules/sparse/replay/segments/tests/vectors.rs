//! Independent byte assembly following the review vectors, including a
//! separate GOLP page construction. No production packer or checker here.

use sha2::{Digest as _, Sha256};

use super::{Error, GOLD, StaticAdmission, StaticEvidence, StaticSegment};

type Hash = [u8; 32];

fn sum(parts: &[&[u8]]) -> Hash {
    Sha256::digest(parts.concat()).into()
}

#[derive(Clone)]
pub(super) struct Relation {
    pub(super) rows: Vec<Vec<u8>>,
}

#[derive(Clone)]
pub(super) struct Vector {
    pub(super) prefix: Vec<u8>,
    pub(super) tables: [Relation; 5],
}

#[derive(Default, Clone)]
pub(super) struct Transfer {
    pub(super) bytes: Vec<u8>,
    pub(super) manifest: Vec<u8>,
}

pub(super) struct Fixture {
    pub(super) prefix: Vec<u8>,
    pub(super) catalogue: Vec<u8>,
    pub(super) segments: [Transfer; 5],
    pub(super) seals: Vec<u8>,
    pub(super) occurrences: Vec<u8>,
}

impl Fixture {
    pub(super) fn pin(&self) -> Hash {
        sum(&[b"GSC.catalogue.1", &self.catalogue])
    }

    pub(super) fn admission(&self) -> StaticAdmission<'_> {
        StaticAdmission {
            prefix: &self.prefix,
            gold: GOLD,
            seals: &self.seals,
            occurrences: &self.occurrences,
            catalogue: self.pin(),
        }
    }

    pub(super) fn evidence(&self) -> StaticEvidence<'_> {
        StaticEvidence {
            catalogue: &self.catalogue,
            segments: self.segments.each_ref().map(|s| StaticSegment {
                bytes: &s.bytes,
                manifest: &s.manifest,
            }),
        }
    }
}

impl Vector {
    pub(super) fn a() -> Self {
        let mut prefix = b"GSCQ\x01GOLD\x02\0\0\0\x07\x01".to_vec();
        for n in 1..=9 {
            prefix.extend([n; 32]);
        }
        prefix.extend(sum(&[GOLD]));
        prefix.extend([11; 32]);
        prefix.extend([12; 32]);
        let occurrence = |n| {
            [
                [n; 32].as_slice(),
                &[n + 16; 32],
                &[n + 32; 32],
                &[0, 0, 1, 0, 0],
            ]
            .concat()
        };
        Self {
            prefix,
            tables: [
                Relation {
                    rows: vec![
                        [[0, 0, 0, 0, 0, 0, 2].as_slice(), &[17; 32]].concat(),
                        [[0, 0, 1, 0, 0, 0, 0].as_slice(), &[18; 32]].concat(),
                    ],
                },
                Relation {
                    rows: vec![occurrence(33), occurrence(34)],
                },
                Relation {
                    rows: vec![
                        vec![0, 0, 1, 0, 0, 0, 0],
                        vec![0, 1, 1, 0, 0, 0, 1],
                    ],
                },
                Relation {
                    rows: vec![vec![0, 1, 0, 1, 1, 0, 0, 0, 0, 0, 0]],
                },
                Relation {
                    rows: vec![vec![0, 0, 1, 0]],
                },
            ],
        }
    }

    pub(super) fn with_count(n: u8) -> Result<Self, Error> {
        if n > 2 {
            return Err(Error::Input);
        }
        let mut v = Self::a();
        let [seals, occ, atoms, witnesses, alts] = &mut v.tables;
        v.prefix.get_mut(367..).ok_or(Error::Fidelity)?.fill(14 - n);
        *seals.rows.first_mut().ok_or(Error::Fidelity)? =
            [[0, 0, 0, 0, 0, 0, n].as_slice(), &[20 - n; 32]].concat();
        occ.rows.truncate(usize::from(n));
        if n == 0 {
            atoms.rows.clear();
            witnesses.rows.clear();
            alts.rows.clear();
        }
        Ok(v)
    }

    pub(super) fn pack(&self) -> Result<Fixture, Error> {
        let mut catalogue = self.prefix.clone();
        let mut segments = std::array::from_fn(|_| Transfer::default());
        let s0 = sum(&[b"GSC.scope.1", &self.prefix]);
        let mut binding = s0;
        let mut inputs = [0; 32];
        let mut start = catalogue.len();
        for ((role, table), delivery) in
            (1u8..=5).zip(&self.tables).zip(&mut segments)
        {
            let mut child = [0; 32];
            let n = u32::try_from(table.rows.len())
                .map_err(|_| Error::Limit)?
                .to_be_bytes();
            if !table.rows.is_empty() {
                delivery.bytes = [
                    b"GSCS\x01".as_slice(),
                    &[role],
                    &binding,
                    &[0, 0],
                    &n,
                    &table.rows.concat(),
                ]
                .concat();
                let scope = sum(&[
                    b"GOLP.scope.v1\0\x20",
                    &[1; 32],
                    &[0, 32],
                    &[2; 32],
                    &[0, 48],
                    b"GSC.segment.1",
                    &binding,
                    &[role, 0, 0],
                ]);
                let length = u32::try_from(delivery.bytes.len())
                    .map_err(|_| Error::Limit)?;
                delivery.manifest =
                    [b"GOLP\x01".as_slice(), &scope, &length.to_be_bytes()]
                        .concat();
                for page in delivery.bytes.chunks(32768) {
                    delivery.manifest.extend(sum(&[
                        b"GOLP.page.v1",
                        &scope,
                        page,
                    ]));
                }
                child = sum(&[b"GSC.child.1", &delivery.manifest]);
            }
            catalogue.push(role);
            catalogue.extend(binding);
            catalogue.extend([0, 0, 255, 255]);
            catalogue.extend(n);
            catalogue.extend(
                u32::try_from(delivery.bytes.len())
                    .map_err(|_| Error::Limit)?
                    .to_be_bytes(),
            );
            for key in [table.rows.first(), table.rows.last()] {
                if let Some(record) = key {
                    let width = match role {
                        1 => 3,
                        2 => 32,
                        3 => {
                            record.len().checked_sub(2).ok_or(Error::Input)?
                        },
                        4 => {
                            record.len().checked_sub(4).ok_or(Error::Input)?
                        },
                        _ => record.len(),
                    };
                    catalogue
                        .push(u8::try_from(width).map_err(|_| Error::Limit)?);
                    catalogue
                        .extend(record.get(..width).ok_or(Error::Fidelity)?);
                } else {
                    catalogue.push(0);
                }
            }
            catalogue.extend(child);
            if role == 2 {
                inputs = sum(&[
                    b"GSC.input.1",
                    &s0,
                    catalogue.get(start..).ok_or(Error::Fidelity)?,
                ]);
                binding = sum(&[b"GSC.bound.1", &s0, &inputs]);
                start = catalogue.len();
            }
        }
        let model = sum(&[
            b"GSC.model.1",
            &binding,
            catalogue.get(start..).ok_or(Error::Fidelity)?,
        ]);
        catalogue.extend(inputs);
        catalogue.extend(model);
        let [seals, occurrences, ..] = &self.tables;
        Ok(Fixture {
            prefix: self.prefix.clone(),
            catalogue,
            segments,
            seals: seals.rows.concat(),
            occurrences: occurrences.rows.concat(),
        })
    }
}
