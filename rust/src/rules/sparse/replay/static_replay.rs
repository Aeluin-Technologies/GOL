//! Independent fixtures for profile negotiation and final relation equality.

use sha2::{Digest, Sha256};

use super::{Error, SparseProgram, StaticProofPin};
use crate::rules::Polarity::Support;

type Test = Result<(), Box<dyn std::error::Error>>;

const GOLD: &[u8] = b"GOLD\x02\0\0\0\x07\0\0\0\x36domain D=A;input E(D);output R(D);rule a:R(?x):-E(?x);\0\x01\x01\x01\0\0";

const PROFILE: &[u8] = b"GOLD\x02\0\0\0\x07";

fn pin(bytes: &[u8]) -> Result<StaticProofPin, Error> {
    StaticProofPin::new(
        PROFILE,
        [1; 32],
        [2; 32],
        [3; 32],
        Sha256::digest(bytes).into(),
    )
}

#[test]
fn same_logical_rows_do_not_validate_another_scope() -> Test {
    let expected = pin(GOLD)?;
    let program = SparseProgram::from_bytes(GOLD, expected.program)?;
    let facts = [program.input("E", &["A"], Support)?];
    let proof = program.prove_static(expected, &facts, &|| false)?;
    proof.verify(expected, GOLD, &facts, &|| false)?;
    for changed in [
        StaticProofPin {
            scope: [9; 32],
            ..expected
        },
        StaticProofPin {
            checker: [9; 32],
            ..expected
        },
        StaticProofPin {
            compiler: [9; 32],
            ..expected
        },
        StaticProofPin {
            program: [9; 32],
            ..expected
        },
    ] {
        assert_eq!(
            proof.verify(changed, GOLD, &facts, &|| false),
            Err(Error::Scope)
        );
    }
    assert!(proof.verify(expected, GOLD, &[], &|| false).is_err());
    assert_eq!(
        proof.verify(expected, GOLD, &facts, &|| true),
        Err(Error::Limit)
    );
    let [single] = facts;
    let repeated = [single.clone(), single];
    assert_eq!(
        proof.verify(expected, GOLD, &repeated, &|| false),
        Err(Error::Duplicate)
    );
    Ok(())
}

#[test]
fn negotiation_requires_each_capability_and_pin() -> Test {
    let full = [1; 32];
    for profile in [
        b"GOLD\x01".as_slice(),
        b"GOLE\x01",
        b"GOLD\x03\0\0\0\x07",
        b"GOLD\x02\0\0\0\x0f",
        b"GOLD\x02\0\0\0\x07\0",
    ] {
        assert!(StaticProofPin::new(profile, full, full, full, full).is_err());
    }
    for mask in 0..=u8::MAX {
        let mut profile = *b"GOLD\x02\0\0\0\x07";
        *profile.last_mut().ok_or(Error::Fidelity)? = mask;
        assert_eq!(
            StaticProofPin::new(&profile, full, full, full, full).is_ok(),
            mask == 7
        );
    }
    for i in 0..4 {
        let mut pins = [full; 4];
        *pins.get_mut(i).ok_or(Error::Fidelity)? = [0; 32];
        let [a, b, c, d] = pins;
        assert!(matches!(
            StaticProofPin::new(PROFILE, a, b, c, d),
            Err(Error::Scope)
        ));
    }
    Ok(())
}

#[test]
fn refreshed_program_pins_do_not_upgrade_legacy_or_future_images() -> Test {
    let expected = pin(GOLD)?;
    let program = SparseProgram::from_bytes(GOLD, expected.program)?;
    let legacy = crate::rules::Program::compile(
        "domain D=A;input E(D);output R(D);rule a:R(?x):-E(?x);",
    )?
    .canonical_bytes()?;
    let mut future = GOLD.to_vec();
    *future.get_mut(8).ok_or(Error::Fidelity)? = 15;
    let mut proof = program.prove_static(expected, &[], &|| false)?;
    for bytes in [legacy, future] {
        let refreshed = pin(&bytes)?;
        assert!(matches!(
            program.prove_static(refreshed, &[], &|| false),
            Err(Error::Scope)
        ));
        proof.pin = refreshed;
        assert_eq!(
            proof.verify(refreshed, &bytes, &[], &|| false),
            Err(Error::Fidelity)
        );
    }
    Ok(())
}

#[test]
fn every_alternative_and_minimum_witness_must_replay() -> Test {
    let program = SparseProgram::compile(
        "domain D=A|B;input E(D);output R(D);rule a:R(?x):-E(?x);rule b:R(?x):-E(?x);",
    )?;
    let bytes = program.canonical_bytes()?;
    let expected = pin(&bytes)?;
    let a = program.input("E", &["A"], Support)?;
    let b = program.input("E", &["B"], Support)?;
    for facts in [vec![], vec![a.clone()], vec![b.clone()], vec![a, b]] {
        let mut proof = program.prove_static(expected, &facts, &|| false)?;
        let check = |proof: &super::StaticProof| {
            proof.verify(expected, &bytes, &facts, &|| false)
        };
        check(&proof)?;
        if facts.is_empty() {
            continue;
        }
        let alternate =
            proof.candidate.supports.pop_last().ok_or(Error::Fidelity)?;
        assert_eq!(check(&proof), Err(Error::Fidelity));
        assert!(proof.candidate.supports.insert(alternate.clone()));
        let target = proof
            .candidate
            .rows
            .values_mut()
            .rev()
            .find(|step| step.witness.is_some())
            .ok_or(Error::Fidelity)?;
        target.witness = Some(alternate);
        assert_eq!(check(&proof), Err(Error::Fidelity));
    }
    Ok(())
}

#[test]
fn verifier_reserves_its_own_rows_and_supports_before_replay() -> Test {
    use super::Meter;

    let expected = pin(GOLD)?;
    let program = SparseProgram::from_bytes(GOLD, expected.program)?;
    let facts = [program.input("E", &["A"], Support)?];
    let mut proof = program.prove_static(expected, &facts, &|| false)?;
    let mut meter = Meter {
        remaining: super::WORK,
        bytes: 0,
        cancelled: &|| false,
    };
    assert_eq!(
        proof.preflight(&program, &facts, &mut meter),
        Err(Error::Limit)
    );
    let mut envelope = Meter {
        remaining: super::WORK,
        bytes: super::LOGICAL_BYTES,
        cancelled: &|| false,
    };
    for row in proof.candidate.rows.keys() {
        envelope.row(row)?;
    }
    meter.bytes = super::LOGICAL_BYTES - envelope.bytes;
    assert_eq!(
        proof.preflight(&program, &facts, &mut meter),
        Err(Error::Limit)
    );
    proof.verify(expected, GOLD, &facts, &|| false)?;

    let (mut output, step) =
        proof.candidate.rows.pop_last().ok_or(Error::Fidelity)?;
    *output.values.first_mut().ok_or(Error::Fidelity)? = "B".into();
    assert!(proof.candidate.rows.insert(output, step).is_none());
    assert_eq!(
        proof.verify(expected, GOLD, &facts, &|| false),
        Err(Error::Unknown)
    );
    Ok(())
}
