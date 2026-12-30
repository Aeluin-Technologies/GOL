//! Bind contributions against declared points before extracting any effects.

use std::collections::{BTreeMap, BTreeSet};

use super::ir::{Action, Mode, Op, Point, Recipe, Symbol, Token};
use super::{Error, QualifiedName, owner};
use crate::scientific_kernel;

type Id = QualifiedName;
pub(super) type Symbols<'a> = BTreeMap<Id, &'a Symbol>;

/// Pure coupled formulas bind through an approval marker. All expression
/// effects are materialized on the host solver.
#[derive(Default)]
pub(super) struct Bindings {
    pub markers: BTreeMap<Id, Id>,
    pub grants: BTreeMap<Id, Id>,
}

pub(super) fn resolve(source: &mut Recipe) -> Result<Bindings, Error> {
    // GOLM joins obligations by name. Distinct authorization sites must
    // retain distinct guards even when the owner is the same.
    let mut guards = BTreeSet::new();
    if source
        .symbols
        .iter()
        .map(|symbol| &symbol.id)
        .chain(source.actions.iter().map(|action| &action.id))
        .chain(source.points.iter().map(|point| &point.id))
        .any(|id| !guards.insert(id))
    {
        return Err(Error::Conflict);
    }
    // Resolve substitutions against original controls before other modes
    // add their own reads to a surviving sibling equation.
    source.points.sort_by_key(|point| {
        !matches!(point.mode, Mode::Replacement | Mode::Exclusive)
    });
    let mut targets = BTreeSet::new();
    let mut names = BTreeSet::new();
    for action in &source.actions {
        let plugin = owner(&action.id)?;
        if !source.plugins.iter().any(|p| p.id.as_str() == plugin) {
            return Err(Error::Binding);
        }
        if action.point.is_none() {
            if action.priority.is_some() {
                return Err(Error::Contract);
            }
            for eq in &action.equations {
                if owner(&eq.output)? != plugin {
                    return Err(Error::Binding);
                }
            }
        }
        if let Some(solver) = &action.solver &&
            owner(solver)? != plugin
        {
            return Err(Error::Binding);
        }
    }
    let mut result = Bindings::default();
    for point in &source.points {
        if owner(&point.id)? != owner(&point.target)? ||
            !names.insert(&point.id) ||
            !targets.insert(&point.target) ||
            point.allowed.is_empty()
        {
            return Err(Error::Conflict);
        }
        let mut contributions = Vec::new();
        let mut base = None;
        for action in &mut source.actions {
            if action.point.as_ref() == Some(&point.id) {
                contributions.push(action);
            } else if action.point.is_none() &&
                action.equations.iter().any(|eq| eq.output == point.target) &&
                base.replace(action).is_some()
            {
                return Err(Error::Conflict);
            }
        }
        if matches!(point.mode, Mode::Ordered | Mode::Ensemble) {
            let lookup = |id: &Id| {
                source
                    .symbols
                    .iter()
                    .find(|symbol| symbol.id == *id)
                    .ok_or(Error::Binding)
            };
            let target = lookup(&point.target)?;
            for action in &contributions {
                for equation in &action.equations {
                    let incoming = lookup(&equation.output)?;
                    if incoming.unit != target.unit ||
                        incoming.frequency != target.frequency
                    {
                        return Err(Error::Contract);
                    }
                }
            }
        }
        apply(
            point,
            base.ok_or(Error::Binding)?,
            &mut contributions,
            &mut result,
        )?;
    }
    for action in &source.actions {
        if action.point.as_ref().is_some_and(|id| !names.contains(id)) {
            return Err(Error::Binding);
        }
    }
    source.actions.retain(|a| {
        !a.equations.is_empty() || result.markers.contains_key(&a.id)
    });
    Ok(result)
}

fn apply(
    point: &Point,
    base: &mut Action,
    contributions: &mut [&mut Action],
    result: &mut Bindings,
) -> Result<(), Error> {
    let eq = base
        .equations
        .iter_mut()
        .find(|eq| eq.output == point.target)
        .ok_or(Error::Binding)?;
    let single = matches!(
        point.mode,
        Mode::Exclusive | Mode::Replacement | Mode::Coupled
    );
    let unique = !single || contributions.len() <= 1;
    let mut previous = None;
    contributions.sort_by_key(|action| action.priority);
    for action in contributions {
        let [proposal] = action.equations.as_slice() else {
            return Err(Error::Contract);
        };
        let plugin = owner(&action.id)?;
        let allowed = point.allowed.iter().any(|id| id.as_str() == plugin) &&
            point.kind.as_ref().is_none_or(|kind| *kind == action.kind);
        let target = if single {
            proposal.output == point.target
        } else {
            owner(&proposal.output)? == plugin
        };
        if !scientific_kernel::permits_point(allowed, target, unique) {
            return Err(Error::Conflict);
        }
        if action.priority.is_some() != (point.mode == Mode::Ordered) {
            return Err(Error::Contract);
        }
        result.grants.insert(action.id.clone(), point.id.clone());
        match point.mode {
            Mode::Coupled => {
                if base.solver.is_none() ||
                    action.solver.is_some() ||
                    !action.reads.is_empty() ||
                    !action.after.is_empty()
                {
                    return Err(Error::Contract);
                }
                *eq = action.equations.pop().ok_or(Error::Binding)?;
                base.after.push(action.id.clone());
                result
                    .markers
                    .insert(action.id.clone(), point.target.clone());
            },
            Mode::Replacement | Mode::Exclusive => {
                if base.solver.is_some() ||
                    action.solver.is_some() ||
                    !base.after.is_empty() ||
                    !base.reads.is_empty()
                {
                    return Err(Error::Contract);
                }
                base.equations.retain(|item| item.output != point.target);
                return Ok(());
            },
            Mode::Additive => {
                eq.expression.extend([
                    Token::Read {
                        r#ref: proposal.output.clone(),
                        shift: 0,
                    },
                    Token::Operator { op: Op::Add },
                ]);
            },
            Mode::Ordered | Mode::Ensemble => {
                if point.mode == Mode::Ordered {
                    if let Some((priority, id)) = previous.take() {
                        if priority == action.priority {
                            return Err(Error::Conflict);
                        }
                        action.after.push(id);
                    }
                    previous = Some((action.priority, action.id.clone()));
                }
                base.reads.push(proposal.output.clone());
            },
        }
    }
    Ok(())
}
