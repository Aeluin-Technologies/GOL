//! Reproducible, single-threaded scaling measurements for the knowledge
//! kernel.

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
