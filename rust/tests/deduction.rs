//! Differential and adversarial tests of the finite ground profile.

use std::collections::BTreeSet;

use galadril_ontology::deduction::{
    Atom, Certificate, Engine, Error, Reference, Rule, RuleId, Scope,
    Snapshot, verify,
};

const A: Atom = Atom(0);
const B: Atom = Atom(1);
const C: Atom = Atom(2);
const D: Atom = Atom(3);
const FIRST: RuleId = RuleId(1);
const SECOND: RuleId = RuleId(2);

fn scope(revision: u64) -> Result<Scope, Error> {
    Scope::new([1; 32], [2; 32], revision)
}

fn cycle() -> Result<[Rule; 2], Error> {
    Ok([Rule::new(FIRST, &[A], B)?, Rule::new(SECOND, &[B], A)?])
}

#[test]
fn independent_checker_rejects_cycles_gaps_repeats_and_foreign_edges()
-> Result<(), Error> {
    let source = scope(1)?;
    let cyclic = Snapshot::new(source, &[], &cycle()?)?;
    let forged = Certificate::new(source, &[FIRST, SECOND])?;
    assert!(verify(&cyclic, &forged).is_err());
    let seeded = Snapshot::new(source, &[A], &cycle()?)?;
    for steps in [
        &[][..],
        &[SECOND],
        &[RuleId(42)],
        &[FIRST, FIRST],
        &[FIRST, SECOND],
    ] {
        assert!(verify(&seeded, &Certificate::new(source, steps)?).is_err());
    }
    let one = Certificate::new(source, &[FIRST])?;
    let model = verify(&seeded, &one)?;
    assert_eq!(model.atoms(), &BTreeSet::from([A, B]));
    assert_eq!(model.supports(), &BTreeSet::from([FIRST, SECOND]));
    assert_eq!(model.certificate(), &one);
    assert_eq!(one.steps(), &[FIRST]);
    assert_eq!(one.scope(), source);
    assert_eq!(source.tenant(), &[1; 32]);
    assert_eq!(source.program(), &[2; 32]);
    assert_eq!(source.revision(), 1);
    Ok(())
}

#[test]
fn alternatives_have_the_same_conclusions_and_all_supports()
-> Result<(), Error> {
    let source = scope(1)?;
    let program = [Rule::new(FIRST, &[A, B], D)?, Rule::new(SECOND, &[C], D)?];
    let input = Snapshot::new(source, &[A, B, C], &program)?;
    let engine: &dyn Engine = &Reference;
    let original = verify(&input, &engine.derive(&input)?)?;
    for edge in [FIRST, SECOND] {
        let alternative = verify(&input, &Certificate::new(source, &[edge])?)?;
        assert_eq!(alternative.atoms(), original.atoms());
        assert_eq!(alternative.supports(), &BTreeSet::from([FIRST, SECOND]));
    }
    let corrected = Snapshot::new(scope(2)?, &[A, C], &program)?;
    let next = original.revise(&corrected)?;
    assert_eq!(next.supports(), &BTreeSet::from([SECOND]));
    assert!(next.contains(D));
    assert!(!next.contains(B));
    assert!(original.contains(B));
    let lost = next.revise(&Snapshot::new(scope(3)?, &[A], &program)?)?;
    assert!(!lost.contains(D));
    assert!(lost.supports().is_empty());
    Ok(())
}

#[test]
fn revision_boundaries_are_atomic_and_never_wrap() -> Result<(), Error> {
    let source = Snapshot::new(scope(7)?, &[A], &cycle()?)?;
    let cert = Reference.derive(&source)?;
    let model = verify(&source, &cert)?;
    for invalid in [
        Scope::new([3; 32], [2; 32], 8)?,
        Scope::new([1; 32], [3; 32], 8)?,
        scope(6)?,
        scope(9)?,
    ] {
        let next = Snapshot::new(invalid, &[A], &cycle()?)?;
        assert!(model.revise(&next).is_err());
        assert!(verify(&next, &cert).is_err());
    }
    for foreign in [
        Scope::new([3; 32], [2; 32], 7)?,
        Scope::new([1; 32], [3; 32], 7)?,
    ] {
        assert!(
            verify(&Snapshot::new(foreign, &[A], &cycle()?)?, &cert).is_err()
        );
    }
    assert!(model.revise(&source).is_err());
    assert!(model.revise(&Snapshot::new(scope(8)?, &[B], &[])?).is_err());
    let end = Snapshot::new(scope(u64::MAX)?, &[B], &cycle()?)?;
    assert!(
        verify(&end, &Reference.derive(&end)?)?
            .revise(&source)
            .is_err()
    );
    assert_eq!(model.scope(), scope(7)?);
    assert_eq!(model.atoms(), &BTreeSet::from([A, B]));
    Ok(())
}

#[test]
fn profile_limits_are_checked_before_deduplication() -> Result<(), Error> {
    assert!(scope(0).is_err());
    assert!(Scope::new([0; 32], [1; 32], 1).is_err());
    assert!(Scope::new([1; 32], [0; 32], 1).is_err());
    let source = scope(1)?;
    assert!(Rule::new(FIRST, &[], A).is_err());
    assert!(Rule::new(FIRST, &[A, A], B).is_err());
    assert!(Snapshot::new(source, &[A, A], &[]).is_err());
    assert!(
        Snapshot::new(
            source,
            &[],
            &[Rule::new(FIRST, &[A], B)?, Rule::new(FIRST, &[B], C)?,]
        )
        .is_err()
    );
    let atoms: Vec<_> = (0..4097).map(Atom).collect();
    let rules = (0..4097)
        .map(|index| Rule::new(RuleId(index), &[Atom(index)], Atom(index + 1)))
        .collect::<Result<Vec<_>, _>>()?;
    assert!(Rule::new(FIRST, &atoms, B).is_err());
    Rule::new(FIRST, atoms.get(..32).ok_or(Error::Limit)?, B)?;
    assert!(Snapshot::new(source, &atoms, &[]).is_err());
    assert!(Snapshot::new(source, &[], &rules).is_err());
    assert!(Certificate::new(source, &vec![FIRST; 4097]).is_err());
    let chain =
        Snapshot::new(source, &[A], rules.get(..4096).ok_or(Error::Limit)?)?;
    let trace = Reference.derive(&chain)?;
    assert_eq!(trace.steps().len(), 4096);
    let complete = verify(&chain, &trace)?;
    assert!(complete.contains(Atom(4096)));
    let deleted =
        Snapshot::new(scope(2)?, &[], rules.get(..4096).ok_or(Error::Limit)?)?;
    assert!(complete.revise(&deleted)?.atoms().is_empty());
    Ok(())
}

fn mask_facts(mask: u8) -> Vec<Atom> {
    [A, B, C]
        .into_iter()
        .filter(|a| mask & (1 << a.0) != 0)
        .collect()
}

// Intersect all satisfying interpretations independently of derivation order.
fn oracle(input: &Snapshot) -> BTreeSet<Atom> {
    let mut least = BTreeSet::from([A, B, C]);
    for mask in 0..8 {
        let model: BTreeSet<_> = mask_facts(mask).into_iter().collect();
        if input.facts().is_subset(&model) &&
            input.rules().values().all(|rule| {
                !rule.body().is_subset(&model) || model.contains(&rule.head())
            })
        {
            least.retain(|a| model.contains(a));
        }
    }
    least
}

#[test]
fn all_edits_on_small_recursive_programs_match_model_intersection()
-> Result<(), Error> {
    let rules = [
        Rule::new(FIRST, &[A], B)?,
        Rule::new(SECOND, &[B], A)?,
        Rule::new(RuleId(3), &[A, B], C)?,
        Rule::new(RuleId(4), &[C], A)?,
        Rule::new(RuleId(5), &[C], B)?,
        Rule::new(RuleId(6), &[B], C)?,
    ];
    for program in 0_u8..64 {
        let selected: Vec<_> = rules
            .iter()
            .enumerate()
            .filter(|(index, _)| program & (1 << index) != 0)
            .map(|(_, rule)| rule.clone())
            .collect();
        for old in 0..8 {
            let initial =
                Snapshot::new(scope(1)?, &mask_facts(old), &selected)?;
            let previous = verify(&initial, &Reference.derive(&initial)?)?;
            assert_eq!(previous.atoms(), &oracle(&initial));
            for new in 0..8 {
                let input =
                    Snapshot::new(scope(2)?, &mask_facts(new), &selected)?;
                let updated = previous.revise(&input)?;
                let fresh = verify(&input, &Reference.derive(&input)?)?;
                assert_eq!(updated.atoms(), &oracle(&input));
                assert_eq!(updated.atoms(), fresh.atoms());
                assert_eq!(updated.supports(), fresh.supports());
                assert_eq!(updated.scope(), input.scope());
                verify(&input, updated.certificate())?;
            }
        }
    }
    Ok(())
}
