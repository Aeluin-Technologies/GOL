//! Offline validation of exact, untransformed field copies.

use std::collections::BTreeMap;

use super::propagation::declaration;
use super::{
    Descriptor, Flow, Issue, IssueKind, Operation, Route, SecurityEnvironment,
    SinkKind,
};
use crate::semantic::Project;
use crate::{
    Declaration, FieldKind, FieldRef, Primitive, QualifiedName, TypeRef,
};

/// Representation of a scalar before any outer framing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum CanonicalScalar {
    /// UTF-8 bytes preserving the exact scalar sequence.
    Utf8,
    /// One octet, zero or one.
    Boolean,
    /// An exact case-sensitive variant identifier of the nominal enum.
    Variant,
}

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

/// Validated scalar representation. A variant name must additionally
/// belong to the declared enum at the value validation boundary.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Scalar<'a> {
    /// Exact Unicode scalar sequence, without normalization.
    Text(&'a str),
    /// Canonical boolean.
    Boolean(bool),
    /// Syntactically valid nominal variant identifier.
    Variant(crate::Name),
}

impl CanonicalScalar {
    /// Decodes one scalar frame, rejecting alternate or malformed spellings.
    #[must_use]
    pub fn decode(self, bytes: &[u8]) -> Option<Scalar<'_>> {
        match self {
            Self::Utf8 => Some(Scalar::Text(std::str::from_utf8(bytes).ok()?)),
            Self::Boolean => match bytes {
                [0] => Some(Scalar::Boolean(false)),
                [1] => Some(Scalar::Boolean(true)),
                _ => None,
            },
            Self::Variant => Some(Scalar::Variant(
                std::str::from_utf8(bytes).ok()?.parse().ok()?,
            )),
        }
    }
}

impl Scalar<'_> {
    /// Borrows the canonical bytes of the scalar without outer framing.
    #[must_use]
    pub fn encode(&self) -> &[u8] {
        match self {
            Self::Text(text) => text.as_bytes(),
            Self::Boolean(true) => &[1],
            Self::Boolean(false) => &[0],
            Self::Variant(name) => name.as_str().as_bytes(),
        }
    }
}
