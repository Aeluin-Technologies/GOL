//! Propagate IFC requirements over declarations and known control inputs.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::compiler::{Issue, IssueKind};
use super::contract::{Operation, Route, owner};
use super::environment::SecurityEnvironment;
use super::flow::Flow;
use crate::semantic::{
    DependencyKind, DependencyTarget, EffectPath, Project, Value,
    expression_dependencies,
};
use crate::{
    Declaration, Effect, FieldKind, FieldRef, Reference, SymbolRef, TypeRef,
};

pub(super) type Edges = BTreeMap<Route, BTreeSet<Route>>;

pub(super) struct Propagation {
    pub flows: BTreeMap<Reference, Flow>,
    pub prerequisites: Edges,
    pub derived: BTreeSet<FieldRef>,
}

pub(super) fn declaration<'a>(
    project: &'a Project,
    symbol: &SymbolRef,
) -> Option<&'a Declaration> {
    project
        .modules()
        .get(symbol.key().ontology())?
        .resolve_local(symbol)
}

pub(super) fn propagate(
    project: &Project,
    environment: &SecurityEnvironment,
) -> Result<Propagation, Issue> {
    let mut result = declared_floors(project, environment)?;
    apply_policy_floors(project, environment, &mut result.flows)?;
    let mut dependents = Dependents::new();
    field_edges(
        project,
        &result.flows,
        &mut dependents,
        &mut result.prerequisites,
    );
    expression_edges(
        project,
        &result.flows,
        &mut dependents,
        &mut result.prerequisites,
    );
    action_edges(project, &mut dependents, &mut result.prerequisites);
    propagate_labels(&mut result.flows, &dependents);
    Ok(result)
}

type Flows = BTreeMap<Reference, Flow>;
type Dependents = BTreeMap<Reference, BTreeSet<Reference>>;

fn declared_floors(
    project: &Project,
    environment: &SecurityEnvironment,
) -> Result<Propagation, Issue> {
    let mut flows = BTreeMap::new();
    let mut derived = BTreeSet::new();
    for reference in project.symbols().keys() {
        let Some(declaration) = declaration(project, reference) else {
            return Err(Issue::new(
                IssueKind::InvalidTarget,
                Some(reference.clone().into()),
                "Missing canonical declaration",
            ));
        };
        if let Declaration::Derive(derive) = declaration {
            derived.insert(derive.target.clone());
        }
        let fields: Vec<_> = match declaration {
            Declaration::Entity(entity) => {
                entity.fields.iter().map(|(name, _)| name).collect()
            },
            Declaration::Relation(relation) => {
                relation.fields.iter().map(|(name, _)| name).collect()
            },
            Declaration::Struct(record) => {
                record.fields.iter().map(|(name, _)| name).collect()
            },
            Declaration::View(view) => {
                view.outputs.iter().map(|(name, _)| name).collect()
            },
            Declaration::Action(_) |
            Declaration::Enum(_) |
            Declaration::TypeAlias(_) |
            Declaration::Attribute(_) => Vec::new(),
            _ => continue,
        };
        let baseline = environment
            .module_floors
            .get(reference.key().ontology())
            .map_or_else(
                || environment.baseline.clone(),
                |floor| environment.baseline.join(floor),
            );
        flows.insert(reference.clone().into(), baseline.clone());
        for name in fields {
            flows.insert(
                FieldRef::new(reference.clone(), name.clone()).into(),
                baseline.clone(),
            );
        }
    }

    Ok(Propagation {
        flows,
        derived,
        prerequisites: Edges::new(),
    })
}

fn apply_policy_floors(
    project: &Project,
    environment: &SecurityEnvironment,
    flows: &mut Flows,
) -> Result<(), Issue> {
    for (target, security) in project.security() {
        if let Some(label) = &security.label {
            let Some(Declaration::IfcLabel(definition)) =
                declaration(project, label)
            else {
                return Err(Issue::new(
                    IssueKind::InvalidFlow,
                    Some(target.clone()),
                    "Unknown IFC label",
                ));
            };
            if definition.integrity.is_some() {
                return Err(Issue::new(
                    IssueKind::InvalidFlow,
                    Some(target.clone()),
                    "Integrity labels require a defined integrity policy",
                ));
            }
            let Some(floor) = flows.get_mut(target) else {
                return Err(Issue::new(
                    IssueKind::InvalidTarget,
                    Some(target.clone()),
                    "Missing protected target",
                ));
            };
            let transfer = project.labels().get(label);
            let mut value = Flow::new(definition.classification);
            value.compartments.clone_from(&definition.compartments);
            value.destinations =
                transfer.and_then(|data| data.destinations.clone());
            value.purposes = transfer.and_then(|data| data.purposes.clone());
            *floor = floor.join(&value);
        }
    }

    for (target, floor) in &environment.target_floors {
        let Some(current) = flows.get_mut(target) else {
            return Err(Issue::new(
                IssueKind::InvalidTarget,
                Some(target.clone()),
                "The IFC floor names an unknown target",
            ));
        };
        *current = current.join(floor);
    }

    Ok(())
}

fn field_edges(
    project: &Project,
    flows: &Flows,
    dependents: &mut Dependents,
    prerequisites: &mut Edges,
) {
    for reference in flows.keys() {
        if let Some(symbol) = nominal_floor(project, reference) {
            let input = Reference::Symbol(symbol.clone());
            if flows.contains_key(&input) {
                edge(dependents, input, reference.clone());
            }
        }
        if let Reference::Field(field) = reference {
            edge(dependents, field.owner.clone().into(), reference.clone());
            if matches!(
                declaration(project, &field.owner),
                Some(Declaration::View(_))
            ) {
                // A filter can leak through the existence of any projected
                // field, so every field inherits the view-wide inputs.
                requires(
                    prerequisites,
                    reference.clone(),
                    Operation::Read,
                    field.owner.clone().into(),
                    Operation::Read,
                );
            }
        }
    }
}

fn expression_edges(
    project: &Project,
    flows: &Flows,
    dependents: &mut Dependents,
    prerequisites: &mut Edges,
) {
    for dependency in project.dependencies() {
        if dependency.kind != DependencyKind::Expression {
            continue;
        }
        let DependencyTarget::Local(input) = &dependency.target else {
            continue;
        };
        if !flows.contains_key(input) {
            continue;
        }
        match declaration(project, &dependency.owner) {
            Some(Declaration::Derive(derive)) => {
                let target = Reference::Field(derive.target.clone());
                if input != &target {
                    edge(dependents, input.clone(), target.clone());
                    requires(
                        prerequisites,
                        target,
                        Operation::Read,
                        input.clone(),
                        Operation::Read,
                    );
                }
            },
            Some(Declaration::View(_)) => {
                let target = dependency.owner.clone().into();
                edge(dependents, input.clone(), target);
                requires(
                    prerequisites,
                    dependency.owner.clone().into(),
                    Operation::Read,
                    input.clone(),
                    Operation::Read,
                );
            },
            Some(Declaration::Action(_)) => {},
            _ => {},
        }
    }
}

fn action_edges(
    project: &Project,
    dependents: &mut Dependents,
    prerequisites: &mut Edges,
) {
    for reference in project.symbols().keys() {
        if let Some(Declaration::Action(action)) =
            declaration(project, reference)
        {
            // A write address is not an observation of its old value.
            // Conditions and intermediate reference hops remain real inputs.
            let mut observations: BTreeSet<_> = action
                .requires
                .iter()
                .chain(&action.ensures)
                .flat_map(|predicate| {
                    predicate.expression.dependencies.iter().cloned()
                })
                .collect();
            for path in project.effects().get(reference).into_iter().flatten()
            {
                match path {
                    EffectPath::Read(value) => {
                        observations.extend(expression_dependencies(value))
                    },
                    EffectPath::Write(value) => {
                        let mut inputs = expression_dependencies(value);
                        if let Value::Field { path, .. } = &value.value &&
                            let Some(last) = path.last()
                        {
                            inputs.remove(&Reference::Field(last.clone()));
                        }
                        observations.extend(inputs);
                    },
                    EffectPath::Emit(_) => {},
                }
            }
            for effect in &action.effects {
                if let Effect::Read(target) = effect {
                    observations.insert(target.clone());
                    if let Reference::Symbol(owner) = target &&
                        let Some(Declaration::Entity(entity)) =
                            declaration(project, owner)
                    {
                        observations.extend(entity.fields.iter().map(
                            |(name, _)| {
                                Reference::Field(FieldRef::new(
                                    owner.clone(),
                                    name.clone(),
                                ))
                            },
                        ));
                    }
                }
                if let Effect::Write(target) = effect {
                    requires(
                        prerequisites,
                        reference.clone().into(),
                        Operation::Execute,
                        target.clone(),
                        Operation::Write,
                    );
                }
            }
            for input in observations {
                edge(dependents, input.clone(), reference.clone().into());
                requires(
                    prerequisites,
                    reference.clone().into(),
                    Operation::Execute,
                    input,
                    Operation::Read,
                );
            }
        }
    }
}

fn propagate_labels(flows: &mut Flows, dependents: &Dependents) {
    // Each update raises confidentiality or narrows a finite release set.
    // Scheduling only affected nodes handles dependency cycles without
    // repeatedly scanning unrelated ontologies.
    let mut pending: VecDeque<_> = flows.keys().cloned().collect();
    let mut queued: BTreeSet<_> = flows.keys().cloned().collect();
    while let Some(source) = pending.pop_front() {
        queued.remove(&source);
        let Some(value) = flows.get(&source).cloned() else {
            continue;
        };
        for target in dependents.get(&source).into_iter().flatten() {
            if let Some(previous) = flows.get_mut(target) &&
                !previous.dominates(&value)
            {
                *previous = previous.join(&value);
                if queued.insert(target.clone()) {
                    pending.push_back(target.clone());
                }
            }
        }
    }
}

enum FieldType<'a> {
    Value(&'a TypeRef),
    Owned(&'a SymbolRef),
}

fn field_type<'a>(
    project: &'a Project,
    field: &FieldRef,
) -> Option<FieldType<'a>> {
    let name = field.name.as_str();
    let fields = match declaration(project, &field.owner)? {
        Declaration::View(view) => {
            return Some(FieldType::Value(&view.outputs.get(name)?.result));
        },
        Declaration::Entity(entity) => &entity.fields,
        Declaration::Relation(relation) => &relation.fields,
        Declaration::Struct(record) => &record.fields,
        _ => return None,
    };
    Some(match &fields.get(name)?.kind {
        FieldKind::Value(ty) | FieldKind::Key(ty) => FieldType::Value(ty),
        FieldKind::OwnedAttribute { attribute, .. } => {
            FieldType::Owned(attribute)
        },
    })
}

/// The name is transparent for representation, but its label is a floor.
/// Each alias contributes one edge so long chains share the worklist.
fn nominal_floor<'a>(
    project: &'a Project,
    reference: &Reference,
) -> Option<&'a SymbolRef> {
    let mut ty = match reference {
        Reference::Field(field) => match field_type(project, field)? {
            FieldType::Owned(attribute) => return Some(attribute),
            FieldType::Value(ty) => ty,
        },
        Reference::Symbol(symbol) => match declaration(project, symbol)? {
            Declaration::TypeAlias(alias) => &alias.target,
            Declaration::Attribute(attribute) => &attribute.value_type,
            _ => return None,
        },
    };
    loop {
        match ty {
            TypeRef::Option(inner) | TypeRef::List { element: inner, .. } => {
                ty = inner
            },
            TypeRef::Named(symbol) => return Some(symbol),
            _ => return None,
        }
    }
}

/// A whole structured value could contain a member with its own label or
/// guard. The current decision profile handles named fields, so it must
/// reject aggregate release until child-level enforcement is available.
pub(super) fn structured_value(project: &Project, field: &FieldRef) -> bool {
    let mut ty = match field_type(project, field) {
        Some(FieldType::Value(ty)) => ty,
        Some(FieldType::Owned(symbol)) => match declaration(project, symbol) {
            Some(Declaration::Attribute(attribute)) => &attribute.value_type,
            _ => return true,
        },
        None => return false,
    };
    loop {
        match ty {
            TypeRef::Option(inner) | TypeRef::List { element: inner, .. } => {
                ty = inner
            },
            TypeRef::Named(symbol) => match declaration(project, symbol) {
                Some(Declaration::TypeAlias(alias)) => ty = &alias.target,
                Some(Declaration::Struct(_)) => return true,
                _ => return false,
            },
            _ => return false,
        }
    }
}

fn edge(
    edges: &mut BTreeMap<Reference, BTreeSet<Reference>>,
    input: Reference,
    output: Reference,
) {
    edges.entry(input).or_default().insert(output);
}

fn requires(
    edges: &mut Edges,
    output: Reference,
    operation: Operation,
    input: Reference,
    check: Operation,
) {
    edges
        .entry(Route::new(output, operation))
        .or_default()
        .insert(Route::new(input, check));
}

/// Converts direct dependency edges to mandatory requests for concrete
/// instances. A transfer carries both read and transfer obligations for
/// dependency values, including values that affect a filter.
pub(super) fn closure(route: &Route, edges: &Edges) -> BTreeSet<Route> {
    let initial = if matches!(
        route.operation,
        Operation::Transfer |
            Operation::Describe |
            Operation::DescribeTransfer
    ) {
        Route::new(route.target.clone(), Operation::Read)
    } else {
        route.clone()
    };
    let mut visited = BTreeSet::from([initial.clone()]);
    let mut required = BTreeSet::new();
    let mut pending = vec![initial];
    while let Some(source) = pending.pop() {
        for target in edges.get(&source).into_iter().flatten() {
            // A repeated symbolic route can still denote another instance.
            // Keep it as a prerequisite while bounding expansion by route.
            required.insert(target.clone());
            if matches!(
                route.operation,
                Operation::Transfer | Operation::DescribeTransfer
            ) && target.operation == Operation::Read
            {
                required.insert(Route::new(
                    target.target.clone(),
                    Operation::Transfer,
                ));
            }
            if visited.insert(target.clone()) {
                pending.push(target.clone());
            }
        }
    }
    required
}

pub(super) fn inherited(route: &Route) -> Option<Route> {
    if matches!(route.target, Reference::Field(_)) {
        Some(Route::new(owner(&route.target).clone(), route.operation))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authorization::AuthorityRevision;
    use crate::semantic::{Environment, analyze_project};
    use crate::syntax::parse_source;
    use crate::{
        Classification, ExternalTypeRegistry, ModuleVersion, Version,
        VersionedName,
    };

    #[test]
    fn owned_attribute_protects_field_and_derived_value()
    -> Result<(), Box<dyn std::error::Error>> {
        let source = parse_source(
            "owned.gol",
            r#"
            ontology fixture.owned version "1.0.0" {
                attribute Subject: String;
                entity Message {
                    owns Subject [1..1];
                    field title: String;
                }
                derive Title on Message.title: String = Subject;
            }
        "#,
        )?;
        let registry = ExternalTypeRegistry::default();
        let project =
            analyze_project(&[source], &Environment::new(&registry))?;
        let module = ModuleVersion::new(
            "fixture.owned".parse()?,
            Version::new(1, 0, 0),
        );
        let pin = AuthorityRevision::new(
            VersionedName::new(
                "fixture.policy".parse()?,
                Version::new(1, 0, 0),
            ),
            [1; 32],
        );
        let mut env =
            SecurityEnvironment::new(pin, Flow::new(Classification::Public));
        let secret = Flow::new(Classification::Restricted);
        env.target_floors.insert(
            module.reference("Subject".parse()?).into(),
            secret.clone(),
        );
        let propagated =
            propagate(&project, &env).map_err(|_| "propagation failed")?;
        for field in ["Subject", "title"] {
            let key = FieldRef::new(
                module.reference("Message".parse()?),
                field.parse()?,
            );
            assert_eq!(
                propagated.flows.get(&Reference::Field(key)),
                Some(&secret)
            );
        }
        Ok(())
    }
}
