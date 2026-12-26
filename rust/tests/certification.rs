//! Exercise canonical certificates independently of the proposing engine.
#![cfg(feature = "archive")]

use std::cell::Cell;

use galadril_ontology::Classification;
use galadril_ontology::authorization::{Clearance, Computation, Flow};
use galadril_ontology::certification::{Guard, Pin, encode, verify};
use galadril_ontology::connection::{Connection, Stage};
use galadril_ontology::deduction::{
    self, Atom, Certificate, Engine, Error, Reference, Rule, RuleId, Scope,
    Snapshot,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn pin() -> Result<Pin, Error> {
    Pin::new([3; 32], [4; 32], [5; 32])
}

fn scope(revision: u64) -> Result<Scope, Error> {
    Scope::new([1; 32], [2; 32], revision)
}

fn prove(snapshot: &Snapshot) -> Result<Vec<u8>, Error> {
    encode(
        pin()?,
        &deduction::verify(snapshot, &Reference.derive(snapshot)?)?,
    )
}

#[test]
fn empty_database_has_a_frozen_versioned_commitment() -> TestResult {
    let source = Snapshot::new(scope(1)?, &[], &[])?;
    let mut expected = b"GOLE\x01".to_vec();
    expected.extend_from_slice(&[
        170, 101, 55, 246, 143, 251, 148, 119, 43, 24, 132, 239, 56, 133, 182,
        7, 211, 51, 25, 139, 174, 63, 121, 27, 18, 239, 140, 104, 80, 206, 85,
        187,
    ]);
    let mut rule_program = b"GOLD\x01".to_vec();
    rule_program.extend_from_slice(&pin()?.commitment(&source));
    assert!(verify(pin()?, &source, &rule_program).is_err());
    assert_eq!(prove(&source)?, expected);
    assert!(verify(pin()?, &source, &expected)?.atoms().is_empty());
    assert!(Pin::new([0; 32], [1; 32], [2; 32]).is_err());
    assert!(Pin::new([1; 32], [0; 32], [2; 32]).is_err());
    assert!(Pin::new([1; 32], [2; 32], [0; 32]).is_err());
    Ok(())
}

fn edges() -> Result<[Rule; 6], Error> {
    Ok([
        Rule::new(RuleId(1), &[Atom(1)], Atom(3))?,
        Rule::new(RuleId(2), &[Atom(3)], Atom(4))?,
        Rule::new(RuleId(3), &[Atom(4)], Atom(3))?,
        Rule::new(RuleId(4), &[Atom(2)], Atom(4))?,
        Rule::new(RuleId(5), &[Atom(1)], Atom(4))?,
        Rule::new(RuleId(6), &[Atom(3), Atom(4)], Atom(5))?,
    ])
}

#[test]
fn shortest_grounds_then_least_rule_preserve_all_alternatives() -> TestResult {
    let source = Snapshot::new(scope(1)?, &[Atom(1), Atom(2)], &edges()?)?;
    let bytes = prove(&source)?;
    let model = verify(pin()?, &source, &bytes)?;
    assert_eq!(model.supports().len(), 6);
    assert_eq!(bytes.get(37..), Some(&[0, 1, 0, 4, 0, 6][..]));
    for ids in [[1, 2, 6], [1, 5, 6], [4, 1, 6], [4, 3, 6]] {
        let alternative = Certificate::new(source.scope(), &ids.map(RuleId))?;
        let checked = deduction::verify(&source, &alternative)?;
        assert_eq!(encode(pin()?, &checked)?, bytes);
        let mut forged = bytes.clone();
        forged.truncate(37);
        for id in ids {
            forged.extend_from_slice(&id.to_be_bytes());
        }
        assert!(verify(pin()?, &source, &forged).is_err());
    }
    Ok(())
}

#[test]
fn every_input_even_a_disabled_clause_is_bound() -> TestResult {
    let rules = edges()?;
    let source = Snapshot::new(scope(1)?, &[Atom(1)], &rules)?;
    let bytes = prove(&source)?;
    for binding in [
        Pin::new([6; 32], [4; 32], [5; 32])?,
        Pin::new([3; 32], [6; 32], [5; 32])?,
        Pin::new([3; 32], [4; 32], [6; 32])?,
    ] {
        assert!(verify(binding, &source, &bytes).is_err());
    }
    for other in [
        scope(2)?,
        Scope::new([6; 32], [2; 32], 1)?,
        Scope::new([1; 32], [6; 32], 1)?,
    ] {
        assert!(
            verify(pin()?, &Snapshot::new(other, &[Atom(1)], &rules)?, &bytes)
                .is_err()
        );
    }
    let more = Snapshot::new(scope(1)?, &[Atom(1), Atom(10)], &rules)?;
    assert!(verify(pin()?, &more, &bytes).is_err());
    let mut augmented = rules.to_vec();
    augmented.push(Rule::new(RuleId(7), &[Atom(10)], Atom(11))?);
    let disabled = Snapshot::new(scope(1)?, &[Atom(1)], &augmented)?;
    assert!(verify(pin()?, &disabled, &bytes).is_err());
    for end in 0..bytes.len() {
        let cut = bytes.get(..end).ok_or("invalid prefix")?;
        assert!(verify(pin()?, &source, cut).is_err());
    }
    for index in 0..bytes.len() {
        let mut changed = bytes.clone();
        *changed.get_mut(index).ok_or("invalid offset")? ^= 1;
        assert!(verify(pin()?, &source, &changed).is_err());
    }
    let mut padded = bytes.clone();
    padded.push(0);
    assert!(verify(pin()?, &source, &padded).is_err());
    padded.resize(37 + 2 * 4097, 0);
    assert!(verify(pin()?, &source, &padded).is_err());
    Ok(())
}

fn snapshot(revision: u64, mask: u8) -> Result<Snapshot, Error> {
    let facts: Vec<_> = (1..=5)
        .filter(|n| mask & (1u8 << (n - 1)) != 0)
        .map(Atom)
        .collect();
    Snapshot::new(scope(revision)?, &facts, &edges()?)
}

#[test]
fn incremental_and_fresh_certificates_match_after_every_edit() -> TestResult {
    for old in 0..32 {
        let previous = snapshot(1, old)?;
        let model = verify(pin()?, &previous, &prove(&previous)?)?;
        for next in 0..32 {
            let input = snapshot(2, next)?;
            let incremental = model.revise(&input)?;
            let bytes = encode(pin()?, &incremental)?;
            assert_eq!(bytes, prove(&input)?);
            let restored = verify(pin()?, &input, &bytes)?;
            assert_eq!(restored.atoms(), incremental.atoms());
            assert_eq!(restored.supports(), incremental.supports());
        }
    }
    Ok(())
}

fn context() -> Result<Computation, galadril_ontology::authorization::FlowError>
{
    Computation::from_inputs(
        Clearance::new(Classification::Restricted),
        Flow::new(Classification::Public),
    )
}

struct Probe(Cell<usize>);

impl Engine for Probe {
    fn derive(&self, source: &Snapshot) -> Result<Certificate, Error> {
        self.0.set(self.0.get() + 1);
        Reference.derive(source)
    }
}

#[test]
fn even_empty_replay_requires_two_fresh_decisions_and_no_write_down()
-> TestResult {
    let input = snapshot(1, 0)?;
    let low = Flow::new(Classification::Public);
    let high = Flow::new(Classification::Restricted);
    let channel = Connection {
        purpose: "Review".parse()?,
        destination: "Internal".parse()?,
    };
    let mut guard = Guard {
        pin: pin()?,
        snapshot: &input,
        partition: &low,
        program: &low,
        control: &high,
        sink: &low,
        connection: &channel,
    };
    let engine = Probe(Cell::new(0));
    let mut ctx = context()?;
    assert!(
        guard
            .evaluate(&mut ctx, &engine, |_, r| Some(r.commitment()))
            .is_err()
    );
    assert!(ctx.current_label().is_err());
    guard.sink = &high;
    assert!(
        guard
            .evaluate(&mut context()?, &engine, |_, _| None)
            .is_err()
    );
    assert_eq!(engine.0.get(), 0);
    let mut grants = Vec::new();
    let result = guard.evaluate(&mut context()?, &engine, |stage, r| {
        grants.push((stage, r.commitment()));
        Some(r.commitment())
    })?;
    assert_eq!(engine.0.get(), 1);
    assert!(
        matches!(grants.as_slice(),[(Stage::Read,a),(Stage::Release,b)] if a!=b)
    );
    assert!(result.model().atoms().is_empty());
    let restored =
        guard.recover(&mut context()?, result.bytes(), [7; 32], |_, r| {
            Some(r.commitment())
        })?;
    assert_eq!(restored.bytes(), result.bytes());
    let mut denied = context()?;
    assert!(
        guard
            .recover(&mut denied, result.bytes(), [7; 32], |stage, r| {
                (stage == Stage::Read).then(|| r.commitment())
            })
            .is_err()
    );
    assert!(denied.current_label().is_err());
    let mut corrupted = context()?;
    assert!(
        guard
            .recover(&mut corrupted, b"broken", [7; 32], |_, r| Some(
                r.commitment()
            ))
            .is_err()
    );
    assert!(corrupted.current_label().is_err());
    Ok(())
}

#[test]
fn retained_context_and_authority_survive_retraction() -> TestResult {
    let initial = snapshot(1, 1)?;
    let revised = snapshot(2, 0)?;
    let low = Flow::new(Classification::Public);
    let high = Flow::new(Classification::Restricted);
    let channel = Connection {
        purpose: "Review".parse()?,
        destination: "Internal".parse()?,
    };
    let mut guard = Guard {
        pin: pin()?,
        snapshot: &initial,
        partition: &high,
        program: &low,
        control: &low,
        sink: &high,
        connection: &channel,
    };
    let first = guard
        .evaluate(&mut context()?, &Reference, |_, r| Some(r.commitment()))?;
    assert!(first.model().contains(Atom(5)));
    guard.snapshot = &revised;
    guard.partition = &low;
    guard.sink = &low;
    assert!(
        guard
            .revise(&mut context()?, &first, |_, r| Some(r.commitment()))
            .is_err()
    );
    guard.sink = &high;
    let mut denied = context()?;
    assert!(
        guard
            .revise(&mut denied, &first, |stage, r| (stage == Stage::Read)
                .then(|| r.commitment()))
            .is_err()
    );
    assert!(denied.current_label().is_err());
    let mut ctx = context()?;
    let second = guard.revise(&mut ctx, &first, |_, r| {
        assert_eq!(r.previous(), Some(first.history()));
        Some(r.commitment())
    })?;
    assert_eq!(ctx.current_label()?, &high);
    assert!(second.model().atoms().is_empty());
    assert_eq!(second.bytes(), prove(&revised)?);
    for changed in [
        Pin::new([9; 32], [4; 32], [5; 32])?,
        Pin::new([3; 32], [9; 32], [5; 32])?,
    ] {
        guard.pin = changed;
        assert!(
            guard
                .revise(&mut context()?, &first, |_, r| Some(r.commitment()))
                .is_err()
        );
    }
    Ok(())
}

#[tokio::test]
async fn release_cancellation_poison_and_live_recheck() -> TestResult {
    let input = snapshot(1, 1)?;
    let next = snapshot(2, 2)?;
    let low = Flow::new(Classification::Public);
    let channel = Connection {
        purpose: "Review".parse()?,
        destination: "Internal".parse()?,
    };
    let mut guard = Guard {
        pin: pin()?,
        snapshot: &input,
        partition: &low,
        program: &low,
        control: &low,
        sink: &low,
        connection: &channel,
    };
    let mut ctx = context()?;
    {
        let pending = guard.evaluate_async(
            &mut ctx,
            &Reference,
            |stage, r| async move {
                if stage == Stage::Release {
                    std::future::pending::<()>().await;
                }
                Some(r.commitment())
            },
        );
        fn assert_send<T: Send>(_: &T) {}
        assert_send(&pending);
        tokio::pin!(pending);
        std::future::poll_fn(|cx| {
            assert!(pending.as_mut().poll(cx).is_pending());
            std::task::Poll::Ready(())
        })
        .await;
    }
    assert!(ctx.current_label().is_err());
    let first = guard
        .evaluate_async(&mut context()?, &Reference, |_, r| async move {
            Some(r.commitment())
        })
        .await?;
    let restored = guard
        .recover_async(
            &mut context()?,
            first.bytes(),
            [7; 32],
            |_, r| async move {
                assert_eq!(r.previous(), Some([7; 32]));
                Some(r.commitment())
            },
        )
        .await?;
    guard.snapshot = &next;
    let mut denied = context()?;
    assert!(
        guard
            .revise_async(&mut denied, &restored, |stage, r| async move {
                tokio::task::yield_now().await;
                (stage == Stage::Read).then(|| r.commitment())
            })
            .await
            .is_err()
    );
    assert!(denied.current_label().is_err());
    Ok(())
}

#[test]
fn full_depth_chain_fits_the_exact_envelope_limit() -> TestResult {
    let rules = (0..4096)
        .map(|id| Rule::new(RuleId(id), &[Atom(id)], Atom(id + 1)))
        .collect::<Result<Vec<_>, _>>()?;
    let db = Snapshot::new(scope(1)?, &[Atom(0)], &rules)?;
    let bytes = prove(&db)?;
    assert_eq!(bytes.len(), galadril_ontology::certification::MAX_BYTES);
    assert!(verify(pin()?, &db, &bytes)?.contains(Atom(4096)));
    Ok(())
}

#[test]
fn previous_sink_and_read_authorization_cannot_be_reused() -> TestResult {
    let input = snapshot(1, 1)?;
    let next = snapshot(2, 0)?;
    let low = Flow::new(Classification::Public);
    let high = Flow::new(Classification::Restricted);
    let channel = Connection {
        purpose: "Review".parse()?,
        destination: "Internal".parse()?,
    };
    let mut guard = Guard {
        pin: pin()?,
        snapshot: &input,
        partition: &low,
        program: &low,
        control: &low,
        sink: &high,
        connection: &channel,
    };
    let mut once = None;
    let mut ctx = context()?;
    assert!(
        guard
            .evaluate(&mut ctx, &Reference, |_, r| Some(
                *once.get_or_insert_with(|| r.commitment())
            ))
            .is_err()
    );
    assert!(ctx.current_label().is_err());
    let first = guard
        .evaluate(&mut context()?, &Reference, |_, r| Some(r.commitment()))?;
    assert_eq!(first.flow(), &high);
    guard.sink = &low;
    guard.snapshot = &next;
    assert!(
        guard
            .revise(&mut context()?, &first, |_, r| Some(r.commitment()))
            .is_err()
    );
    Ok(())
}

#[test]
fn same_logical_proof_retains_distinct_physical_custody() -> TestResult {
    let source = snapshot(1, 1)?;
    let next = snapshot(2, 0)?;
    let bytes = prove(&source)?;
    let low = Flow::new(Classification::Public);
    let channel = Connection {
        purpose: "Review".parse()?,
        destination: "Internal".parse()?,
    };
    let mut guard = Guard {
        pin: pin()?,
        snapshot: &source,
        partition: &low,
        program: &low,
        control: &low,
        sink: &low,
        connection: &channel,
    };
    let mut first_grants = Vec::new();
    let first = guard.recover(
        &mut context()?,
        &bytes,
        [8; 32],
        |stage, request| {
            assert_eq!(request.previous(), Some([8; 32]));
            first_grants.push((stage, request.commitment()));
            Some(request.commitment())
        },
    )?;
    let mut second_grants = Vec::new();
    let second = guard.recover(
        &mut context()?,
        &bytes,
        [9; 32],
        |stage, request| {
            assert_eq!(request.previous(), Some([9; 32]));
            second_grants.push((stage, request.commitment()));
            Some(request.commitment())
        },
    )?;
    assert_eq!(first.bytes(), second.bytes());
    assert_eq!(first.flow(), second.flow());
    assert_ne!(first.history(), second.history());
    assert!(matches!(
        first_grants.as_slice(),
        [(Stage::Read, _), (Stage::Release, _)]
    ));
    assert!(matches!(
        second_grants.as_slice(),
        [(Stage::Read, _), (Stage::Release, _)]
    ));
    for (first_grant, second_grant) in first_grants.iter().zip(&second_grants)
    {
        assert_ne!(first_grant, second_grant);
    }
    for stale_stage in [Stage::Read, Stage::Release] {
        let mut ctx = context()?;
        assert!(
            guard
                .recover(&mut ctx, &bytes, [9; 32], |stage, request| {
                    if stage == stale_stage {
                        first_grants
                            .iter()
                            .find(|(prior, _)| *prior == stage)
                            .map(|(_, digest)| *digest)
                    } else {
                        Some(request.commitment())
                    }
                })
                .is_err()
        );
        assert!(ctx.current_label().is_err());
    }
    let mut missing = context()?;
    assert!(
        guard
            .recover(&mut missing, &bytes, [0; 32], |_, r| Some(
                r.commitment()
            ))
            .is_err()
    );
    assert!(missing.current_label().is_err());
    guard.snapshot = &next;
    let a =
        guard.revise(&mut context()?, &first, |_, r| Some(r.commitment()))?;
    let b =
        guard.revise(&mut context()?, &second, |_, r| Some(r.commitment()))?;
    assert_eq!(a.bytes(), b.bytes());
    assert_ne!(a.history(), b.history());
    Ok(())
}
