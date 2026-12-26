//! Source-level oracles for the finite signed relational fragment.

#![cfg(feature = "archive")]

use std::collections::BTreeSet;

use galadril_ontology::deduction::{Atom, Engine, Reference, Scope, verify};
use galadril_ontology::rules::Polarity::{Refute, Support};
use galadril_ontology::rules::{Error, Program};

const PATHS: &str = "
    domain Node = A | B | C;
    input Edge(Node, Node);
    output Reach(Node, Node);
    rule seed: Reach(?x, ?y) :- Edge(?x, ?y);
    rule step: Reach(?x, ?z) :- Reach(?x, ?y), Edge(?y, ?z);
";
type Test = Result<(), Box<dyn std::error::Error>>;

#[test]
fn signed_recursion_produces_a_replayable_grounding() -> Test {
    let source =
        format!("{PATHS}rule conflict: !Reach(A, ?z) :- !Edge(A, ?z);");
    let program = Program::compile(&source)?;
    assert_eq!(program.rules().len(), 9 + 27 + 3);
    assert_eq!(program.predicates().collect::<Vec<_>>(), ["Edge", "Reach"]);
    assert_eq!(
        program.signature("Edge"),
        Some(["Node".to_owned(), "Node".to_owned()].as_slice())
    );
    assert_eq!(program.is_input("Reach"), Some(false));
    let scope = Scope::new([1; 32], program.digest()?, 1)?;
    let left = program.atom("Edge", &["A", "B"], Support)?;
    let right = program.atom("Edge", &["B", "C"], Support)?;
    let contra = program.atom("Edge", &["A", "C"], Refute)?;
    let snapshot = program.snapshot(scope, &[left, right, contra])?;
    let model = verify(&snapshot, &Reference.derive(&snapshot)?)?;
    let positive = program.atom("Reach", &["A", "C"], Support)?;
    assert!(model.contains(positive));
    assert!(model.contains(program.atom("Reach", &["A", "C"], Refute)?));
    assert!(!model.contains(program.atom("Reach", &["C", "A"], Support)?));
    let witness = program
        .rules()
        .iter()
        .find(|r| r.head() == positive && model.supports().contains(&r.id()))
        .ok_or(Error::Fidelity)?;
    let origin = program.origin(witness.id()).ok_or(Error::Fidelity)?;
    assert_eq!(origin.rule(), "step");
    assert_eq!(origin.bindings().get("y").map(String::as_str), Some("B"));
    let revised = program.snapshot(
        Scope::new([1; 32], program.digest()?, 2)?,
        &[left, contra],
    )?;
    assert!(!model.revise(&revised)?.contains(positive));
    assert!(program.snapshot(scope, &[positive]).is_err());
    assert!(program.snapshot(scope, &[left, left]).is_err());
    assert!(program.snapshot(scope, &[Atom(u16::MAX)]).is_err());
    assert!(
        program
            .snapshot(Scope::new([1; 32], [2; 32], 1)?, &[])
            .is_err()
    );
    Ok(())
}

#[test]
fn every_three_node_graph_matches_independent_matrix_closure() -> Test {
    let program = Program::compile(PATHS)?;
    let nodes = ["A", "B", "C"];
    let mut edges = Vec::new();
    for x in nodes {
        for y in nodes {
            edges.push((x, y, program.atom("Edge", &[x, y], Support)?));
        }
    }
    let scope = Scope::new([1; 32], program.digest()?, 1)?;
    for mask in 0..512_u16 {
        let mut reachable = BTreeSet::new();
        let mut facts = Vec::new();
        for (index, &(x, y, atom)) in edges.iter().enumerate() {
            if mask & (1 << index) != 0 {
                reachable.insert((x, y));
                facts.push(atom);
            }
        }
        for k in nodes {
            for i in nodes {
                for j in nodes {
                    if reachable.contains(&(i, k)) &&
                        reachable.contains(&(k, j))
                    {
                        reachable.insert((i, j));
                    }
                }
            }
        }
        let snapshot = program.snapshot(scope, &facts)?;
        let model = verify(&snapshot, &Reference.derive(&snapshot)?)?;
        for (x, y, _) in &edges {
            assert_eq!(
                model.contains(program.atom("Reach", &[x, y], Support)?),
                reachable.contains(&(*x, *y))
            );
        }
    }
    Ok(())
}

#[test]
fn contracts_reject_unsafe_or_untyped_clauses_before_inference() -> Test {
    for suffix in [
        "rule bad: Reach(?x, ?z) :- Edge(?x, ?y);",
        "rule bad: Edge(?x, ?y) :- Reach(?x, ?y);",
        "rule bad: Reach(A, D) :- Edge(A, A);",
        "rule bad: Reach(A, B) :- Missing(A);",
        "rule bad: Reach(A, B) :- Edge(A);",
        "rule bad: Reach(A, B) :- Edge(A, B), Edge(A, B);",
        "rule bad: Reach(A, B) :- not Edge(A, B);",
        "rule bad: Reach(A, B) :- ;",
        "rule bad: Reach(A, f(B)) :- Edge(A,B);",
        "rule seed: Reach(A, A) :- Edge(A, A);",
        "domain Other=A|B;input P(Other);rule bad: Reach(?x, B) :- P(?x);",
        "domain Other=A|B;input P(Other);rule bad: Reach(?x, B) :- P(?x),Edge(?x,B);",
        "domain Other=A|A;",
        "input Edge(Node);",
        "input Foo(Unknown);",
        "input Foo();",
        "/* unclosed",
        "!",
    ] {
        assert!(
            Program::compile(&format!("{PATHS}{suffix}")).is_err(),
            "{suffix}"
        );
    }
    let program = Program::compile(PATHS)?;
    assert!(program.atom("Edge", &["A"], Support).is_err());
    assert!(program.atom("Edge", &["B", "D"], Refute).is_err());
    assert!(program.atom("Missing", &["A", "B"], Refute).is_err());
    Ok(())
}

#[test]
fn expansion_limits_precede_materialization() {
    for source in [
        "domain N=A|B|C|D;input E(N,N,N,N,N,N,N,N);output R(N);rule a:R(A):-E(A,A,A,A,A,A,A,A);",
        "domain N=A|B|C|D;input E(N);output R(N);rule a:R(?x):-E(?x),E(?y),E(?z),E(?i),E(?j),E(?k),E(?l);",
    ] {
        assert!(matches!(Program::compile(source), Err(Error::Limit)));
    }
    assert!(matches!(
        Program::compile(&" ".repeat(65537)),
        Err(Error::Limit)
    ));
}

#[test]
fn canonical_origin_and_tuple_order_survive_reordering() -> Test {
    let original = Program::compile(PATHS)?;
    let reordered = Program::compile(
        "
        // declarations may refer forward
        rule step: Reach(?x,?z) :- Edge(?y,?z), Reach(?x,?y);
        output Reach(Node,Node);
        rule seed: Reach(?x,?y) :- Edge(?x,?y);
        /* same domain */ domain Node=C|B|A;
        input Edge(Node,Node);",
    )?;
    let wire = original.canonical_bytes()?;
    assert_eq!(wire, reordered.canonical_bytes()?);
    assert_eq!(Program::from_bytes(&wire)?.source(), original.source());
    assert_eq!(
        Program::compile(&original.source())?.digest()?,
        original.digest()?
    );
    for (atom, tuple) in original.tuples() {
        let values = tuple
            .values()
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>();
        assert_eq!(
            original.atom(tuple.predicate(), &values, tuple.polarity())?,
            atom
        );
        assert_eq!(original.tuple(atom), Some(tuple));
    }
    for i in [0, 4, 8, wire.len() / 2, wire.len() - 1] {
        let mut damaged = wire.clone();
        let byte = damaged.get_mut(i).ok_or(Error::Fidelity)?;
        *byte ^= 1;
        assert!(original.verify_bytes(&damaged).is_err());
    }
    let mut extra = wire;
    extra.push(0);
    assert!(Program::from_bytes(&extra).is_err());
    let last = extra.last_mut().ok_or(Error::Fidelity)?;
    *last = 1;
    assert!(original.verify_bytes(&extra).is_err());
    Ok(())
}

#[test]
fn golden_program_rejects_truncation_and_forged_execution() -> Test {
    let golden = b"GOLD\x01\0\0\0\x36domain D=A;input E(D);output R(D);rule a:R(?x):-E(?x);\0\x04\0\x01\0\x01\x01\0\0\x01\0\x02\x01\0\0";
    let compiled = Program::from_bytes(golden)?;
    assert_eq!(compiled.canonical_bytes()?, golden);
    for length in 0..golden.len() {
        let prefix = golden.get(..length).ok_or(Error::Fidelity)?;
        assert!(Program::from_bytes(prefix).is_err());
    }
    for index in 63..golden.len() {
        let mut forgery = *golden;
        *forgery.get_mut(index).ok_or(Error::Fidelity)? ^= 1;
        assert!(Program::from_bytes(&forgery).is_err());
    }
    Ok(())
}

#[test]
fn constants_and_collapsed_conjunctions_keep_all_origins() -> Test {
    let program = Program::compile(
        "domain D=A|B;input E(D);output R(D);
        rule a:R(A):-E(A);
        rule b:R(?x):-E(?x), E(A);",
    )?;
    let fact = program.atom("E", &["A"], Support)?;
    let snapshot = program
        .snapshot(Scope::new([1; 32], program.digest()?, 1)?, &[fact])?;
    let model = verify(&snapshot, &Reference.derive(&snapshot)?)?;
    assert_eq!(model.supports().len(), 2);
    assert_eq!(program.rules().len(), 3);
    assert!(model.contains(program.atom("R", &["A"], Support)?));
    assert!(!model.contains(program.atom("R", &["B"], Support)?));
    Ok(())
}

#[test]
fn sparse_gold_requires_an_independent_pin_and_canonical_access_paths() -> Test
{
    use galadril_ontology::rules::SparseProgram;
    use sha2::{Digest, Sha256};
    let text = "domain N=A|B;input E(N,N);output R(N,N);rule s:R(?x,?y):-E(A,?x),!E(?x,?y);";
    let checked = SparseProgram::compile(text)?;
    let size = u32::try_from(text.len())?.to_be_bytes();
    let fixture = [
        b"GOLD\x02\0\0\0\x07".as_slice(),
        size.as_slice(),
        text.as_bytes(),
        &[0, 1, 2, 2, 1, 0, 2, 0, 1],
    ]
    .concat();
    let pin = |bytes: &[u8]| -> [u8; 32] { Sha256::digest(bytes).into() };
    assert_eq!(checked.canonical_bytes()?, fixture);
    assert_eq!(checked.digest()?, pin(&fixture));
    assert_eq!(SparseProgram::from_bytes(&fixture, pin(&fixture))?, checked);
    assert_eq!(
        SparseProgram::compile(&text.replace("A|B", "B|A"))?
            .canonical_bytes()?,
        fixture
    );
    assert!(SparseProgram::from_bytes(&fixture, [0; 32]).is_err());
    assert!(Program::from_bytes(&fixture).is_err());
    let old = Program::compile(text)?.canonical_bytes()?;
    assert!(SparseProgram::from_bytes(&old, pin(&old)).is_err());

    for (i, _) in fixture.iter().enumerate() {
        let prefix = fixture.get(..i).ok_or(Error::Fidelity)?;
        assert!(SparseProgram::from_bytes(prefix, pin(prefix)).is_err());
        let mut changed = fixture.clone();
        *changed.get_mut(i).ok_or(Error::Fidelity)? ^= 1;
        assert!(SparseProgram::from_bytes(&changed, pin(&fixture)).is_err());
        if !(13..13 + text.len()).contains(&i) {
            assert!(
                SparseProgram::from_bytes(&changed, pin(&changed)).is_err()
            );
        }
    }
    let mut reordered = fixture.clone();
    reordered
        .get_mut(13..13 + text.len())
        .ok_or(Error::Fidelity)?
        .copy_from_slice(text.replace("A|B", "B|A").as_bytes());
    assert!(SparseProgram::from_bytes(&reordered, pin(&reordered)).is_err());
    reordered
        .get_mut(13..13 + text.len())
        .ok_or(Error::Fidelity)?
        .copy_from_slice(
            text.replace(
                "input E(N,N);output R(N,N);",
                "output R(N,N);input E(N,N);",
            )
            .as_bytes(),
        );
    assert_eq!(
        SparseProgram::from_bytes(&reordered, pin(&reordered)),
        Err(Error::Fidelity)
    );
    let mut suffix = fixture;
    suffix.push(0);
    assert!(SparseProgram::from_bytes(&suffix, pin(&suffix)).is_err());
    Ok(())
}

#[test]
fn sparse_access_masks_bind_only_earlier_occurrences() -> Test {
    use galadril_ontology::rules::SparseProgram;
    use sha2::{Digest, Sha256};
    let text = "domain N=A|B|C|D|E|F|G|H|I|J|K|L|M|N|O|P;
        input E(N,N,N,N,N,N,N,N);
        output R(N,N);
        rule pair:R(?x,?y):-E(?x,?x,A,A,A,A,A,A),!E(?y,?y,A,A,A,A,A,?x);";
    let checked = SparseProgram::compile(text)?;
    let wire = checked.canonical_bytes()?;
    assert!(wire.ends_with(&[0, 1, 2, 8, 252, 0, 8, 124, 128]));
    assert_eq!(
        SparseProgram::from_bytes(&wire, checked.digest()?)?,
        checked
    );
    let flipped = SparseProgram::compile(&text.replace("!E", "E"))?;
    let changed = flipped.canonical_bytes()?;
    assert!(matches!(
        SparseProgram::from_bytes(&changed, checked.digest()?),
        Err(Error::Scope)
    ));
    assert_eq!(
        SparseProgram::from_bytes(&changed, flipped.digest()?)?,
        flipped
    );

    let canonical = text.lines().map(str::trim).collect::<String>();
    for (invalid, expected) in [
        (
            canonical.replace("output R", "input Q(X);output R"),
            Error::Unknown,
        ),
        (
            canonical.replace("pair:R(?x", "pair:R(?free"),
            Error::Unsafe,
        ),
        (
            canonical.replace("pair:R(?x,?y)", "pair:E(?x,?y,A,A,A,A,A,A)"),
            Error::Unsafe,
        ),
    ] {
        let mut bytes = b"GOLD\x02\0\0\0\x07".to_vec();
        bytes.extend_from_slice(&u32::try_from(invalid.len())?.to_be_bytes());
        bytes.extend_from_slice(invalid.as_bytes());
        bytes.extend_from_slice(&[0, 1, 2, 8, 252, 0, 8, 124, 128]);
        assert_eq!(
            SparseProgram::from_bytes(&bytes, Sha256::digest(&bytes).into()),
            Err(expected)
        );
    }
    for (offset, byte) in [(8, 15), (9, 255), (13, 255), (wire.len() - 1, 255)]
    {
        let mut bytes = wire.clone();
        *bytes.get_mut(offset).ok_or(Error::Fidelity)? = byte;
        assert!(
            SparseProgram::from_bytes(&bytes, Sha256::digest(&bytes).into())
                .is_err()
        );
    }
    Ok(())
}
