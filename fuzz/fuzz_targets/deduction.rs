#![no_main]

use galadril_ontology::deduction::{
    Atom, Certificate, Engine, Error, Reference, Rule, RuleId, Scope,
    Snapshot, verify,
};
use libfuzzer_sys::fuzz_target;

fn facts(mask: u8) -> Vec<Atom> {
    (0..8)
        .filter(|n| mask & (1u8 << n) != 0)
        .map(Atom)
        .collect()
}

fn compare(data: &[u8]) -> Result<(), Error> {
    let [old, new, rest @ ..] = data else {
        return Ok(());
    };
    let mut rules = Vec::new();
    let mut steps = Vec::new();
    for (index, chunk) in (0u16..).zip(rest.chunks_exact(3).take(64)) {
        if let [mask, head, step] = chunk {
            rules.push(Rule::new(
                RuleId(index),
                &facts(mask | 1u8 << (head % 8)),
                Atom(u16::from((head / 8) % 8)),
            )?);
            steps.push(RuleId(u16::from(*step)));
        }
    }
    let snapshot = |n, bits| {
        Snapshot::new(Scope::new([1; 32], [2; 32], n)?, &facts(bits), &rules)
    };
    let initial = snapshot(1, *old)?;
    let next = snapshot(2, *new)?;
    let prior = verify(&initial, &Reference.derive(&initial)?)?;
    let edited = prior.revise(&next)?;
    let fresh = verify(&next, &Reference.derive(&next)?)?;
    use galadril_ontology::certification::{self, Pin};
    let pin = Pin::new([2; 32], [3; 32], [4; 32])?;
    let encoded = certification::encode(pin, &edited)?;
    assert_eq!(encoded, certification::encode(pin, &fresh)?);
    let replayed = certification::verify(pin, &next, &encoded)?;
    assert_eq!(replayed.supports(), fresh.supports());
    let mut altered = encoded;
    if let Some(byte) = altered.get_mut(usize::from(*old)) {
        *byte ^= 1;
        assert!(certification::verify(pin, &next, &altered).is_err());
    }
    assert_eq!(edited.atoms(), fresh.atoms());
    assert_eq!(edited.supports(), fresh.supports());
    if let Ok(other) = verify(&next, &Certificate::new(next.scope(), &steps)?)
    {
        assert_eq!(fresh.atoms(), other.atoms());
    }
    Ok(())
}

fuzz_target!(|data: &[u8]| {
    assert!(compare(data).is_ok());
});
