//! Frozen external vectors and refreshed-pin mutations.

mod vectors;

use vectors::{Fixture, Vector};

use super::{
    Error, StaticAdmission, StaticEvidence, StaticProof, StaticSegment,
};

type Test = Result<(), Box<dyn std::error::Error>>;

const GOLD: &[u8] = b"GOLD\x02\0\0\0\x07\0\0\0\x36domain D=A;input E(D);output R(D);rule a:R(?x):-E(?x);\0\x01\x01\x01\0\0";

fn audit(approved: &Fixture, supplied: &Fixture) -> Result<(), Error> {
    // Refresh only the outer transport commitment. The approved prefix and
    // both complete source streams remain independent of the candidate.
    let mut admission = approved.admission();
    admission.catalogue = supplied.pin();
    StaticProof::audit_detached(&admission, &supplied.evidence(), &|| true)
}

#[test]
fn same_tuple_does_not_cover_a_missing_occurrence() -> Test {
    let v = Vector::a();
    let admitted = v.pack()?;
    let mut stripped = v.clone();
    let [_, occurrences, ..] = &mut stripped.tables;
    occurrences.rows.truncate(1);
    assert_eq!(audit(&admitted, &stripped.pack()?), Err(Error::Scope));
    let mut repinned = Vector::with_count(1)?;
    repinned.prefix = v.prefix;
    assert_eq!(audit(&admitted, &repinned.pack()?), Err(Error::Scope));
    Ok(())
}

#[test]
fn frozen_static_catalogues() -> Test {
    for (v, size, digest) in [
        (
            Vector::a(),
            960,
            "436857c812f133800bd29e22c3a6c7f5ed1f8f67d02ec9b367bc1a119b4f49db",
        ),
        (
            Vector::with_count(1)?,
            960,
            "4e2717d33af2a77ccfc608e2d6969be8ae4bee551d58edf8ea5e1d729131feea",
        ),
        (
            Vector::with_count(0)?,
            864,
            "432837a388cb9802c7d07612f0de5a943b2fbe0a6ee71e8a65e6b5538fc11394",
        ),
    ] {
        let f = v.pack()?;
        assert_eq!(f.catalogue.len(), size);
        let actual = f
            .pin()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        assert_eq!(actual, digest);
        audit(&f, &f)?;
    }
    Ok(())
}

#[test]
fn repinned_semantic_mutations_reach_replay() -> Test {
    let approved = Vector::a().pack()?;
    for mutation in 0..6 {
        let mut v = Vector::a();
        let [_, _, atoms, witnesses, alternatives] = &mut v.tables;
        match mutation {
            0 => {
                atoms.rows.truncate(1);
                witnesses.rows.clear();
                alternatives.rows.clear();
            },
            1 => {
                *atoms
                    .rows
                    .last_mut()
                    .ok_or(Error::Input)?
                    .last_mut()
                    .ok_or(Error::Input)? = 2;
            },
            2 => {
                *witnesses
                    .rows
                    .first_mut()
                    .ok_or(Error::Input)?
                    .last_mut()
                    .ok_or(Error::Input)? = 1;
            },
            3 => {
                alternatives.rows.clear();
            },
            4 => {
                *alternatives
                    .rows
                    .first_mut()
                    .ok_or(Error::Input)?
                    .last_mut()
                    .ok_or(Error::Input)? = 1;
            },
            _ => {
                *witnesses
                    .rows
                    .first_mut()
                    .ok_or(Error::Input)?
                    .get_mut(1)
                    .ok_or(Error::Input)? = 0;
            },
        }
        let altered = v.pack()?;
        let mut trusted = approved.admission();
        trusted.catalogue = altered.pin();
        let mut meter = super::Meter {
            remaining: super::WORK,
            bytes: super::LOGICAL_BYTES,
            cancelled: &|| false,
        };
        super::catalogue::authenticate(
            &trusted,
            &altered.evidence(),
            &mut meter,
        )?;
        assert_eq!(
            audit(&approved, &altered),
            Err(if mutation == 4 {
                Error::Unknown
            } else {
                Error::Fidelity
            })
        );
    }
    Ok(())
}

#[test]
fn rejects_every_changed_catalogue_byte_even_under_new_transport_pin() -> Test
{
    let trusted = Vector::a().pack()?;
    let mut changed = Vector::a().pack()?;
    for i in 0..changed.catalogue.len() {
        *changed.catalogue.get_mut(i).ok_or(Error::Input)? ^= 1;
        assert_eq!(audit(&trusted, &changed), Err(Error::Fidelity));
        *changed.catalogue.get_mut(i).ok_or(Error::Input)? ^= 1;
    }
    changed.catalogue.push(0);
    assert_eq!(audit(&trusted, &changed), Err(Error::Fidelity));
    while changed.catalogue.pop().is_some() {
        if changed.catalogue.len() < trusted.catalogue.len() {
            assert!(audit(&trusted, &changed).is_err());
        }
    }
    Ok(())
}

#[test]
fn transport_refuses_every_truncation_and_altered_page() -> Test {
    let fixture = Vector::a().pack()?;
    for (i, s) in fixture.segments.iter().enumerate() {
        for n in 0..s.bytes.len() {
            let mut evidence = fixture.evidence();
            evidence.segments.get_mut(i).ok_or(Error::Input)?.bytes =
                s.bytes.get(..n).ok_or(Error::Input)?;
            assert!(
                StaticProof::audit_detached(
                    &fixture.admission(),
                    &evidence,
                    &|| true
                )
                .is_err()
            );
        }
        let mut bytes = s.bytes.clone();
        let mut manifest = s.manifest.clone();
        for j in 0..manifest.len() {
            *manifest.get_mut(j).ok_or(Error::Input)? ^= 1;
            let mut evidence = fixture.evidence();
            evidence.segments.get_mut(i).ok_or(Error::Input)?.manifest =
                &manifest;
            assert_eq!(
                StaticProof::audit_detached(
                    &fixture.admission(),
                    &evidence,
                    &|| true
                ),
                Err(Error::Fidelity)
            );
            *manifest.get_mut(j).ok_or(Error::Input)? ^= 1;
        }
        bytes.push(0);
        let mut evidence = fixture.evidence();
        evidence.segments.get_mut(i).ok_or(Error::Input)?.bytes = &bytes;
        assert!(
            StaticProof::audit_detached(
                &fixture.admission(),
                &evidence,
                &|| true
            )
            .is_err()
        );
    }
    Ok(())
}

#[test]
fn terminal_refusal_at_every_meter_boundary() -> Test {
    use std::cell::Cell;
    let fixture = Vector::a().pack()?;
    let visits = Cell::new(0);
    let run = |last| {
        visits.set(0);
        StaticProof::audit_detached(
            &fixture.admission(),
            &fixture.evidence(),
            &|| {
                visits.set(visits.get() + 1);
                visits.get() < last
            },
        )
    };
    run(usize::MAX)?;
    let total = visits.get();
    assert!(total > 20);
    for last in 1..=total {
        assert_eq!(run(last), Err(Error::Limit));
        assert_eq!(visits.get(), last);
    }
    Ok(())
}

#[test]
fn active_identity_order_and_empty_seals_are_mandatory() -> Test {
    for case in 0..7 {
        let mut v = Vector::a();
        let [seals, occ, atoms, _, alts] = &mut v.tables;
        match case {
            0 => seals.rows.truncate(1),
            1 => occ.rows.reverse(),
            2 => {
                let first = occ.rows.first().ok_or(Error::Input)?.clone();
                *occ.rows.last_mut().ok_or(Error::Input)? = first;
            },
            3 => {
                *occ.rows
                    .first_mut()
                    .ok_or(Error::Input)?
                    .last_mut()
                    .ok_or(Error::Input)? = 1;
            },
            4 => atoms.rows.reverse(),
            5 => alts.rows.push(vec![0, 0, 1, 0]),
            _ => {
                *occ.rows
                    .first_mut()
                    .ok_or(Error::Input)?
                    .last_mut()
                    .ok_or(Error::Input)? = 2;
            },
        }
        let f = v.pack()?;
        let expected = match case {
            0 | 3 => Error::Scope,
            6 => Error::Fidelity,
            _ => Error::Duplicate,
        };
        assert_eq!(audit(&f, &f), Err(expected));
    }
    Ok(())
}

#[test]
fn split_record_and_multi_column_replay() -> Test {
    use sha2::{Digest, Sha256};
    let text =
        b"domain D=A|B;input E(D,D);output R(D);rule a:R(?x):-E(?x,?x);";
    let size = u32::try_from(text.len())?.to_be_bytes();
    let gold = [
        b"GOLD\x02\0\0\0\x07".as_slice(),
        &size,
        text,
        &[0, 1, 1, 2, 0, 0],
    ]
    .concat();
    let mut v = Vector::a();
    v.prefix
        .get_mut(303..335)
        .ok_or(Error::Input)?
        .copy_from_slice(&Sha256::digest(&gold));
    v.prefix.get_mut(367..).ok_or(Error::Input)?.fill(99);
    let [seals, occ, atoms, witnesses, alts] = &mut v.tables;
    *seals.rows.first_mut().ok_or(Error::Input)? =
        [[0, 0, 0, 0, 0, 1, 70].as_slice(), &[51; 32]].concat();
    occ.rows = (1u16..=326)
        .map(|id| {
            let i = u8::from(id % 2 == 0);
            [
                [0; 30].as_slice(),
                &id.to_be_bytes(),
                &[49; 32],
                &[65; 32],
                &[0, 0, 2, i, i, 0],
            ]
            .concat()
        })
        .collect();
    atoms.rows = vec![
        vec![0, 0, 2, 0, 0, 0, 0, 0],
        vec![0, 0, 2, 1, 1, 0, 0, 0],
        vec![0, 1, 1, 0, 0, 0, 1],
        vec![0, 1, 1, 1, 0, 0, 1],
    ];
    witnesses.rows.push(vec![0, 1, 0, 1, 1, 1, 0, 0, 0, 0, 1]);
    alts.rows.push(vec![0, 0, 1, 1]);
    let mut f = v.pack()?;
    let admission = StaticAdmission {
        gold: &gold,
        ..f.admission()
    };
    StaticProof::audit_detached(&admission, &f.evidence(), &|| true)?;
    let [_, stream, ..] = &mut f.segments;
    assert_eq!(stream.bytes.len(), 33296);
    *stream.bytes.get_mut(32768).ok_or(Error::Input)? ^= 1;
    let admission = StaticAdmission {
        gold: &gold,
        ..f.admission()
    };
    assert_eq!(
        StaticProof::audit_detached(&admission, &f.evidence(), &|| true),
        Err(Error::Fidelity)
    );
    Ok(())
}

#[test]
fn shared_meter_cannot_restart_before_replay() -> Test {
    let fixture = Vector::a().pack()?;
    let run = |remaining, bytes| {
        let mut meter = super::Meter {
            remaining,
            bytes,
            cancelled: &|| false,
        };
        StaticProof::audit_with_meter(
            &fixture.admission(),
            &fixture.evidence(),
            &mut meter,
        )?;
        Ok::<_, Error>((remaining - meter.remaining, bytes - meter.bytes))
    };
    let (work, memory) = run(super::WORK, super::LOGICAL_BYTES)?;
    assert_eq!(run(work, memory)?, (work, memory));
    assert_eq!(run(work - 1, memory), Err(Error::Limit));
    assert_eq!(run(work, memory - 1), Err(Error::Limit));
    Ok(())
}

#[test]
fn mismatched_admission_and_unsupported_capabilities_fail_closed() -> Test {
    let trusted = Vector::a().pack()?;
    let mut stale = trusted.admission();
    stale.catalogue = [1; 32];
    assert_eq!(
        StaticProof::audit_detached(&stale, &trusted.evidence(), &|| true),
        Err(Error::Scope)
    );
    for n in 0..15 {
        let mut changed = Vector::a();
        *changed.prefix.get_mut(n).ok_or(Error::Input)? ^= 1;
        let f = changed.pack()?;
        assert_eq!(audit(&f, &f), Err(Error::Fidelity));
    }
    for n in 0..12 {
        let mut changed = Vector::a();
        changed
            .prefix
            .get_mut(15 + 32 * n..47 + 32 * n)
            .ok_or(Error::Input)?
            .fill(0);
        let f = changed.pack()?;
        assert_eq!(audit(&f, &f), Err(Error::Scope));
        assert!(audit(&trusted, &f).is_err());
    }
    let mut invalid = trusted.admission();
    invalid.gold = b"GOLD\x01";
    assert_eq!(
        StaticProof::audit_detached(&invalid, &trusted.evidence(), &|| true),
        Err(Error::Fidelity)
    );
    Ok(())
}

#[test]
fn ordered_alternatives_and_bound_signed_inputs() -> Test {
    use sha2::{Digest, Sha256};
    let text=b"domain D=A;input E(D);output R(D);rule a:R(?x):-!E(?x);rule b:R(?x):-!E(?x);";
    let size = u32::try_from(text.len())?.to_be_bytes();
    let gold = [
        b"GOLD\x02\0\0\0\x07".as_slice(),
        &size,
        text,
        &[0, 2, 1, 1, 0, 0, 1, 1, 0, 0],
    ]
    .concat();
    let mut v = Vector::a();
    v.prefix
        .get_mut(303..335)
        .ok_or(Error::Input)?
        .copy_from_slice(&Sha256::digest(&gold));
    let [seals, occ, atoms, _, alts] = &mut v.tables;
    seals.rows = vec![
        [[0, 0, 0, 0, 0, 0, 0].as_slice(), &[25; 32]].concat(),
        [[0, 0, 1, 0, 0, 0, 2].as_slice(), &[26; 32]].concat(),
    ];
    for item in &mut occ.rows {
        *item.last_mut().ok_or(Error::Input)? = 1;
    }
    *atoms
        .rows
        .first_mut()
        .ok_or(Error::Input)?
        .get_mut(4)
        .ok_or(Error::Input)? = 1;
    alts.rows.push(vec![0, 1, 1, 0]);
    let trusted = v.pack()?;
    let replay = |proposal: &Fixture| {
        let expected = StaticAdmission {
            gold: &gold,
            catalogue: proposal.pin(),
            ..trusted.admission()
        };
        StaticProof::audit_detached(&expected, &proposal.evidence(), &|| true)
    };
    replay(&trusted)?;
    let [_, _, _, witnesses, _] = &mut v.tables;
    *witnesses
        .rows
        .first_mut()
        .ok_or(Error::Input)?
        .last_mut()
        .ok_or(Error::Input)? = 1;
    assert_eq!(replay(&v.pack()?), Err(Error::Fidelity));
    let [_, _, _, witnesses, alternatives] = &mut v.tables;
    *witnesses
        .rows
        .first_mut()
        .ok_or(Error::Input)?
        .last_mut()
        .ok_or(Error::Input)? = 0;
    alternatives.rows.truncate(1);
    assert_eq!(replay(&v.pack()?), Err(Error::Fidelity));
    Ok(())
}

#[test]
fn hostile_counts_and_oversized_manifest_fail_before_materialization() -> Test
{
    use super::records::{Role, Table};
    let mut meter = super::Meter {
        remaining: super::WORK,
        bytes: super::LOGICAL_BYTES,
        cancelled: &|| false,
    };
    for role in [
        Role::Seals,
        Role::Occurrences,
        Role::Closure,
        Role::Witnesses,
        Role::Alternatives,
    ] {
        let table = Table {
            role,
            count: usize::MAX,
            data: &[],
        };
        assert_eq!(
            table.scan(&mut meter, |_, _, _| Ok(())),
            Err(Error::Limit)
        );
        let table = Table {
            role,
            count: 1,
            data: &[0; 109],
        };
        assert_eq!(
            table.scan(&mut meter, |_, _, _| Ok(())),
            Err(Error::Fidelity)
        );
    }
    assert_eq!(meter.remaining, super::WORK);
    let mut f = Vector::a().pack()?;
    let [first, ..] = &mut f.segments;
    first.manifest.resize(8234, 0);
    assert_eq!(audit(&f, &f), Err(Error::Limit));
    Ok(())
}

#[test]
fn detached_minimum_reserves_a_fourth_owned_binary_row() -> Test {
    use crate::rules::SparseProgram;
    let domain = (0..110)
        .map(|id| format!("N{id:03}"))
        .collect::<Vec<_>>()
        .join("|");
    let source = format!(
        "domain D={domain};input E(D,D);input Empty(D);output R(D);rule a:R(?x):-Empty(?x);"
    );
    let program = SparseProgram::compile(&source)?;
    let gold = program.canonical_bytes()?;
    for n in [8_000u16, 12_000] {
        let mut v = Vector::a();
        v.prefix
            .get_mut(303..335)
            .ok_or(Error::Input)?
            .copy_from_slice(&program.digest()?);
        let [seals, occ, atoms, witnesses, alts] = &mut v.tables;
        seals.rows = vec![
            [[0, 0, 0].as_slice(), &u32::from(n).to_be_bytes(), &[11; 32]]
                .concat(),
            [[0, 0, 1, 0, 0, 0, 0].as_slice(), &[12; 32]].concat(),
            [[0, 1, 0, 0, 0, 0, 0].as_slice(), &[13; 32]].concat(),
            [[0, 1, 1, 0, 0, 0, 0].as_slice(), &[14; 32]].concat(),
        ];
        for table in [occ, atoms, witnesses, alts] {
            table.rows.clear();
        }
        let [_, occ, atoms, _, _] = &mut v.tables;
        for i in 0..n {
            let atom =
                [0, 0, 2, u8::try_from(i / 110)?, u8::try_from(i % 110)?, 0];
            occ.rows.push(
                [
                    [0; 30].as_slice(),
                    &(i + 1).to_be_bytes(),
                    &[31; 32],
                    &[41; 32],
                    &atom,
                ]
                .concat(),
            );
            atoms.rows.push([atom.as_slice(), &[0, 0]].concat());
        }
        let fixture = v.pack()?;
        let admitted = StaticAdmission {
            gold: &gold,
            ..fixture.admission()
        };
        let result = StaticProof::audit_detached(
            &admitted,
            &fixture.evidence(),
            &|| true,
        );
        // Occurrence, distinct input, submitted closure and independent
        // minimum.
        let lower_bound = usize::from(n) * 4 * (2048 + 2 * 640);
        if lower_bound > 134_217_728 {
            assert_eq!(result, Err(Error::Limit));
        } else {
            result?;
        }
    }
    Ok(())
}

#[test]
fn borrowed_manifest_checks_gate_immediately_before_each_hash() -> Test {
    use crate::provenance::{Manifest, Scope};
    let scope = Scope::new(b"tenant", b"revision", b"role")?;
    let mut bytes = vec![42; 32769];
    let manifest = Manifest::build(scope, &bytes)?;
    let mut visits = 0;
    *bytes.first_mut().ok_or(Error::Input)? = 99;
    assert!(!manifest.matches_payload(&bytes, || {
        visits += 1;
        Ok::<_, Error>(())
    })?);
    assert_eq!(visits, 1);
    *bytes.first_mut().ok_or(Error::Input)? = 42;
    *bytes.last_mut().ok_or(Error::Input)? = 99;
    visits = 0;
    assert_eq!(
        manifest.matches_payload(&bytes, || {
            visits += 1;
            if visits == 2 {
                Err(Error::Limit)
            } else {
                Ok(())
            }
        }),
        Err(Error::Limit)
    );
    assert_eq!(visits, 2);
    assert!(!manifest.matches_payload(&[], || Err(Error::Limit))?);
    assert!(Manifest::build(scope, &[]).is_err());
    Ok(())
}

#[test]
fn copied_witness_and_first_head_require_separate_allowances() -> Test {
    use crate::rules::{Polarity, SparseProgram};
    let f = Vector::a().pack()?;
    let program = SparseProgram::from_bytes(
        GOLD,
        f.prefix.get(303..335).ok_or(Error::Input)?.try_into()?,
    )?;
    let facts = [program.input("E", &["A"], Polarity::Support)?];
    let candidate = program.solve(&facts, &|| false)?;
    let minimum = 2 * (2048 + 640) + (2048 + 768) + 2 * (64 + 16);
    let verify = |bytes| {
        let mut meter = super::Meter {
            remaining: super::WORK,
            bytes,
            cancelled: &|| false,
        };
        super::checker::verify_detached(
            &program.schema,
            &facts,
            &candidate,
            &mut meter,
        )
    };
    assert_eq!(verify(minimum - 1), Err(Error::Limit));
    verify(minimum)?;
    Ok(())
}

#[test]
fn impossible_segment_counts_stop_before_any_page_work() -> Test {
    use std::cell::Cell;
    for role in 0..5 {
        for count in [0_u32, 3, 65_537, u32::MAX] {
            let mut f = Vector::a().pack()?;
            let segment = f.segments.get_mut(role).ok_or(Error::Input)?;
            segment
                .bytes
                .get_mut(40..44)
                .ok_or(Error::Input)?
                .copy_from_slice(&count.to_be_bytes());
            let polls = Cell::new(0);
            let result = StaticProof::audit_detached(
                &f.admission(),
                &f.evidence(),
                &|| {
                    polls.set(polls.get() + 1);
                    true
                },
            );
            assert!(result.is_err());
            assert_eq!(polls.get(), 1, "role {role}, count {count}");
        }
    }
    Ok(())
}

#[test]
fn populated_segment_extents_cover_exact_limits_only() {
    use crate::knowledge_kernel::segment_extent;
    for (role, cap, lo, hi) in [
        (1, 16_384, 39, 39),
        (2, 16_384, 101, 108),
        (3, 16_384, 7, 14),
        (4, 16_384, 11, 18),
        (5, 65_536, 3, 19),
    ] {
        for count in [1, cap - 1, cap] {
            assert!(segment_extent(role, count, count * lo));
            assert!(segment_extent(role, count, count * hi));
            assert!(!segment_extent(role, count, count * lo - 1));
            assert!(!segment_extent(role, count, count * hi + 1));
        }
        assert!(!segment_extent(role, 0, 0));
        assert!(!segment_extent(role, cap + 1, (cap + 1) * lo));
        assert!(!segment_extent(role, u32::MAX, u32::MAX));
    }
    for role in [0, 6, 255] {
        assert!(!segment_extent(role, 1, 39));
    }
}
