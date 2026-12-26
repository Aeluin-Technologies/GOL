//! Single-publication raw role projection. No equality rewrite, field
//! projection, entity body disclosure or authorization cache.

use std::collections::{BTreeMap, BTreeSet};

use super::nominal::MetadataBudget;
use super::{Dependency, Gate, Partition, Reviewed, Unavailable};
use crate::authorization::Computation;
use crate::connection::Stage;
use crate::instance::{Instance, Validated, valid_instance_id};
use crate::{Declaration, Ontology, Relation, SymbolRef};

const MAX_REFERENCES: usize = 128;

type ReferenceIndex<'a> = BTreeMap<(&'a str, &'a str), &'a SymbolRef>;

/// One independently resolved role occurrence at the authenticated cut.
#[derive(Clone, Copy)]
pub struct RolePin<'a> {
    /// Local role of the declaring relation.
    pub member: &'a str,
    /// Original zero-based position within this role.
    pub ordinal: u32,
    /// Raw identity before any logical equivalence.
    pub target_id: &'a str,
    /// Exact active target revision selected at this cut.
    pub revision: u64,
    /// Obligations for this endpoint and its resolution.
    pub dependency: &'a Dependency,
}

/// Complete owner and endpoint roster authenticated independently of the
/// proposed targets. The host binds the validator output to the original
/// bytes, schema, publication, revision and partition. Public instance data
/// alone cannot attest those bindings or the current revision.
pub struct RoleManifest<'a> {
    /// Admitted declarations of this exact module and publication.
    pub schema: &'a Ontology,
    /// Fully validated owner revision, including invariants and raw roles.
    pub relation: &'a Instance,
    /// Output from the same authorized instance validation.
    pub validated: &'a Validated,
    /// Ascending role name followed by original vector position.
    pub pins: &'a [RolePin<'a>],
    /// Covers the complete declaration, owner, roster and empty roles.
    pub seal: &'a Dependency,
}

/// Borrowed raw occurrence with its immutable owner and typed target.
/// Keep the enclosing review to retain all controls and endpoint guards.
pub struct RoleOccurrence<'a> {
    owner: &'a Instance,
    pin: RolePin<'a>,
    target: &'a SymbolRef,
}

impl RoleOccurrence<'_> {
    /// Tenant, workspace, installation, relation ID and owner revision.
    #[must_use]
    pub fn owner(&self) -> (&str, &str, &str, &str, u64) {
        let o = self.owner;
        (
            &o.tenant_id,
            &o.workspace_id,
            &o.installation_id,
            &o.instance_id,
            o.revision,
        )
    }

    /// Name under the exact declaring relation.
    #[must_use]
    pub const fn member(&self) -> &str {
        self.pin.member
    }

    /// Original index within this role.
    #[must_use]
    pub const fn ordinal(&self) -> u32 {
        self.pin.ordinal
    }

    /// Unchanged target ID.
    #[must_use]
    pub const fn target_id(&self) -> &str {
        self.pin.target_id
    }

    /// Resolved active revision.
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.pin.revision
    }

    /// Exact required entity type.
    #[must_use]
    pub const fn target(&self) -> &SymbolRef {
        self.target
    }

    /// Complete declaring publication and relation identity.
    #[must_use]
    pub const fn definition(&self) -> &crate::instance::DefinitionPin {
        &self.owner.definition
    }
}

fn active(row: &Instance, kind: &str) -> Result<SymbolRef, Unavailable> {
    let pin = &row.definition;
    if row.state != "active" ||
        row.revision == 0 ||
        !valid_instance_id(&row.instance_id) ||
        pin.kind != kind ||
        [
            &row.tenant_id,
            &row.workspace_id,
            &row.installation_id,
            &row.actor_id,
            &pin.ontology_id,
            &pin.module_version,
            &pin.symbol,
        ]
        .iter()
        .any(|s| s.len() > 256 || s.trim().is_empty())
    {
        return Err(Unavailable);
    }
    pin.target().map_err(|_| Unavailable)
}

fn check_target(
    owner: &Instance,
    target: &Instance,
    entity: &SymbolRef,
    pin: RolePin<'_>,
) -> Result<(), Unavailable> {
    let a = &owner.definition;
    let b = &target.definition;
    if active(target, "entity")? != *entity ||
        target.instance_id == owner.instance_id ||
        target.instance_id != pin.target_id ||
        target.revision != pin.revision ||
        target.tenant_id != owner.tenant_id ||
        target.workspace_id != owner.workspace_id ||
        target.installation_id != owner.installation_id ||
        a.generation != b.generation ||
        a.source_revision != b.source_revision ||
        a.sha256 != b.sha256
    {
        return Err(Unavailable);
    }
    Ok(())
}

impl<'a> RoleManifest<'a> {
    fn declarations(&self) -> Result<&'a Relation, Unavailable> {
        let owner = active(self.relation, "relation")?;
        let Some(Declaration::Relation(schema)) =
            self.schema.resolve_local(&owner)
        else {
            return Err(Unavailable);
        };
        let body = &self.relation.body;
        if !(1..=64).contains(&schema.roles.len()) ||
            body.roles.len() > 64 ||
            body.fields.len() > 64 ||
            self.validated.references.len() > MAX_REFERENCES ||
            body.roles.keys().any(|name| {
                name.len() > 256 || schema.roles.get(name).is_none()
            })
        {
            return Err(Unavailable);
        }
        Ok(schema)
    }

    fn role_references(
        &self,
        schema: &Relation,
    ) -> Result<ReferenceIndex<'_>, Unavailable> {
        let mut refs = BTreeMap::new();
        for reference in &self.validated.references {
            let member = reference.member.as_str();
            if member.len() > 256 || !valid_instance_id(&reference.instance_id)
            {
                return Err(Unavailable);
            }
            if schema.roles.get(member).is_some() {
                if refs
                    .insert(
                        (member, reference.instance_id.as_str()),
                        &reference.target,
                    )
                    .is_some()
                {
                    return Err(Unavailable);
                }
            } else if schema.fields.get(member).is_none() {
                return Err(Unavailable);
            }
        }
        Ok(refs)
    }

    fn project(
        &self,
        targets: &[&Instance],
    ) -> Result<Vec<RoleOccurrence<'a>>, Unavailable> {
        let schema = self.declarations()?;
        let mut refs = self.role_references(schema)?;
        let mut endpoints = BTreeMap::new();
        let mut pairs = self.pins.iter().zip(targets);
        let mut result = Vec::with_capacity(self.pins.len());
        for (name, role) in schema.roles.iter() {
            let member = name.as_str();
            if member.len() > 256 ||
                schema.fields.get(member).is_some() ||
                self.relation.body.fields.contains_key(member) ||
                !matches!(
                    self.schema.resolve_local(&role.entity),
                    Some(Declaration::Entity(_))
                )
            {
                return Err(Unavailable);
            }
            let ids = self
                .relation
                .body
                .roles
                .get(member)
                .map_or(&[][..], Vec::as_slice);
            let n = u32::try_from(ids.len()).map_err(|_| Unavailable)?;
            if n < role.cardinality.min() ||
                role.cardinality.max().is_some_and(|max| n > max) ||
                ids.len() > pairs.len()
            {
                return Err(Unavailable);
            }
            for (ordinal, id) in (0u32..).zip(ids) {
                let (&pin, target) = pairs.next().ok_or(Unavailable)?;
                if pin.member != member ||
                    pin.ordinal != ordinal ||
                    !valid_instance_id(id) ||
                    pin.target_id != id ||
                    refs.remove(&(member, id.as_str())) !=
                        Some(&role.entity)
                {
                    return Err(Unavailable);
                }
                check_target(self.relation, target, &role.entity, pin)?;
                let binding = (pin.revision, &role.entity);
                if endpoints
                    .insert(pin.target_id, binding)
                    .is_some_and(|previous| previous != binding)
                {
                    return Err(Unavailable);
                }
                result.push(RoleOccurrence {
                    owner: self.relation,
                    pin,
                    target: &role.entity,
                });
            }
        }
        if !refs.is_empty() || pairs.len() != 0 {
            return Err(Unavailable);
        }
        Ok(result)
    }
}

impl Gate<'_> {
    /// Verifies the entire raw relation before returning any occurrence.
    /// The host authenticates the manifest and target records and guarantees
    /// that every pinned revision is current at the same cut. Role order is
    /// taken from the raw vectors, never the flattened reference index.
    ///
    /// # Errors
    ///
    /// Poison on denial, stale or mixed scope, missing coverage, mismatched
    /// role declarations or budget exhaustion. This local profile admits
    /// at most 64 roles, 128 references and 512 aggregate flow names.
    pub fn project_roles<'a>(
        &self,
        context: &mut Computation,
        manifest: &RoleManifest<'a>,
        targets: &[&Instance],
        authorize: impl FnMut(Stage, &BTreeSet<[u8; 32]>) -> Option<Partition>,
    ) -> Result<Reviewed<Vec<RoleOccurrence<'a>>>, Unavailable> {
        context.checked(|context| {
            if manifest.pins.len() > MAX_REFERENCES ||
                targets.len() != manifest.pins.len()
            {
                return Err(Unavailable);
            }
            let dependencies = std::iter::once(manifest.seal)
                .chain(manifest.pins.iter().map(|pin| pin.dependency));
            MetadataBudget::preflight(
                context,
                self.control,
                dependencies.clone(),
            )?;
            self.review(context, dependencies, authorize, || {
                manifest.project(targets)
            })
        })
    }
}
