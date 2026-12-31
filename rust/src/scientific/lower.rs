//! Extract data and pipeline effects, then rely on the shared GOLM checker.

use std::collections::BTreeSet;

use super::ir::{Action, Equation, Op, Recipe, Role, Symbol, Token};
use super::points::{self, Bindings, Symbols};
use super::{Error, Plan, QualifiedName, owner};

type Id = QualifiedName;

pub(super) fn compile(source: &mut Recipe) -> Result<Plan, Error> {
    let mut body = String::new();
    for plugin in &source.plugins {
        body.push_str(&format!(
            "plugin {} version \"{}\";",
            plugin.id, plugin.version
        ));
    }
    let bindings = points::resolve(source)?;
    let mut symbols = Symbols::new();
    for symbol in &source.symbols {
        let plugin = owner(&symbol.id)?;
        if !source.plugins.iter().any(|p| p.id.as_str() == plugin) ||
            symbols.insert(symbol.id.clone(), symbol).is_some()
        {
            return Err(Error::Binding);
        }
        let kind = if symbol.external { "source" } else { "port" };
        body.push_str(&format!(
            "{kind} {}: String version \"1.0.0\" label {:?} requires {};",
            symbol.id, symbol.label, symbol.id
        ));
    }
    let mut lags = BTreeSet::new();
    for action in &source.actions {
        lower_action(&mut body, action, &symbols, &bindings, &mut lags)?;
        if body.len() > 65536 {
            return Err(Error::Limit);
        }
    }
    if !lags.is_empty() && source.history.is_none() {
        return Err(Error::Contract);
    }
    for id in lags {
        let symbol = symbols.get(&id).ok_or(Error::Binding)?;
        body.push_str(&format!("source history.{id}: String version \"1.0.0\" label {:?} requires {id};",symbol.label));
    }
    Plan::compile(&body, None)
}

fn lower_action(
    body: &mut String,
    action: &Action,
    symbols: &Symbols<'_>,
    bindings: &Bindings,
    lags: &mut BTreeSet<Id>,
) -> Result<(), Error> {
    let id = &action.id;
    let capability = action.solver.as_ref().unwrap_or(id);
    body.push_str(&format!("action {id} uses {capability} at sandbox for science label Public requires {id};"));
    if let Some(grant) = bindings.grants.get(id) {
        body.push_str(&format!("source grant.{id}: String version \"1.0.0\" label Public requires {grant};read {id} from grant.{id} as String version \"1.0.0\";"));
    }
    if bindings.markers.contains_key(id) {
        return Ok(());
    }
    let mut reads = action
        .reads
        .iter()
        .map(ToString::to_string)
        .collect::<BTreeSet<_>>();
    for read in &action.reads {
        if !symbols.contains_key(read) {
            return Err(Error::Binding);
        }
    }
    for equation in &action.equations {
        check(equation, action, symbols, &mut reads, lags)?;
        body.push_str(&format!(
            "write {id} to {} as String version \"1.0.0\";",
            equation.output
        ));
    }
    for read in reads {
        body.push_str(&format!(
            "read {id} from {read} as String version \"1.0.0\";"
        ));
    }
    for parent in &action.after {
        body.push_str(&format!("pipeline {parent}.{id} = {parent} -> {id};"));
    }
    Ok(())
}

fn check(
    eq: &Equation,
    action: &Action,
    symbols: &Symbols<'_>,
    reads: &mut BTreeSet<String>,
    lags: &mut BTreeSet<Id>,
) -> Result<(), Error> {
    let output = symbols.get(&eq.output).ok_or(Error::Binding)?;
    let mut stack = Vec::new();
    if eq.expression.len() > 4096 {
        return Err(Error::Limit);
    }
    for token in &eq.expression {
        match token {
            Token::Literal { value } if value.is_finite() => {
                stack.push("scalar")
            },
            Token::Literal { .. } => return Err(Error::Contract),
            Token::Read { r#ref: id, shift } => {
                let input = symbols.get(id).ok_or(Error::Binding)?;
                frequency(input, output, *shift)?;
                let internal = action.solver.is_some() &&
                    action
                        .equations
                        .iter()
                        .any(|other| other.output == *id);
                if *shift < 0 {
                    lags.insert(id.clone());
                    reads.insert(format!("history.{id}"));
                } else if !internal {
                    if *shift > 0 {
                        return Err(Error::Contract);
                    }
                    reads.insert(id.to_string());
                }
                stack.push(input.unit.as_str());
            },
            Token::Operator { op } => operate(&mut stack, *op)?,
        }
    }
    if stack.as_slice() != [output.unit.as_str()] {
        return Err(Error::Contract);
    }
    Ok(())
}

fn frequency(
    input: &Symbol,
    output: &Symbol,
    shift: i16,
) -> Result<(), Error> {
    if matches!(input.role, Role::Parameter | Role::Constant) {
        if shift != 0 {
            return Err(Error::Contract);
        }
    } else if input.frequency != output.frequency ||
        shift.unsigned_abs() > 1024
    {
        return Err(Error::Contract);
    }
    Ok(())
}

fn operate(stack: &mut Vec<&str>, op: Op) -> Result<(), Error> {
    let right = stack.pop().ok_or(Error::Contract)?;
    let result = match op {
        Op::Neg => right,
        Op::Log | Op::Exp | Op::Sqrt if right == "scalar" => right,
        Op::Log | Op::Exp | Op::Sqrt => return Err(Error::Contract),
        _ => {
            let left = stack.pop().ok_or(Error::Contract)?;
            match op {
                Op::Add | Op::Sub if left == right => left,
                Op::Mul | Op::Div if right == "scalar" => left,
                Op::Mul if left == "scalar" => right,
                Op::Div if left == right => "scalar",
                Op::Pow if left == "scalar" && right == "scalar" => left,
                _ => return Err(Error::Contract),
            }
        },
    };
    stack.push(result);
    Ok(())
}
