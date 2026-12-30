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

#[derive(Serialize, Clone)]
#[serde(untagged)]
pub(super) enum Token {
    Read { r#ref: QualifiedName, shift: i16 },
    Literal { value: f64 },
    Operator { op: Op },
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

// An untagged derive buffers each value through deserialize_any. With
// serde_json arbitrary_precision a decimal then becomes a private map.
// Reading each field directly keeps f64 parsing strict across consumers.
impl<'de> Deserialize<'de> for Token {
    fn deserialize<D: serde::Deserializer<'de>>(
        input: D,
    ) -> Result<Self, D::Error> {
        input.deserialize_map(TokenVisitor)
    }
}

#[derive(Deserialize)]
#[serde(field_identifier, rename_all = "snake_case")]
enum Field {
    Ref,
    Shift,
    Value,
    Op,
}

struct TokenVisitor;

impl<'de> serde::de::Visitor<'de> for TokenVisitor {
    type Value = Token;

    fn expecting(
        &self,
        out: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        out.write_str("one scientific expression token")
    }

    fn visit_map<M: serde::de::MapAccess<'de>>(
        self,
        mut map: M,
    ) -> Result<Token, M::Error> {
        use serde::de::{Error, IntoDeserializer};
        let mut reference = None;
        let mut shift = None;
        let mut value = None;
        let mut operator = None;
        while let Some(field) = map.next_key::<Field>()? {
            match field {
                Field::Ref if reference.is_none() => {
                    reference = Some(map.next_value::<QualifiedName>()?)
                },
                Field::Shift if shift.is_none() => {
                    shift = Some(map.next_value::<i16>()?)
                },
                Field::Value if value.is_none() => {
                    value = Some(map.next_value::<f64>()?)
                },
                Field::Op if operator.is_none() => {
                    let name = map.next_value::<String>()?;
                    operator = Some(Op::deserialize(name.into_deserializer())?)
                },
                _ => {
                    return Err(M::Error::custom(
                        "duplicate scientific token field",
                    ));
                },
            }
        }
        match (reference, shift, value, operator) {
            (Some(id), offset, None, None) => Ok(Token::Read {
                r#ref: id,
                shift: offset.unwrap_or_default(),
            }),
            (None, None, Some(value), None) => Ok(Token::Literal { value }),
            (None, None, None, Some(op)) => Ok(Token::Operator { op }),
            _ => {
                Err(M::Error::custom("ambiguous scientific expression token"))
            },
        }
    }
}
