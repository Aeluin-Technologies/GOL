use super::super::{LOGICAL_BYTES, Polarity, SparseProgram, WORK};
use super::{Error, Meter, Postings};
#[test]
fn maintained_prefix_rejects_lost_coincident_posting() -> Result<(), Error> {
    let program = SparseProgram::compile(
        "domain N = A; input E(N,N); output R(N,N); rule pair: R(?x,?y) :- E(?x,?y), E(?y,?x);",
    )?;
    let fact = program.input("E", &["A", "A"], Polarity::Support)?;
    let model = program.solve(std::slice::from_ref(&fact), &|| false)?;
    let mut meter = Meter {
        remaining: WORK,
        bytes: LOGICAL_BYTES,
        cancelled: &|| false,
    };
    let mut graph = Postings::build(&program.schema, &model, &mut meter)?;
    graph.verify(&program.schema, &model, &mut meter)?;
    let positions = graph.reverse.first_mut().ok_or(Error::Fidelity)?;
    assert_eq!(positions.len(), 2);
    let (key, slot) = positions.pop().ok_or(Error::Fidelity)?;
    assert_eq!(slot, 1);
    assert_eq!(
        graph.verify(&program.schema, &model, &mut meter),
        Err(Error::Fidelity)
    );
    graph
        .reverse
        .first_mut()
        .ok_or(Error::Fidelity)?
        .push((key, 2));
    assert_eq!(
        graph.verify(&program.schema, &model, &mut meter),
        Err(Error::Fidelity)
    );
    Ok(())
}

#[test]
fn maintained_prefix_rejects_repeated_valid_slots_and_redirected_heads()
-> Result<(), Error> {
    let program = SparseProgram::compile(
        "domain N = A; input E(N,N); output R(N,N); rule pair: R(?x,?y) :- E(?x,?y), E(?y,?x);",
    )?;
    let fact = program.input("E", &["A", "A"], Polarity::Support)?;
    let model = program.solve(&[fact], &|| false)?;
    let mut meter = Meter {
        remaining: WORK,
        bytes: LOGICAL_BYTES,
        cancelled: &|| false,
    };
    let mut graph = Postings::build(&program.schema, &model, &mut meter)?;
    let old = graph
        .reverse
        .first_mut()
        .ok_or(Error::Fidelity)?
        .pop()
        .ok_or(Error::Fidelity)?;
    graph
        .reverse
        .first_mut()
        .ok_or(Error::Fidelity)?
        .push((0, 0));
    assert_eq!(
        graph.verify(&program.schema, &model, &mut meter),
        Err(Error::Fidelity)
    );
    *graph
        .reverse
        .first_mut()
        .and_then(|v| v.last_mut())
        .ok_or(Error::Fidelity)? = old;
    graph.verify(&program.schema, &model, &mut meter)?;
    graph.targets.first_mut().ok_or(Error::Fidelity)?.head = 0;
    assert_eq!(
        graph.verify(&program.schema, &model, &mut meter),
        Err(Error::Fidelity)
    );
    graph.incoming.reverse();
    assert_eq!(
        graph.verify(&program.schema, &model, &mut meter),
        Err(Error::Fidelity)
    );
    graph.incoming.clear();
    assert_eq!(
        graph.verify(&program.schema, &model, &mut meter),
        Err(Error::Fidelity)
    );
    Ok(())
}
