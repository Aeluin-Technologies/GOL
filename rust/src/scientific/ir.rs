//! Strict wire vocabulary. Every identifier is parsed before lowering.

use serde::{Deserialize, Serialize};

use crate::{Classification, Name, QualifiedName, Version};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Recipe {
    pub format: String,
    pub plugins: Vec<Plugin>,
    pub symbols: Vec<Symbol>,
    pub actions: Vec<Action>,
    #[serde(default)]
    pub points: Vec<Point>,
    pub history: Option<String>,
    #[serde(default)]
    pub assumptions: Vec<String>,
    #[serde(default)]
    pub restrictions: Vec<String>,
    #[serde(default)]
    pub losses: Vec<String>,
    #[serde(default)]
    pub diagnostics: Vec<String>,
    #[serde(default)]
    pub native: Vec<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Plugin {
    pub id: Name,
    pub version: Version,
    pub sha256: String,
}

#[derive(Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(super) enum Role {
    Endogenous,
    Exogenous,
    Latent,
    Observed,
    Parameter,
    Constant,
    Shock,
    Agent,
    Intervention,
    Regime,
    Initial,
    SteadyState,
    Prior,
    Distribution,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Symbol {
    pub id: QualifiedName,
    pub role: Role,
    pub unit: Name,
    pub frequency: Name,
    #[serde(default)]
    pub external: bool,
    #[serde(default = "restricted")]
    pub label: Classification,
}

fn restricted() -> Classification {
    Classification::Restricted
}

#[derive(Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(super) enum Kind {
    Data,
    Parameter,
    Structure,
    Behavior,
    Method,
    Simulation,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Action {
    pub id: QualifiedName,
    pub kind: Kind,
    pub point: Option<QualifiedName>,
    pub priority: Option<i32>,
    pub solver: Option<QualifiedName>,
    pub equations: Vec<Equation>,
    #[serde(default)]
    pub reads: Vec<QualifiedName>,
    #[serde(default)]
    pub after: Vec<QualifiedName>,
}

#[derive(Deserialize, Serialize, Clone)]
#[serde(rename_all = "snake_case")]
pub(super) enum Relation {
    Definition,
    Identity,
    Objective,
    Constraint,
    FirstOrder,
    Measurement,
    Transition,
}

#[derive(Deserialize, Serialize, Clone)]
#[serde(deny_unknown_fields)]
pub(super) struct Equation {
    pub output: QualifiedName,
    pub relation: Option<Relation>,
    pub expression: Vec<Token>,
}

#[derive(Deserialize, Serialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub(super) enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    Log,
    Exp,
    Neg,
    Sqrt,
}

#[derive(Deserialize, Serialize, Clone)]
#[serde(untagged, deny_unknown_fields)]
pub(super) enum Token {
    Read {
        r#ref: QualifiedName,
        #[serde(default)]
        shift: i16,
    },
    Literal {
        value: f64,
    },
    Operator {
        op: Op,
    },
}

#[derive(Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(super) enum Mode {
    Replacement,
    Exclusive,
    Additive,
    Ordered,
    Ensemble,
    Coupled,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Point {
    pub id: QualifiedName,
    pub target: QualifiedName,
    pub mode: Mode,
    pub allowed: Vec<Name>,
    pub kind: Option<Kind>,
}
