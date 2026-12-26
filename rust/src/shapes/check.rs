//! Finite schema construction. No recursive traversal of user-defined types.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    Declarations, Error, Fields, Kind, Layout, Relations, Requirements, Schema,
};
use crate::{Name, knowledge_kernel};

impl Schema {
    pub(super) fn check(&mut self) -> Result<(), Error> {
        self.layouts = materialize(&self.declarations)?;
        let bases = self.direct_bases()?;
        for name in self.layouts.keys() {
            let mut parents = reachable(&bases, name);
            if !parents.insert(name.clone()) {
                return Err(Error::Uninhabited);
            }
            self.supers.insert(name.clone(), parents);
        }
        self.add_covariance()?;
        self.check_members()?;
        self.check_inhabited()?;
        self.requirements = self.propagate()?;
        Ok(())
    }

    fn direct_bases(&self) -> Result<Relations, Error> {
        let mut bases = Relations::new();
        for (name, declaration) in &self.declarations {
            let targets = match &declaration.kind {
                Kind::Refine { base, low, high } => {
                    let Some(Layout::Integer(min, max)) =
                        self.layouts.get(base)
                    else {
                        return Err(Error::Reference);
                    };
                    if !knowledge_kernel::covers(*min, *max, *low, *high) {
                        return Err(Error::Incompatible);
                    }
                    BTreeSet::from([base.clone()])
                },
                Kind::Record {
                    interface,
                    extends,
                    implements,
                    ..
                } => {
                    let mut parents = implements.clone();
                    for contract in implements {
                        self.require_record(contract, true)?;
                    }
                    if let Some(base) = extends {
                        self.require_record(base, *interface)?;
                        parents.insert(base.clone());
                    }
                    parents
                },
                _ => continue,
            };
            bases.insert(name.clone(), targets);
        }
        Ok(bases)
    }

    fn require_record(
        &self,
        name: &Name,
        abstract_type: bool,
    ) -> Result<(), Error> {
        match self.declarations.get(name).map(|d| &d.kind) {
            Some(Kind::Record { interface, .. })
                if *interface == abstract_type =>
            {
                Ok(())
            },
            _ => Err(Error::Reference),
        }
    }

    fn add_covariance(&mut self) -> Result<(), Error> {
        let mut seen = BTreeSet::new();
        let mut instances = Vec::new();
        for (name, declaration) in &self.declarations {
            if let Kind::Instance { template, argument } = &declaration.kind {
                if !seen.insert((template, argument)) {
                    return Err(Error::Duplicate);
                }
                instances.push(name);
            }
        }
        for &source in &instances {
            for &target in &instances {
                if source != target && self.covariant(source, target)? {
                    self.supers
                        .get_mut(source)
                        .ok_or(Error::Reference)?
                        .insert(target.clone());
                }
            }
        }
        Ok(())
    }

    fn instance<'a>(&'a self, name: &Name) -> Option<(&'a Name, &'a Name)> {
        if let Kind::Instance { template, argument } =
            &self.declarations.get(name)?.kind
        {
            Some((template, argument))
        } else {
            None
        }
    }

    fn covariant<'a>(
        &'a self,
        mut left: &'a Name,
        mut right: &'a Name,
    ) -> Result<bool, Error> {
        // Peel equal immutable constructors. Unknown or cyclic arguments can
        // never establish inclusion, even when both applications are cyclic.
        for _ in 0..=self.layouts.len() {
            match (self.instance(left), self.instance(right)) {
                (Some((a, x)), Some((b, y))) if a == b => {
                    left = x;
                    right = y;
                },
                (None, None) => {
                    return Ok(self.assignable(left.as_str(), right.as_str()));
                },
                _ => return Ok(false),
            }
        }
        Err(Error::Uninhabited)
    }

    fn check_members(&self) -> Result<(), Error> {
        for (name, declaration) in &self.declarations {
            match &declaration.kind {
                Kind::Record { fields, .. } => {
                    self.check_fields(fields, None)?;
                    self.check_contracts(name, fields)?;
                },
                Kind::Union(variants) => self.check_fields(variants, None)?,
                Kind::Template {
                    parameter,
                    bound,
                    fields,
                } => {
                    if self.layouts.contains_key(parameter) ||
                        self.declarations.contains_key(parameter) ||
                        !self.layouts.contains_key(bound) ||
                        !fields.values().any(|ty| ty == parameter)
                    {
                        return Err(Error::Reference);
                    }
                    self.check_fields(fields, Some(parameter))?;
                },
                Kind::Instance { template, argument } => {
                    let Kind::Template { bound, .. } =
                        lookup(&self.declarations, template)?
                    else {
                        return Err(Error::Reference);
                    };
                    if !self.assignable(argument.as_str(), bound.as_str()) {
                        return Err(Error::Incompatible);
                    }
                },
                Kind::Refine { .. } => {},
            }
        }
        Ok(())
    }

    fn check_fields(
        &self,
        fields: &Fields,
        parameter: Option<&Name>,
    ) -> Result<(), Error> {
        if fields
            .values()
            .any(|ty| Some(ty) != parameter && !self.layouts.contains_key(ty))
        {
            return Err(Error::Reference);
        }
        Ok(())
    }

    fn check_contracts(
        &self,
        name: &Name,
        fields: &Fields,
    ) -> Result<(), Error> {
        for parent in self.supers.get(name).ok_or(Error::Reference)? {
            let required = self
                .layouts
                .get(parent)
                .and_then(Layout::fields)
                .ok_or(Error::Reference)?;
            for (field, expected) in required {
                let actual = fields.get(field).ok_or(Error::Incompatible)?;
                if !self.assignable(actual.as_str(), expected.as_str()) {
                    return Err(Error::Incompatible);
                }
            }
        }
        Ok(())
    }

    fn check_inhabited(&self) -> Result<(), Error> {
        let mut inhabited = BTreeSet::new();
        loop {
            let before = inhabited.len();
            for (name, layout) in &self.layouts {
                if inhabited.contains(name) {
                    continue;
                }
                let possible = match layout {
                    Layout::Interface(_) => {
                        inhabited.iter().any(|ty: &Name| {
                            self.assignable(ty.as_str(), name.as_str())
                        })
                    },
                    Layout::Record(fields) => {
                        fields.values().all(|ty| inhabited.contains(ty))
                    },
                    Layout::Union(fields) => {
                        fields.values().any(|ty| inhabited.contains(ty))
                    },
                    _ => true,
                };
                if possible {
                    inhabited.insert(name.clone());
                }
            }
            if before == inhabited.len() {
                break;
            }
        }
        if self.layouts.iter().any(|(name, layout)| {
            !matches!(layout, Layout::Interface(_)) &&
                !inhabited.contains(name)
        }) {
            return Err(Error::Uninhabited);
        }
        Ok(())
    }

    fn propagate(&self) -> Result<BTreeMap<Name, Requirements>, Error> {
        let mut graph = Relations::new();
        for (name, layout) in &self.layouts {
            let edges = graph.entry(name.clone()).or_default();
            match layout {
                Layout::Record(fields) |
                Layout::Interface(fields) |
                Layout::Union(fields) => {
                    edges.extend(fields.values().cloned());
                },
                Layout::Integer(_, _) => {
                    edges.extend(
                        self.supers
                            .get(name)
                            .ok_or(Error::Reference)?
                            .iter()
                            .cloned(),
                    );
                },
                _ => {},
            }
            if let Some((template, _)) = self.instance(name) {
                let Kind::Template { bound, .. } =
                    lookup(&self.declarations, template)?
                else {
                    return Err(Error::Reference);
                };
                edges.insert(template.clone());
                edges.insert(bound.clone());
            }
        }
        self.connect_dispatch(&mut graph);
        let mut policies = BTreeMap::new();
        for name in self.layouts.keys() {
            let mut reachable = reachable(&graph, name);
            reachable.insert(name.clone());
            let mut policy = Requirements::default();
            for ty in reachable {
                if let Some(declaration) = self.declarations.get(&ty) &&
                    declaration.policy != Requirements::default()
                {
                    policy = policy.join(&declaration.policy);
                }
            }
            policies.insert(name.clone(), policy);
        }
        Ok(policies)
    }

    fn connect_dispatch(&self, graph: &mut Relations) {
        // Any dispatch can inspect a concrete tag and any declared parent
        // contract. Include both directions to cover implicit control flow.
        for (source, parents) in &self.supers {
            if self.layouts.get(source).and_then(Layout::fields).is_some() {
                for parent in parents {
                    graph
                        .entry(source.clone())
                        .or_default()
                        .insert(parent.clone());
                    graph
                        .entry(parent.clone())
                        .or_default()
                        .insert(source.clone());
                }
            }
        }
    }
}

fn lookup<'a>(
    declarations: &'a Declarations,
    name: &Name,
) -> Result<&'a Kind, Error> {
    declarations
        .get(name)
        .map(|d| &d.kind)
        .ok_or(Error::Reference)
}

fn materialize(
    declarations: &Declarations,
) -> Result<BTreeMap<Name, Layout>, Error> {
    let mut layouts = BTreeMap::new();
    for (spelling, layout) in [
        ("bool", Layout::Boolean),
        ("i64", Layout::Integer(i64::MIN, i64::MAX)),
        ("String", Layout::Text),
    ] {
        if declarations.contains_key(spelling) {
            return Err(Error::Duplicate);
        }
        layouts.insert(spelling.parse().map_err(|_| Error::Syntax)?, layout);
    }
    for (name, declaration) in declarations {
        let layout = match &declaration.kind {
            Kind::Record {
                fields,
                interface: true,
                ..
            } => Layout::Interface(fields.clone()),
            Kind::Record { fields, .. } => Layout::Record(fields.clone()),
            Kind::Union(fields) => Layout::Union(fields.clone()),
            Kind::Refine { low, high, .. } => Layout::Integer(*low, *high),
            Kind::Instance { template, argument } => {
                let Kind::Template {
                    parameter, fields, ..
                } = lookup(declarations, template)?
                else {
                    return Err(Error::Reference);
                };
                let mut concrete = fields.clone();
                for ty in concrete.values_mut() {
                    if ty == parameter {
                        ty.clone_from(argument);
                    }
                }
                Layout::Record(concrete)
            },
            Kind::Template { .. } => continue,
        };
        layouts.insert(name.clone(), layout);
    }
    Ok(layouts)
}

fn reachable(graph: &Relations, start: &Name) -> BTreeSet<Name> {
    let mut todo = vec![start];
    let mut seen = BTreeSet::new();
    while let Some(node) = todo.pop() {
        if let Some(next) = graph.get(node) {
            for target in next {
                if !seen.contains(target) {
                    seen.insert(target.clone());
                    todo.push(target);
                }
            }
        }
    }
    seen
}
