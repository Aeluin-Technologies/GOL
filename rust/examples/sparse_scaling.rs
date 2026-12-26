//! Paired cold compilation and complete inference with replay.
use std::hint::black_box;
use std::io::{self, Write};
use std::time::Instant;

use galadril_ontology::deduction::{Engine, Reference, Scope, verify};
use galadril_ontology::rules::{Error, Polarity, Program, SparseProgram};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;
type Sample = Option<(u128, u128)>;

#[derive(Clone, Copy, Debug)]
enum Shape {
    Path,
    Cycle,
}

struct Workload {
    source: String,
    edges: Vec<(String, String)>,
}

impl Workload {
    fn new(n: usize, shape: Shape) -> Self {
        let nodes = (0..n).map(|i| format!("N{i}")).collect::<Vec<_>>();
        let source = format!(
            "domain Node = {};
            input Edge(Node,Node);
            output Reach(Node,Node);
            rule seed: Reach(?x,?y) :- Edge(?x,?y);
            rule step: Reach(?x,?z) :- Reach(?x,?y), Edge(?y,?z);",
            nodes.join("|")
        );
        let edges = nodes
            .iter()
            .cloned()
            .zip(nodes.iter().cycle().skip(1).cloned())
            .take(if matches!(shape, Shape::Cycle) {
                n
            } else {
                n.saturating_sub(1)
            })
            .collect();
        Self { source, edges }
    }

    fn eager(&self) -> Result<Sample> {
        let start = Instant::now();
        let program = match Program::compile(black_box(&self.source)) {
            Err(Error::Limit) => return Ok(None),
            result => result?,
        };
        let build = start.elapsed().as_nanos();
        let start = Instant::now();
        let atoms = self
            .edges
            .iter()
            .map(|(x, y)| program.atom("Edge", &[x, y], Polarity::Support))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let scope = Scope::new([1; 32], program.digest()?, 1)?;
        let snapshot = program.snapshot(scope, &atoms)?;
        let proof = Reference.derive(&snapshot)?;
        drop(black_box(verify(&snapshot, &proof)?));
        drop((snapshot, proof, atoms));
        Ok(Some((build, start.elapsed().as_nanos())))
    }

    fn sparse(&self) -> Result<Sample> {
        let start = Instant::now();
        let program = SparseProgram::compile(black_box(&self.source))?;
        let build = start.elapsed().as_nanos();
        let start = Instant::now();
        let inputs = self
            .edges
            .iter()
            .map(|(x, y)| program.input("Edge", &[x, y], Polarity::Support))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        match program.audit(black_box(&inputs), &|| false) {
            Err(Error::Limit) => return Ok(None),
            result => result?,
        }
        drop(inputs);
        Ok(Some((build, start.elapsed().as_nanos())))
    }
}

fn main() -> Result {
    let mut out = io::BufWriter::new(io::stdout().lock());
    writeln!(
        out,
        "nodes,shape,repetition,first,engine,status,compile_ns,solve_ns"
    )?;
    for n in [4, 8, 12, 15, 16, 32, 64, 128] {
        for shape in [Shape::Path, Shape::Cycle] {
            let input = Workload::new(n, shape);
            for index in 0..26 {
                let (first, eager, sparse) = if index % 2 == 0 {
                    ("eager", input.eager()?, input.sparse()?)
                } else {
                    let sparse = input.sparse()?;
                    ("sparse", input.eager()?, sparse)
                };
                if eager.is_some() != (n <= 15) ||
                    (n <= 16 && sparse.is_none())
                {
                    return Err("Unexpected capacity boundary".into());
                }
                if index >= 2 {
                    let rep = index - 2;
                    for (engine, sample) in
                        [("eager", eager), ("sparse", sparse)]
                    {
                        write!(out, "{n},{shape:?},{rep},{first},{engine},")?;
                        if let Some((build, solve)) = sample {
                            writeln!(out, "ok,{build},{solve}")?;
                        } else {
                            writeln!(out, "limit,,")?;
                        }
                    }
                }
            }
        }
    }
    out.flush()?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_retains_capacity_refusals() -> Result {
        let small = Workload::new(4, Shape::Cycle);
        let large = Workload::new(16, Shape::Path);
        assert!(small.eager()?.is_some());
        assert!(small.sparse()?.is_some());
        assert!(large.eager()?.is_none());
        assert!(large.sparse()?.is_some());
        assert_eq!(small.edges.len(), 4);
        assert_eq!(large.edges.len(), 15);
        Ok(())
    }
}
