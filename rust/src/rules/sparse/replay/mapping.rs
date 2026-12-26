//! Exact identity comparison for a single verified finite source model.

use super::{
    Error, LOGICAL_BYTES, Meter, SparseProgram, StaticProofPin, WORK, checker,
};
use crate::deduction::Model;
use crate::rules::Program;
use crate::rules::sparse::join;

fn compare<'a, T: Ord + 'a>(
    old: impl ExactSizeIterator<Item = Option<&'a T>>,
    new: impl ExactSizeIterator<Item = &'a T>,
    meter: &mut Meter<'_>,
) -> Result<(), Error> {
    if old.len() != new.len() {
        return Err(Error::Fidelity);
    }
    let mut previous = None;
    for (decoded, actual) in old.zip(new) {
        meter.charge()?;
        let expected = decoded.ok_or(Error::Fidelity)?;
        if previous.is_some_and(|p| p >= expected) || expected != actual {
            return Err(Error::Fidelity);
        }
        previous = Some(expected);
    }
    Ok(())
}

impl StaticProofPin {
    /// The caller verifies the exact source model and a current approved
    /// correspondence before entering this fresh static comparison.
    pub(crate) fn compare_model(
        &self,
        legacy: &Program,
        model: &Model,
        bytes: &[u8],
        cancelled: &dyn Fn() -> bool,
    ) -> Result<(), Error> {
        let mut meter = Meter {
            remaining: WORK,
            bytes: LOGICAL_BYTES,
            cancelled,
        };
        meter.charge()?;
        meter.reserve(0, bytes.len(), 256)?;
        let program = SparseProgram::from_bytes(bytes, self.program)?;
        meter.charge()?;
        // Equality includes all unused declarations and canonical body
        // positions, even where v1 ground premise sets collapsed two uses.
        if legacy.schema != program.schema {
            return Err(Error::Fidelity);
        }
        let inputs = model.snapshot().facts();
        meter.reserve(0, inputs.len(), 64)?;
        let mut facts = Vec::with_capacity(inputs.len());
        for &id in inputs {
            meter.charge()?;
            let tuple = legacy.tuple(id).ok_or(Error::Input)?;
            meter.row(tuple)?;
            facts.push(tuple.clone());
        }
        let candidate = join::derive(&program.schema, &facts, &mut meter)?;
        checker::verify_detached(
            &program.schema,
            &facts,
            &candidate,
            &mut meter,
        )?;
        compare(
            model.atoms().iter().map(|&id| legacy.tuple(id)),
            candidate.rows.keys(),
            &mut meter,
        )?;
        compare(
            model.supports().iter().map(|&id| legacy.origin(id)),
            candidate.supports.iter(),
            &mut meter,
        )?;
        meter.charge()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_comparison_rejects_duplicates_reordering_and_short_reads() {
        let run = |source: &[u16], target: &[u16], remaining: usize| {
            let mut meter = Meter {
                remaining,
                bytes: 0,
                cancelled: &|| false,
            };
            compare(source.iter().map(Some), target.iter(), &mut meter)
        };
        for (old, new) in [
            (&[0, 1][..], &[0][..]),
            (&[0], &[0, 1]),
            (&[0, 1], &[0, 2]),
            (&[1, 0], &[1, 0]),
            (&[0, 0], &[0, 0]),
        ] {
            assert_eq!(run(old, new, 2), Err(Error::Fidelity));
        }
        assert_eq!(run(&[0, 1], &[0, 1], 1), Err(Error::Limit));
        assert_eq!(run(&[0, 1], &[0, 1], 2), Ok(()));
    }
}
