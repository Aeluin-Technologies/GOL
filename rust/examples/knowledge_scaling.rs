//! Reproducible, single-threaded scaling measurements for the knowledge
//! kernel.

use std::collections::BTreeSet;
use std::hint::black_box;
use std::io::{self, Write};
use std::time::Instant;

use galadril_ontology::authorization::{Clearance, Computation, Flow};
use galadril_ontology::certification::{self, Pin};
use galadril_ontology::deduction::{
    self, Atom, Engine, Model, Reference, Scope, Snapshot,
};
use galadril_ontology::rules::{Polarity, Program};
use galadril_ontology::{Classification, QualifiedName};
use sha2::{Digest, Sha256};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

fn source(n: usize) -> String {
    let names = (0..n)
        .map(|i| format!("N{i}"))
        .collect::<Vec<_>>()
        .join(" | ");
    format!(
        "domain Node = {names};
        input Edge(Node, Node);
        output Reach(Node, Node);
        rule seed: Reach(?x, ?y) :- Edge(?x, ?y);
        rule step: Reach(?x, ?z) :- Reach(?x, ?y), Edge(?y, ?z);"
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    Chain,
    Cycle,
    Chord,
}

impl Shape {
    fn edge(self, n: usize, i: usize, j: usize) -> bool {
        j == i + 1 ||
            (self != Self::Chain && i + 1 == n && j == 0) ||
            (self == Self::Chord && i == 0 && j == 2)
    }
}

struct State {
    input: Snapshot,
    expected: BTreeSet<Atom>,
    supports: usize,
    pin: Pin,
}

impl State {
    fn new(
        program: &Program,
        n: usize,
        shape: Shape,
        revision: u64,
    ) -> Result<Self> {
        if !(4..=15).contains(&n) {
            return Err("unsupported graph size".into());
        }
        let mut edges = Vec::new();
        let mut expected = BTreeSet::new();
        let mut evidence = Sha256::new();
        for i in 0..n {
            for j in 0..n {
                let (start, end) = (format!("N{i}"), format!("N{j}"));
                let pair = [start.as_str(), end.as_str()];
                if shape.edge(n, i, j) {
                    let atom =
                        program.atom("Edge", &pair, Polarity::Support)?;
                    edges.push(atom);
                    expected.insert(atom);
                    evidence.update(atom.0.to_be_bytes());
                }
                if shape != Shape::Chain || i < j {
                    expected.insert(program.atom(
                        "Reach",
                        &pair,
                        Polarity::Support,
                    )?);
                }
            }
        }
        let supports = if shape == Shape::Chain {
            n * (n - 1) / 2
        } else {
            edges.len() * (n + 1)
        };
        let digest = program.digest()?;
        let pin = Pin::new([2; 32], digest, evidence.finalize().into())?;
        let input = program
            .snapshot(Scope::new([1; 32], digest, revision)?, &edges)?;
        Ok(Self {
            input,
            expected,
            supports,
            pin,
        })
    }

    fn check(&self, model: &Model) -> Result {
        if model.scope() != self.input.scope() ||
            model.atoms() != &self.expected ||
            model.supports().len() != self.supports
        {
            return Err("closure, revision or number of supports disagrees with oracle".into());
        }
        Ok(())
    }

    fn checked(&self) -> Result<Model> {
        let model =
            deduction::verify(&self.input, &Reference.derive(&self.input)?)?;
        self.check(&model)?;
        Ok(model)
    }
}

struct Observations {
    labels: Vec<Flow>,
    destination: QualifiedName,
    purpose: QualifiedName,
    ceiling: Clearance,
    expected: Flow,
}

impl Observations {
    fn new(count: usize) -> Result<Self> {
        let mut expected = Flow::new(Classification::Confidential);
        expected.destinations = Some(["report".parse()?].into());
        expected.purposes = Some(["review".parse()?].into());
        let mut labels = Vec::new();
        for i in 0..count {
            let mut label = Flow::new(if i.is_multiple_of(2) {
                Classification::Internal
            } else {
                Classification::Confidential
            });
            label.compartments.insert(format!("team{}", i % 8).parse()?);
            label.destinations = Some(
                ["report".parse()?, format!("archive{}", i % 2).parse()?]
                    .into(),
            );
            label.purposes = Some(
                ["review".parse()?, format!("audit{}", i % 2).parse()?].into(),
            );
            labels.push(label);
        }
        for i in 0..8 {
            expected.compartments.insert(format!("team{i}").parse()?);
        }
        let mut ceiling = Clearance::new(Classification::Restricted);
        ceiling.compartments = expected.compartments.clone();
        Ok(Self {
            labels,
            destination: "report".parse()?,
            purpose: "review".parse()?,
            ceiling,
            expected,
        })
    }

    fn propagate(&self) -> Result<Computation> {
        let mut context = Computation::from_inputs(
            self.ceiling.clone(),
            Flow::new(Classification::Public),
        )?;
        for label in &self.labels {
            context.observe(label)?;
        }
        context.check_write(
            &self.expected,
            &self.destination,
            &self.purpose,
        )?;
        Ok(context)
    }
}

fn timed<T, E>(
    action: impl FnOnce() -> std::result::Result<T, E>,
) -> std::result::Result<(T, u128), E> {
    let start = Instant::now();
    let value = black_box(action()?);
    Ok((value, start.elapsed().as_nanos()))
}

struct Transition {
    name: &'static str,
    previous: Model,
    next: State,
}

impl Transition {
    fn build(
        name: &'static str,
        program: &Program,
        n: usize,
        before: Shape,
        after: Shape,
    ) -> Result<Self> {
        let previous = State::new(program, n, before, 1)?.checked()?;
        let next = State::new(program, n, after, 2)?;
        Ok(Self {
            name,
            previous,
            next,
        })
    }

    fn measure(
        &self,
        trial: &Trial,
        pass: usize,
        out: &mut impl Write,
    ) -> Result {
        let input = &self.next.input;
        let pin = self.next.pin;
        let (compiled, compile) =
            timed(|| Program::compile(black_box(&trial.source)))?;
        if compiled.digest()? != *input.scope().program() {
            return Err("program identity mismatch".into());
        }

        let recalculate = || -> Result<_> {
            let (certificate, solve) =
                timed(|| Reference.derive(black_box(input)))?;
            let (model, check) =
                timed(|| deduction::verify(black_box(input), &certificate))?;
            Ok((model, solve, check))
        };
        let update = || timed(|| self.previous.revise(black_box(input)));
        let revise_first = pass.is_multiple_of(2);
        let ((incremental, revise), (full, solve, check)) = if revise_first {
            (update()?, recalculate()?)
        } else {
            let model = recalculate()?;
            (update()?, model)
        };

        let (wire, encode) =
            timed(|| certification::encode(pin, black_box(&full)))?;
        let (recovered, verify) =
            timed(|| certification::verify(pin, input, black_box(&wire)))?;
        let (context, ifc) = timed(|| black_box(&trial.labels).propagate())?;

        for model in [&full, &incremental, &recovered] {
            self.next.check(model)?;
            if model.supports() != full.supports() {
                return Err("support disagreement".into());
            }
        }
        if wire != certification::encode(pin, &incremental)? ||
            context.current_label()? != &trial.labels.expected
        {
            return Err(
                "noncanonical certificate or incorrect IFC floor".into()
            );
        }
        if pass >= 2 {
            writeln!(
                out,
                "{},{},{},{},{},{},{},{},{revise_first},{compile},{solve},{check},{},{revise},{encode},{verify},{ifc}",
                trial.n,
                input.rules().len(),
                self.name,
                input.facts().len(),
                full.atoms().len(),
                full.supports().len(),
                wire.len(),
                pass - 2,
                solve + check
            )?;
        }
        Ok(())
    }
}

struct Trial {
    n: usize,
    source: String,
    labels: Observations,
    edits: [Transition; 4],
}

impl Trial {
    fn new(n: usize) -> Result<Self> {
        use Shape::{Chain, Chord, Cycle};
        let source = source(n);
        let program = Program::compile(&source)?;
        let rules = program.rules().len();
        if rules != n * n * (n + 1) {
            return Err("unexpected grounding size".into());
        }
        let labels = Observations::new(rules)?;
        let edit =
            |name, from, to| Transition::build(name, &program, n, from, to);
        let edits = [
            edit("insert_cycle", Chain, Cycle)?,
            edit("remove_cycle", Cycle, Chain)?,
            edit("insert_alternative", Cycle, Chord)?,
            edit("remove_alternative", Chord, Cycle)?,
        ];
        Ok(Self {
            n,
            source,
            labels,
            edits,
        })
    }
}

fn main() -> Result {
    let mut out = io::BufWriter::new(io::stdout().lock());
    writeln!(
        out,
        "nodes,rules,edit,facts,atoms,supports,bytes,sample,revise_first,compile_ns,derive_ns,replay_ns,recompute_ns,revise_ns,encode_ns,verify_ns,ifc_ns"
    )?;
    let mut trials = [
        Trial::new(4)?,
        Trial::new(8)?,
        Trial::new(12)?,
        Trial::new(15)?,
    ];
    for pass in 0..26 {
        for trial in &mut trials {
            for edit in &trial.edits {
                edit.measure(trial, pass, &mut out)?;
            }
            trial.edits.rotate_left(1);
        }
        trials.rotate_left(1);
    }
    out.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_a_path_and_removing_a_redundant_support_have_different_cost_inputs()
    -> Result<()> {
        let program = Program::compile(&source(4))?;
        let chain = State::new(&program, 4, Shape::Chain, 1)?;
        let cycle = State::new(&program, 4, Shape::Cycle, 2)?;
        let chord = State::new(&program, 4, Shape::Chord, 3)?;
        assert_eq!(program.rules().len(), 80);
        assert_eq!(chain.expected.len(), 9);
        assert_eq!(cycle.expected.len(), 20);
        assert_eq!(chord.expected.len(), 21);
        assert_eq!(
            (chain.supports, cycle.supports, chord.supports),
            (6, 20, 25)
        );
        let current = chain.checked()?;
        cycle.check(&current.revise(&cycle.input)?)?;
        assert!(chain.check(&cycle.checked()?).is_err());
        assert!(matches!(
            Program::compile(&source(16)),
            Err(galadril_ontology::rules::Error::Limit)
        ));
        Ok(())
    }

    #[test]
    fn sample_excludes_warmup_and_pairs_checked_paths() -> Result {
        let trial = Trial::new(4)?;
        let mut bytes = Vec::new();
        for edit in &trial.edits {
            edit.measure(&trial, 0, &mut bytes)?;
        }
        assert!(bytes.is_empty());
        for edit in &trial.edits {
            edit.measure(&trial, 2, &mut bytes)?;
            edit.measure(&trial, 3, &mut bytes)?;
        }
        let rows = std::str::from_utf8(&bytes)?;
        assert_eq!(rows.lines().count(), 8);
        for (index, line) in rows.lines().enumerate() {
            let fields = line.split(',').collect::<Vec<_>>();
            assert_eq!(fields.len(), 17);
            assert_eq!(
                fields.get(8).ok_or("missing order")?.parse::<bool>()?,
                index.is_multiple_of(2)
            );
            let time = |column: usize| -> Result<u128> {
                Ok(fields.get(column).ok_or("missing time")?.parse()?)
            };
            assert_eq!(time(12)?, time(10)? + time(11)?);
        }
        Ok(())
    }

    #[test]
    fn measured_flows_intersect_each_release_list_and_retain_compartments()
    -> Result<()> {
        let workload = Observations::new(80)?;
        let computation = workload.propagate()?;
        let label = computation.current_label()?;
        assert_eq!(label.classification, Classification::Confidential);
        assert_eq!(label.compartments.len(), 8);
        assert_eq!(label.destinations, Some(["report".parse()?].into()));
        assert_eq!(label.purposes, Some(["review".parse()?].into()));
        Ok(())
    }
}
