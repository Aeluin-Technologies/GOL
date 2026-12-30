//! Compile a bounded scientific recipe into an immutable GOLM composition.
//!
//! The caller authenticates the complete recipe, plugin ownership and pins,
//! checks every live GOLM obligation and confines external solvers. Neither a
//! successful compilation nor the certificate grants execution permission.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::composition::{Error, Plan};
use crate::{QualifiedName, scientific_kernel};

mod ir;
mod lower;
mod points;
mod revisions;

pub use revisions::{Review, RevisionWindow};

/// Maximum bytes read before any recipe parsing.
pub const MAX_BYTES: usize = 1_048_576;
const FORMAT: &str = "gol.science.v1";

/// Checked immutable recipe, schedule and certificate.
pub struct Compilation {
    plan: Plan,
    certificate: Certificate,
    recipe: Vec<u8>,
    actions: Vec<ir::Action>,
    plugins: Vec<ir::Plugin>,
}

/// Deterministic evidence for one complete configuration. Recompile under
/// current authority and compare the entire certificate before use.
#[derive(Serialize)]
pub struct Certificate {
    format: &'static str,
    sha256: String,
    order: Vec<QualifiedName>,
    predecessors: BTreeMap<QualifiedName, BTreeSet<QualifiedName>>,
    obligations: BTreeMap<QualifiedName, BTreeSet<QualifiedName>>,
    dependents: BTreeMap<String, BTreeSet<QualifiedName>>,
}

impl Compilation {
    /// Compile or relink the entire candidate set after any lifecycle change.
    ///
    /// # Errors
    ///
    /// Rejects malformed recipes, incompatible types, missing pins, conflicts,
    /// unsafe flows and cycles. No active configuration is mutated.
    pub fn compile(input: &[u8]) -> Result<Self, Error> {
        if input.len() > MAX_BYTES {
            return Err(Error::Limit);
        }
        let mut source: ir::Recipe =
            serde_json::from_slice(input).map_err(|_| Error::Syntax)?;
        normalize(&mut source)?;
        let recipe =
            serde_json::to_vec(&source).map_err(|_| Error::Encoding)?;
        if recipe.len() > MAX_BYTES {
            return Err(Error::Limit);
        }
        let plan = lower::compile(&mut source)?;
        let mut hash = Sha256::new();
        hash.update(&recipe);
        hash.update(plan.canonical_bytes()?);
        let sha256 = format!("{:x}", hash.finalize());
        let certificate = Certificate {
            format: FORMAT,
            sha256,
            order: plan.order().to_vec(),
            predecessors: plan
                .actions()
                .iter()
                .map(|(id, step)| (id.clone(), step.predecessors.clone()))
                .collect(),
            obligations: plan
                .actions()
                .iter()
                .map(|(id, step)| (id.clone(), step.obligations.clone()))
                .collect(),
            dependents: impact(&plan),
        };
        Ok(Self {
            plan,
            certificate,
            recipe,
            actions: source.actions,
            plugins: source.plugins,
        })
    }

    /// Authorized callers can serialize the substituted actions with their
    /// certificate. Evaluate them only in certificate order. Coupled grant
    /// markers have no equations and require a live decision.
    pub fn effective(&self) -> impl Serialize + '_ {
        #[derive(Serialize)]
        struct Effective<'a> {
            certificate: &'a Certificate,
            actions: &'a [ir::Action],
        }
        Effective {
            certificate: &self.certificate,
            actions: &self.actions,
        }
    }

    /// Pinned implementation owners, exact versions and artifact digests.
    pub fn plugins(
        &self,
    ) -> impl Iterator<Item = (&str, &crate::Version, &str)> {
        self.plugins
            .iter()
            .map(|p| (p.id.as_str(), &p.version, p.sha256.as_str()))
    }

    /// The GOLM plan for checking all live obligations at each actual effect.
    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    /// Original normalized recipe including superseded definitions and pins.
    pub fn recipe(&self) -> &[u8] {
        &self.recipe
    }

    /// Fingerprint of the versioned recipe and checked GOLM bytes.
    pub fn fingerprint(&self) -> &str {
        &self.certificate.sha256
    }

    /// Protected evidence for this exact configuration.
    pub fn certificate(&self) -> &Certificate {
        &self.certificate
    }

    /// Actions requiring invalidation before removing a plugin. Always
    /// recompile and requalify the new union, including restored definitions.
    pub fn dependents(
        &self,
        plugin: &str,
    ) -> Option<&BTreeSet<QualifiedName>> {
        self.certificate.dependents.get(plugin)
    }
}

fn impact(plan: &Plan) -> BTreeMap<String, BTreeSet<QualifiedName>> {
    let mut result = BTreeMap::new();
    for plugin in plan.plugins().keys() {
        let mut affected = BTreeSet::new();
        for action in plan.order() {
            if let Some(step) = plan.actions().get(action) {
                let direct = &step.plugin == plugin ||
                    step.reads
                        .keys()
                        .chain(step.writes.keys())
                        .filter_map(|key| plan.ports().get(key))
                        .any(|port| {
                            owner(&port.obligation).ok() ==
                                Some(plugin.as_str())
                        });
                if scientific_kernel::invalidated(
                    direct,
                    step.predecessors.iter().any(|id| affected.contains(id)),
                ) {
                    affected.insert(action.clone());
                }
            }
        }
        result.insert(plugin.to_string(), affected);
    }
    result
}

fn owner(id: &QualifiedName) -> Result<&str, Error> {
    let (plugin, name) = id.as_str().split_once('.').ok_or(Error::Binding)?;
    if name.contains('.') || id.as_str().len() > 96 {
        return Err(Error::Binding);
    }
    Ok(plugin)
}

fn digest(pin: &str) -> bool {
    pin.len() == 64 &&
        pin.bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

fn normalize(source: &mut ir::Recipe) -> Result<(), Error> {
    if source.format != FORMAT ||
        source.plugins.iter().any(|p| !digest(&p.sha256)) ||
        source
            .history
            .iter()
            .chain(&source.native)
            .any(|pin| !digest(pin))
    {
        return Err(Error::Contract);
    }
    if source.plugins.len() > 128 ||
        source.symbols.len() > 512 ||
        source.actions.len() > 256 ||
        source.points.len() > 256
    {
        return Err(Error::Limit);
    }
    source.plugins.sort_by(|a, b| a.id.cmp(&b.id));
    source.symbols.sort_by(|a, b| a.id.cmp(&b.id));
    source.actions.sort_by(|a, b| a.id.cmp(&b.id));
    source.points.sort_by(|a, b| a.id.cmp(&b.id));
    for point in &mut source.points {
        point.allowed.sort();
    }
    for action in &mut source.actions {
        action.after.sort();
        action.reads.sort();
        action.equations.sort_by(|a, b| a.output.cmp(&b.output));
        if action
            .equations
            .windows(2)
            .any(|pair| matches!(pair, [a,b] if a.output == b.output))
        {
            return Err(Error::Conflict);
        }
        if action.equations.is_empty() ||
            action.equations.len() > 64 ||
            action.reads.len() > 64 ||
            action.after.len() > 256
        {
            return Err(Error::Limit);
        }
    }
    Ok(())
}
