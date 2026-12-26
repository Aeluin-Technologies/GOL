//! Real GOLC, GOLE and both GOLD compilers at the private replay boundary.

use std::sync::atomic::{AtomicBool, Ordering};

use galadril_ontology::archive::{
    MappingEvidence, StaticMapping, compile_archive,
};
use galadril_ontology::authorization::{Access, Operation, compile};
use galadril_ontology::certification::{Pin, encode};
use galadril_ontology::deduction::{self, Engine, Model, Reference, Scope};
use galadril_ontology::rules::{
    Polarity, Program, SparseProgram, StaticProofPin,
};
use sha2::{Digest, Sha256};

use super::{
    All, PermissionCheck, PermissionOutcome, PermissionProvider, Refuse,
    fixture,
};

#[derive(Default)]
struct Revoked {
    revoked: AtomicBool,
    denied: AtomicBool,
}

impl PermissionProvider for Revoked {
    async fn check(&self, request: PermissionCheck<'_>) -> PermissionOutcome {
        if self.revoked.load(Ordering::Relaxed) {
            self.denied.store(true, Ordering::Relaxed);
            PermissionOutcome::Deny
        } else {
            PermissionOutcome::Allow(request.consistency.clone())
        }
    }
}

const BODY: &str = "
    domain D=A|B;
    input E(D);
    output R(D);
    rule a:R(?x):-E(?x),E(?y);
    rule b:R(?x):-E(?x);
    rule c:R(?x):-R(?x);
    rule d:!R(?x):-!E(?x);
";
const PROFILE: &[u8] = b"GOLD\x02\0\0\0\x07";

fn target(
    bytes: &[u8],
) -> Result<StaticProofPin, galadril_ontology::rules::Error> {
    StaticProofPin::new(
        PROFILE,
        [8; 32],
        [9; 32],
        [10; 32],
        Sha256::digest(bytes).into(),
    )
}

#[tokio::test]
async fn mapping_replays_every_signed_cut_and_refuses_substitution()
-> fixture::TestResult {
    let source = format!("rules Paths on Document {{ {BODY} }}");
    let project = fixture::extended_project(0, false, "String", &source)?;
    let env = fixture::environment(&project)?;
    let compiled = compile(&project, &env);
    let runtime = fixture::runtime(compiled.publishable().ok_or("contract")?);
    let archive = compile_archive(&project, &env)?;
    let access =
        fixture::access(&project, "Document", None, "d1", Operation::Read)?;
    let old = Program::compile(BODY)?;
    let gold = SparseProgram::compile(BODY)?.canonical_bytes()?;
    for mask in 0u8..16 {
        let pin = Pin::new([2; 32], archive.pin().0, [mask + 1; 32])?;
        let scope = Scope::new([4; 32], old.digest()?, u64::from(mask) + 1)?;
        let facts = old
            .tuples()
            .filter(|(id, t)| t.predicate() == "E" && mask & (1 << id.0) != 0)
            .map(|(id, _)| id)
            .collect::<Vec<_>>();
        let snapshot = old.snapshot(scope, &facts)?;
        let model =
            deduction::verify(&snapshot, &Reference.derive(&snapshot)?)?;
        let gole = encode(pin, &model)?;
        let approved = StaticMapping {
            instance: access.instance.clone(),
            purpose: access.purpose.clone(),
            destination: access.destination.clone(),
            name: "Paths".parse()?,
            scope,
            pin,
            source: Sha256::digest(BODY).into(),
            proof: Sha256::digest(&gole).into(),
            checker: [5; 32],
            mapping: [6; 32],
            obligations: [7; 32],
            target: target(&gold)?,
        };
        let evidence = MappingEvidence {
            claim: &approved,
            archive: archive.bytes(),
            source: BODY,
            proof: &gole,
            target: &gold,
        };
        approved
            .verify(evidence, &facts, &access, &runtime, &All, &|record| {
                record == &approved
            })
            .await?;
        if mask != 15 {
            continue;
        }
        assert!(model.contains(old.atom("R", &["A"], Polarity::Refute)?));
        assert_eq!(model.supports().len(), 10);
        assert!(
            approved
                .verify(evidence, &facts, &access, &runtime, &Refuse, &|_| {
                    true
                })
                .await
                .is_err()
        );
        assert!(
            approved
                .verify(evidence, &[], &access, &runtime, &All, &|_| true)
                .await
                .is_err()
        );
        let attempts = std::cell::Cell::new(0);
        let count = |_: &StaticMapping| {
            attempts.set(attempts.get() + 1);
            true
        };
        approved
            .verify(evidence, &facts, &access, &runtime, &All, &count)
            .await?;
        let limit = attempts.replace(0);
        assert!(limit > model.atoms().len() + model.supports().len());
        assert!(
            approved
                .verify(evidence, &facts, &access, &runtime, &All, &|record| {
                    count(record) && attempts.get() < limit
                })
                .await
                .is_err()
        );
        // Revoke only after the program was read. The separate host fence
        // remains open, so a missing final policy decision would pass.
        let provider = Revoked::default();
        attempts.set(0);
        let outcome = approved
            .verify(
                evidence,
                &facts,
                &access,
                &runtime,
                &provider,
                &|record| {
                    if count(record) && attempts.get() == limit - 1 {
                        provider.revoked.store(true, Ordering::Relaxed);
                    }
                    true
                },
            )
            .await;
        assert!(outcome.is_err());
        assert!(provider.denied.load(Ordering::Relaxed));
        substitutions(&approved, evidence, &model, &access, &runtime).await?;
    }
    Ok(())
}

async fn substitutions(
    approved: &StaticMapping,
    evidence: MappingEvidence<'_>,
    model: &Model,
    access: &Access,
    runtime: &fixture::Runtime<'_>,
) -> fixture::TestResult {
    let facts = model.snapshot().facts().iter().copied().collect::<Vec<_>>();
    let refuses = async |expected: &StaticMapping,
                         offered: MappingEvidence<'_>| {
        expected
            .verify(offered, &facts, access, runtime, &All, &|_| true)
            .await
            .is_err()
    };
    let mut damaged = evidence.proof.to_vec();
    *damaged.get_mut(4).ok_or("GOLE")? = 2;
    let mut relabelled = (*approved).clone();
    relabelled.proof = Sha256::digest(&damaged).into();
    assert!(
        refuses(
            &relabelled,
            MappingEvidence {
                claim: &relabelled,
                proof: &damaged,
                ..evidence
            }
        )
        .await
    );
    let other = BODY.replace("rule b", "rule z");
    let mut wrong_source = (*approved).clone();
    wrong_source.source = Sha256::digest(&other).into();
    assert!(
        refuses(
            &wrong_source,
            MappingEvidence {
                claim: &wrong_source,
                source: &other,
                ..evidence
            }
        )
        .await
    );
    for case in 0..10 {
        let mut wrong = (*approved).clone();
        match case {
            0 => wrong.obligations = [11; 32],
            1 => wrong.checker = [12; 32],
            2 => wrong.mapping = [13; 32],
            3 => wrong.name = "Other".parse()?,
            4 => wrong.instance.id = "other".into(),
            5 => wrong.instance.tenant = "foreign".into(),
            6 => {
                wrong.scope =
                    Scope::new([4; 32], *approved.scope.program(), 2)?
            },
            7 => {
                wrong.pin =
                    Pin::new([2; 32], *approved.pin.archive(), [14; 32])?
            },
            8 => wrong.destination = "Public".parse()?,
            _ => {
                wrong.target = StaticProofPin::new(
                    PROFILE,
                    [8; 32],
                    [9; 32],
                    [11; 32],
                    Sha256::digest(evidence.target).into(),
                )?
            },
        }
        let forged = MappingEvidence {
            claim: &wrong,
            ..evidence
        };
        assert!(refuses(approved, forged).await);
        if (3..=8).contains(&case) {
            assert!(refuses(&wrong, forged).await);
        }
    }
    let changed =
        SparseProgram::compile(&BODY.replace("E(?x),E(?y)", "E(?x)"))?
            .canonical_bytes()?;
    let mut changed_profile = evidence.target.to_vec();
    *changed_profile.get_mut(8).ok_or("mask")? = 15;
    for bytes in [
        &changed,
        &changed_profile,
        &Program::compile(BODY)?.canonical_bytes()?,
    ] {
        let mut repinned = (*approved).clone();
        repinned.target = target(bytes)?;
        assert!(
            refuses(
                &repinned,
                MappingEvidence {
                    claim: &repinned,
                    target: bytes,
                    ..evidence
                }
            )
            .await
        );
    }
    for (version, kind) in [(1u32, 0u32), (3, 4), (2, 0)] {
        let mut bytes = evidence.archive.to_vec();
        bytes
            .get_mut(4..8)
            .ok_or("version")?
            .copy_from_slice(&version.to_le_bytes());
        bytes
            .get_mut(28..32)
            .ok_or("kind")?
            .copy_from_slice(&kind.to_le_bytes());
        let header = Sha256::digest(bytes.get(..64).ok_or("header")?).into();
        let mut repinned = approved.clone();
        repinned.pin = Pin::new(
            *approved.pin.collection(),
            header,
            *approved.pin.inputs(),
        )?;
        let rebound = encode(repinned.pin, model)?;
        repinned.proof = Sha256::digest(&rebound).into();
        assert!(
            refuses(
                &repinned,
                MappingEvidence {
                    claim: &repinned,
                    archive: &bytes,
                    proof: &rebound,
                    ..evidence
                }
            )
            .await
        );
    }
    Ok(())
}
