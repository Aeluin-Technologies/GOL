//! Static update diagnostic. Timings cover whole histories, never isolated
//! deltas. Count metered work using cancellation polls on synthetic data.
//! The private generator counter stays in maintained_prefix tests.

//! Each mode includes compilation (once per history or once per cut),
//! audit, replay, and destruction. The fresh mode runs in the same process.
//! Fixture creation and cold input projection are outside the timer.
//! Retained history pays for occurrence reconciliation and one cumulative
//! meter. Rebuilds receive a separate budget per cut. These single samples
//! do not establish speedups or production capacity.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};
use std::time::Instant;

use galadril_ontology::rules::Polarity::Support;
use galadril_ontology::rules::{Error, SparseProgram, Tuple};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;
type Batch = Vec<(u64, Option<Tuple>)>;

#[derive(Debug, Clone, Copy)]
enum Engine {
    FreshProgram,
    Rebuild,
    Retained,
}

const ENGINES: [Engine; 3] =
    [Engine::FreshProgram, Engine::Rebuild, Engine::Retained];

struct Case {
    source: String,
    batches: Vec<Batch>,
    cuts: Vec<Vec<Tuple>>,
}

struct Sample {
    work: usize,
    elapsed_ns: u128,
    refused: bool,
}

impl Case {
    fn new(source: String, batches: Vec<Batch>) -> Result<Self> {
        let mut active = BTreeMap::new();
        let mut seen = BTreeSet::new();
        let mut cuts = Vec::new();
        for batch in &batches {
            for (id, event) in batch {
                match event {
                    Some(row) if seen.insert(*id) => {
                        active.insert(*id, row);
                    },
                    None if active.remove(id).is_some() => {},
                    _ => return Err(Error::Input.into()),
                }
            }
            let rows = active.values().copied().collect::<BTreeSet<_>>();
            cuts.push(rows.into_iter().cloned().collect());
        }
        Ok(Self {
            source,
            batches,
            cuts,
        })
    }

    fn audit(
        &self,
        engine: Engine,
        poll: &dyn Fn() -> bool,
    ) -> std::result::Result<(), Error> {
        match engine {
            Engine::FreshProgram => {
                for facts in &self.cuts {
                    SparseProgram::compile(&self.source)?
                        .audit(facts, poll)?;
                }
            },
            Engine::Rebuild => {
                let program = SparseProgram::compile(&self.source)?;
                for facts in &self.cuts {
                    program.audit(facts, poll)?;
                }
            },
            Engine::Retained => {
                let program = SparseProgram::compile(&self.source)?;
                let batches =
                    self.batches.iter().map(Vec::as_slice).collect::<Vec<_>>();
                program.audit_history(&batches, poll)?;
            },
        }
        Ok(())
    }

    fn run(&self, engine: Engine) -> Result<Sample> {
        let calls = Cell::new(0usize);
        let poll = || {
            calls.set(calls.get().saturating_add(1));
            false
        };
        let start = Instant::now();
        let result = self.audit(engine, &poll);
        let elapsed_ns = start.elapsed().as_nanos();
        let refused = match result {
            Ok(()) => false,
            Err(Error::Limit) => true,
            Err(error) => return Err(error.into()),
        };
        Ok(Sample {
            work: calls.get(),
            elapsed_ns,
            refused,
        })
    }
}

fn edits() -> Result<Case> {
    let nodes = (0..16).map(|i| format!("N{i}")).collect::<Vec<_>>();
    let source = format!(
        "domain N = {};
        input Edge(N,N); input X(N); input Y(N);
        output Reach(N,N); output P(N); output Q(N); output Pair(N);
        rule seed: Reach(?x,?y) :- Edge(?x,?y);
        rule step: Reach(?x,?z) :- Reach(?x,?y), Edge(?y,?z);
        rule x: P(?x) :- X(?x);
        rule y: P(?x) :- Y(?x);
        rule cycle: P(?x) :- Q(?x);
        rule next: Q(?x) :- P(?x);
        rule pair: Pair(?x) :- X(?x), Y(?x);",
        nodes.join("|")
    );
    let program = SparseProgram::compile(&source)?;
    let mut base = Vec::new();
    for (i, (x, y)) in nodes.iter().zip(nodes.iter().skip(1)).enumerate() {
        base.push((
            u64::try_from(i)?,
            Some(program.input("Edge", &[x, y], Support)?),
        ));
    }
    let x = program.input("X", &["N0"], Support)?;
    let y = program.input("Y", &["N0"], Support)?;
    base.extend([(15, Some(x.clone())), (16, Some(y.clone()))]);
    let shortcut = program.input("Edge", &["N0", "N8"], Support)?;
    Case::new(
        source,
        vec![
            base,
            vec![(15, None)],
            vec![(16, None)],
            vec![(17, Some(shortcut))],
            vec![(17, None)],
            vec![(18, Some(x.clone())), (19, Some(y))],
            vec![(18, None), (20, Some(x))],
        ],
    )
}

fn failed_join() -> Result<Case> {
    let keys = (0..64).map(|i| format!("N{i}")).collect::<Vec<_>>();
    let source = format!(
        "domain N = {};
        input A(N,N); input B(N,N); input C(N,N); output R(N);
        rule miss: R(?x) :- A(?x,?y), B(?z,?w), C(?x,?z);",
        keys.join("|")
    );
    let program = SparseProgram::compile(&source)?;
    let mut base = Vec::new();
    for name in ["A", "B"] {
        for x in &keys {
            for y in keys.iter().take(32) {
                let id = u64::try_from(base.len())?;
                base.push((id, Some(program.input(name, &[x, y], Support)?)));
            }
        }
    }
    Case::new(source, vec![base])
}

fn main() -> Result {
    let mut out = io::BufWriter::new(io::stdout().lock());
    writeln!(out, "case,engine,batches,status,meter_polls,history_ns")?;
    for (name, case, expect_limit) in [
        ("edits", edits()?, false),
        ("failed_join", failed_join()?, true),
    ] {
        for engine in ENGINES {
            let sample = case.run(engine)?;
            let status = if sample.refused { "limit" } else { "ok" };
            writeln!(
                out,
                "{name},{engine:?},{},{status},{},{}",
                case.batches.len(),
                sample.work,
                sample.elapsed_ns
            )?;
            if sample.refused != expect_limit ||
                (expect_limit && sample.work != 4_000_000)
            {
                return Err("Unexpected static audit outcome".into());
            }
        }
    }
    out.flush()?;
    Ok(())
}

#[test]
fn same_history_and_zero_output_controls() -> Result {
    let path = edits()?;
    assert_eq!(
        path.cuts.iter().map(Vec::len).collect::<Vec<_>>(),
        [17, 16, 15, 16, 15, 17, 17]
    );
    for engine in ENGINES {
        let sample = path.run(engine)?;
        assert!(!sample.refused);
        assert!(sample.work > 0);
    }
    let empty = failed_join()?;
    assert_eq!(empty.cuts.iter().map(Vec::len).collect::<Vec<_>>(), [4096]);
    for engine in ENGINES {
        let sample = empty.run(engine)?;
        assert!(sample.refused);
        assert_eq!(sample.work, 4_000_000);
    }
    Ok(())
}
