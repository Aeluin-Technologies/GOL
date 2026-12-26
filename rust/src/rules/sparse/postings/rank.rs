//! Level-synchronous activation over immutable positional postings.

use super::super::Step;
use super::{Candidate, Error, Meter, Postings, Tuple};

// Every founded depth is below ROWS. The sentinel exists only during
// private reconstruction and unresolved rows abort the whole revision.
const UNRANKED: usize = usize::MAX;

impl Postings {
    /// Origin handles are ordered by canonical key. A complete layer
    /// resolves the minimum of all same-depth witnesses before activation.
    pub(in super::super) fn rank(
        &self,
        model: &mut Candidate,
        facts: &[Tuple],
        meter: &mut Meter<'_>,
    ) -> Result<(), Error> {
        let mut frontier = Vec::new();
        let mut steps = Vec::with_capacity(model.rows.len());
        let keys = model.supports.iter().collect::<Vec<_>>();
        let mut inputs = facts.iter().peekable();
        for (row, (tuple, step)) in model.rows.iter_mut().enumerate() {
            meter.charge()?;
            if inputs.next_if_eq(&tuple).is_some() {
                frontier.push(row);
                *step = Step {
                    depth: 0,
                    witness: None,
                };
            } else {
                step.depth = UNRANKED;
            }
            steps.push(step);
        }
        if inputs.next().is_some() {
            return Err(Error::Fidelity);
        }
        let mut counts = self
            .targets
            .iter()
            .map(|target| target.width)
            .collect::<Vec<_>>();
        let mut best = vec![None; steps.len()];
        let mut depth = 0usize;
        let mut ranked = frontier.len();
        while !frontier.is_empty() {
            depth = depth.checked_add(1).ok_or(Error::Limit)?;
            let next = self.proposals(
                frontier,
                &mut counts,
                &steps,
                &mut best,
                meter,
            )?;
            ranked = ranked.checked_add(next.len()).ok_or(Error::Limit)?;
            for &row in &next {
                meter.charge()?;
                let winner =
                    best.get(row).copied().flatten().ok_or(Error::Fidelity)?;
                let origin = keys.get(winner).ok_or(Error::Fidelity)?;
                let step = steps.get_mut(row).ok_or(Error::Fidelity)?;
                **step = Step {
                    depth,
                    witness: Some((*origin).clone()),
                };
            }
            frontier = next;
        }
        if ranked != steps.len() {
            return Err(Error::Fidelity);
        }
        Ok(())
    }

    fn proposals(
        &self,
        frontier: Vec<usize>,
        counts: &mut [usize],
        steps: &[&mut Step],
        best: &mut [Option<usize>],
        meter: &mut Meter<'_>,
    ) -> Result<Vec<usize>, Error> {
        let mut next = Vec::new();
        for premise in frontier {
            for &(origin, _) in
                self.reverse.get(premise).ok_or(Error::Fidelity)?
            {
                meter.charge()?;
                if let Some(head) = self.activate(origin, counts, steps)? {
                    let winner = best.get_mut(head).ok_or(Error::Fidelity)?;
                    if winner.is_none() {
                        next.push(head);
                    }
                    *winner = Some(winner.unwrap_or(origin).min(origin));
                }
            }
        }
        Ok(next)
    }

    fn activate(
        &self,
        origin: usize,
        counts: &mut [usize],
        steps: &[&mut Step],
    ) -> Result<Option<usize>, Error> {
        let count = counts.get_mut(origin).ok_or(Error::Fidelity)?;
        *count = count.checked_sub(1).ok_or(Error::Fidelity)?;
        if *count != 0 {
            return Ok(None);
        }
        let head = self.targets.get(origin).ok_or(Error::Fidelity)?.head;
        Ok((steps.get(head).ok_or(Error::Fidelity)?.depth == UNRANKED)
            .then_some(head))
    }
}
