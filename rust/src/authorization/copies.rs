//! Offline validation of exact, untransformed field copies.

use std::collections::BTreeMap;

use super::propagation::declaration;
use super::{
    CanonicalScalar, Descriptor, Flow, Issue, IssueKind, Operation, Route,
    SecurityEnvironment, SinkKind,
};
use crate::semantic::Project;
use crate::{
    Declaration, FieldKind, FieldRef, Primitive, QualifiedName, TypeRef,
};

/// A deployment-declared read followed by a write without conversion.
/// The deployment revision must include this contract. No grant is issued.
#[derive(Clone, Debug)]
pub struct FieldCopy {
    /// Exact versioned source field.
    pub input: FieldRef,
    /// Exact versioned destination field.
    pub output: FieldRef,
    /// Registered internal destination.
    pub destination: QualifiedName,
    /// Authorized purpose required at both ends.
    pub purpose: QualifiedName,
    /// Required common representation.
    pub encoding: CanonicalScalar,
}

impl FieldCopy {
    pub(super) fn check(
        &self,
        project: &Project,
        environment: &SecurityEnvironment,
        routes: &BTreeMap<Route, Descriptor>,
    ) -> Result<(), Issue> {
        let issue = |kind, message| {
            Issue::new(kind, Some(self.output.clone().into()), message)
        };
        let invalid =
            || issue(IssueKind::InvalidTarget, "Incompatible scalar copy");
        let input = scalar(project, &self.input).ok_or_else(invalid)?;
        let output = scalar(project, &self.output).ok_or_else(invalid)?;
        if input != output || input.1 != self.encoding {
            return Err(invalid());
        }
        let missing =
            || issue(IssueKind::MissingRoute, "Incomplete copy route");
        let read = routes
            .get(&Route::new(self.input.clone(), Operation::Read))
            .ok_or_else(missing)?;
        let write = routes
            .get(&Route::new(self.output.clone(), Operation::Write))
            .ok_or_else(missing)?;
        let sink = environment
            .sinks
            .get(&self.destination)
            .ok_or_else(missing)?;
        let admits =
            |flow: &Flow| sink.admits(flow, &self.destination, &self.purpose);
        let mut observed = read
            .flow()
            .join(read.control_flow())
            .join(write.control_flow());
        for route in read.dependencies().union(write.dependencies()) {
            let dependency = routes.get(route).ok_or_else(missing)?;
            if route.operation != Operation::Read {
                return Err(invalid());
            }
            observed = observed
                .join(dependency.flow())
                .join(dependency.control_flow());
        }
        if sink.kind != SinkKind::Internal ||
            !write.flow().dominates(&observed) ||
            !admits(&observed) ||
            !admits(write.flow())
        {
            return Err(issue(
                IssueKind::InvalidFlow,
                "Static copy violates the storage or sink contract",
            ));
        }
        Ok(())
    }
}

fn scalar<'a>(
    project: &'a Project,
    reference: &FieldRef,
) -> Option<(&'a TypeRef, CanonicalScalar)> {
    let fields = match declaration(project, &reference.owner)? {
        Declaration::Entity(entity) => &entity.fields,
        Declaration::Relation(relation) => &relation.fields,
        _ => return None,
    };
    let FieldKind::Value(value) = &fields.get(reference.name.as_str())?.kind
    else {
        return None;
    };
    let mut ty = value;
    for _ in 0..=project.symbols().len() {
        match ty {
            TypeRef::Primitive(Primitive::String) => {
                return Some((ty, CanonicalScalar::Utf8));
            },
            TypeRef::Primitive(Primitive::Bool) => {
                return Some((ty, CanonicalScalar::Boolean));
            },
            TypeRef::Named(name) => match declaration(project, name)? {
                Declaration::TypeAlias(alias) => ty = &alias.target,
                Declaration::Enum(_) => {
                    return Some((ty, CanonicalScalar::Variant));
                },
                _ => return None,
            },
            _ => return None,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::semantic::{Environment, analyze_project};
    use crate::syntax::parse_source;
    use crate::{ExternalTypeRegistry, ModuleVersion, Version};

    #[test]
    fn resolves_only_exact_stored_scalar_fields()
    -> Result<(), Box<dyn std::error::Error>> {
        let source = parse_source(
            "copy.gol",
            r#"
            ontology fixture.copy version "1.0.0" {
                type Alias = String;
                enum Flag { On, Off }
                struct Container { field text: String; }
                entity Device {
                    key id: String;
                    field name: Alias;
                    field flag: Flag;
                    field nested: Container;
                }
                relation Link {
                    role source: Device [1..1];
                    role target: Device [1..1];
                    field active: bool;
                }
            }
        "#,
        )?;
        let registry = ExternalTypeRegistry::default();
        let project =
            analyze_project(&[source], &Environment::new(&registry))?;
        let module =
            ModuleVersion::new("fixture.copy".parse()?, Version::new(1, 0, 0));
        for (owner, field, expected) in [
            ("Device", "name", Some(CanonicalScalar::Utf8)),
            ("Device", "flag", Some(CanonicalScalar::Variant)),
            ("Link", "active", Some(CanonicalScalar::Boolean)),
            ("Device", "id", None),
            ("Device", "nested", None),
            ("Device", "unknown", None),
            ("Container", "text", None),
        ] {
            let input = FieldRef::new(
                module.reference(owner.parse()?),
                field.parse()?,
            );
            assert_eq!(
                scalar(&project, &input).map(|(_, encoding)| encoding),
                expected
            );
        }
        Ok(())
    }
}
