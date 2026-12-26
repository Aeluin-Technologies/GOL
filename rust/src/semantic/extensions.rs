//! Check nested profiles after resolving the enclosing nominal universe.

use super::diagnostic::{CheckedResult, Code, Diagnostic};
use super::index::Index;
use super::ir::Project;

#[cfg(not(feature = "archive"))]
pub(super) fn check(index: &Index<'_>, _: &mut Project) -> CheckedResult<()> {
    for module in index.modules.values() {
        if let Some(block) = module.ast.value.extensions.first() {
            return Err(Diagnostic::new(
                module.file,
                block.span,
                Code::UnsupportedSemanticConstruct,
                "Knowledge profiles require archive support",
            ));
        }
    }
    Ok(())
}

#[cfg(feature = "archive")]
use super::index::Module;
#[cfg(feature = "archive")]
use crate::{
    Name, SymbolKind, SymbolRef,
    syntax::{Extension, Node},
};

#[cfg(feature = "archive")]
struct Block<'a> {
    module: &'a Module<'a>,
    node: &'a Node<Extension<'a>>,
    anchor: SymbolRef,
    name: Name,
}

#[cfg(feature = "archive")]
impl<'a> Block<'a> {
    fn resolve(
        index: &Index<'a>,
        module: &'a Module<'a>,
        node: &'a Node<Extension<'a>>,
    ) -> CheckedResult<Self> {
        let invalid = || {
            Diagnostic::new(
                module.file,
                node.span,
                Code::InvalidSecurityTarget,
                "Expected a unique profile and a local entity or relation anchor",
            )
        };
        let anchor = module
            .exports
            .get(node.value.anchor.value)
            .filter(|key| {
                index.items.get(*key).is_some_and(|item| {
                    matches!(
                        item.kind,
                        SymbolKind::Entity | SymbolKind::Relation
                    )
                })
            })
            .ok_or_else(invalid)?
            .clone();
        let name: Name =
            node.value.name.value.parse().map_err(|_| invalid())?;
        if name.as_str().len() > 255 ||
            module.exports.contains_key(name.as_str())
        {
            return Err(invalid());
        }
        Ok(Self {
            module,
            node,
            anchor,
            name,
        })
    }

    fn error(&self, message: &'static str) -> Diagnostic {
        Diagnostic::new(
            self.module.file,
            self.node.span,
            Code::TypeMismatch,
            message,
        )
    }

    fn store(
        &self,
        project: &mut Project,
        bytes: Vec<u8>,
        total: &mut usize,
    ) -> CheckedResult<()> {
        *total = total
            .checked_add(bytes.len())
            .filter(|n| *n <= 8 * 1024 * 1024)
            .ok_or_else(|| self.error("Knowledge profile budget exceeded"))?;
        project
            .extensions
            .insert((self.anchor.clone(), self.name.clone()), bytes);
        Ok(())
    }
}

#[cfg(feature = "archive")]
pub(super) fn check(
    index: &Index<'_>,
    project: &mut Project,
) -> CheckedResult<()> {
    use std::collections::BTreeSet;
    let mut names = BTreeSet::new();
    let mut budget = 0usize;
    let mut types = None;
    let mut plan = None;
    for module in index.modules.values() {
        for node in &module.ast.value.extensions {
            let item = Block::resolve(index, module, node)?;
            if !names.insert(module.stamp.reference(item.name.clone())) ||
                names.len() > 64
            {
                return Err(
                    item.error("Duplicate profile name or too many profiles")
                );
            }
            match node.value.profile.value {
                "sparse_rules" => {
                    let body = node.value.body;
                    budget = budget
                        .checked_add(body.len())
                        .filter(|n| *n <= 8 * 1024 * 1024)
                        .ok_or_else(|| {
                            item.error("Knowledge profile budget exceeded")
                        })?;
                    let program = crate::rules::SparseProgram::compile(body)
                        .map_err(|_| {
                        item.error("Invalid sparse rule program")
                    })?;
                    project
                        .sparse_programs
                        .insert((item.anchor, item.name), program);
                },
                "rules" => {
                    let bytes =
                        crate::rules::Program::compile(node.value.body)
                            .and_then(|program| program.canonical_bytes())
                            .map_err(|_| {
                                item.error(
                                    "Invalid or excessive finite rule program",
                                )
                            })?;
                    item.store(project, bytes, &mut budget)?;
                },
                "types" if types.is_none() => types = Some(item),
                "composition" if plan.is_none() => plan = Some(item),
                _ => {
                    return Err(item.error(
                        "One global type universe and action plan per project",
                    ));
                },
            }
        }
    }
    if let Some(item) = &types {
        let invalid =
            || item.error("Invalid type profile or enclosing module mismatch");
        let schema = crate::shapes::Schema::compile(item.node.value.body)
            .map_err(|_| invalid())?;
        if schema.module() != &item.module.stamp {
            return Err(invalid());
        }
        item.store(
            project,
            schema.canonical_bytes().map_err(|_| invalid())?,
            &mut budget,
        )?;
        project.shapes_anchor = Some(item.anchor.clone());
        project.shapes = Some(schema);
    }
    if let Some(item) = plan {
        if types.as_ref().is_some_and(|t| t.anchor != item.anchor) {
            return Err(item.error("The plan and its type universe must share the same security owner"));
        }
        let invalid = || item.error("Invalid global action composition");
        let graph = crate::composition::Plan::compile(
            item.node.value.body,
            project.shapes.as_ref(),
        )
        .map_err(|_| invalid())?;
        let bytes = graph.canonical_bytes().map_err(|_| invalid())?;
        let schema = types.map(|t| t.name);
        let mut frame =
            crate::archive::encode(&schema).map_err(|_| invalid())?;
        frame.push(0);
        frame.extend_from_slice(&bytes);
        item.store(project, frame, &mut budget)?;
        project.composition_anchor = Some(item.anchor);
        project.composition = Some(graph);
    }
    Ok(())
}
