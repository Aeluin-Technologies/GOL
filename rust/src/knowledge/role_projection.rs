//! Role positions belong to the immutable relation, including shared targets.

use super::{Dependency, Gate, Partition, RoleManifest, RolePin};
use crate::authorization::{Clearance, Computation, Flow};
use crate::connection::{Connection, Stage};
use crate::instance::{
    DefinitionPin, Instance, InstanceBody, InstanceReference, Validated,
};
use crate::{
    Cardinality, Classification, Declaration, Entity, ModuleVersion, Ontology,
    Relation, Role, Version,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn record(id: u8, symbol: &str, kind: &str) -> Instance {
    Instance {
        tenant_id: "tenant".into(),
        workspace_id: "workspace".into(),
        installation_id: "one".into(),
        actor_id: "writer".into(),
        instance_id: format!("00000000-0000-0000-0000-{id:012}"),
        revision: 7,
        state: "active".into(),
        body: InstanceBody::default(),
        definition: DefinitionPin {
            ontology_id: "bank".into(),
            module_version: "1.0.0".into(),
            source_revision: "r1".into(),
            generation: "a".repeat(32),
            sha256: "f".repeat(64),
            symbol: symbol.into(),
            kind: kind.into(),
        },
    }
}

#[test]
fn rejects_stale_target_and_preserves_cross_role_identity() -> TestResult {
    let partition = Partition::new([1; 32], [2; 32])?;
    let sink = Flow::new(Classification::Restricted);
    let auth = Dependency::new(
        partition,
        [3; 32],
        Flow::new(Classification::Public),
    )?;
    let protected = Dependency::new(partition, [4; 32], sink.clone())?;
    let gate = Gate {
        control: &auth,
        sink: &sink,
        route: &Connection {
            purpose: "audit".parse()?,
            destination: "lab".parse()?,
        },
    };
    let mut schema = Ontology::new(ModuleVersion::new(
        "bank".parse()?,
        Version::new(1, 0, 0),
    ));
    let person = schema.module().reference("Person".parse()?);
    schema
        .declare("Person".parse()?, Declaration::Entity(Entity::default()))?;
    let mut relation = Relation::default();
    for (name, min) in [("buyer", 1), ("seller", 1), ("witness", 0)] {
        relation.roles.insert(
            name.parse()?,
            Role::new(person.clone(), Cardinality::new(min, Some(2))?),
        )?;
    }
    schema.declare("Sale".parse()?, Declaration::Relation(relation))?;
    let mut sale = record(1, "Sale", "relation");
    let alice = record(2, "Person", "entity");
    let bob = record(3, "Person", "entity");
    let mut checked = Validated {
        business_key: None,
        references: Vec::new(),
    };
    for (member, target) in
        [("buyer", &bob), ("buyer", &alice), ("seller", &alice)]
    {
        sale.body
            .roles
            .entry(member.into())
            .or_default()
            .push(target.instance_id.clone());
        checked.references.push(InstanceReference {
            member: member.into(),
            instance_id: target.instance_id.clone(),
            target: person.clone(),
        });
    }
    let pins = [
        RolePin {
            member: "buyer",
            ordinal: 0,
            target_id: &bob.instance_id,
            revision: 7,
            dependency: &auth,
        },
        RolePin {
            member: "buyer",
            ordinal: 1,
            target_id: &alice.instance_id,
            revision: 7,
            dependency: &protected,
        },
        RolePin {
            member: "seller",
            ordinal: 0,
            target_id: &alice.instance_id,
            revision: 7,
            dependency: &auth,
        },
    ];
    let manifest = RoleManifest {
        schema: &schema,
        relation: &sale,
        validated: &checked,
        pins: &pins,
        seal: &auth,
    };
    let fresh = || {
        Computation::from_inputs(
            Clearance::new(Classification::Restricted),
            Flow::new(Classification::Public),
        )
    };
    let mut stale = alice.clone();
    stale.revision = 8;
    let mut failed = fresh()?;
    assert!(
        gate.project_roles(
            &mut failed,
            &manifest,
            &[&bob, &stale, &alice],
            |_, _| Some(partition)
        )
        .is_err()
    );
    assert!(failed.current_label().is_err());
    let [first, second, last] = pins;
    let mixed = [
        first,
        RolePin {
            revision: 8,
            ..second
        },
        last,
    ];
    assert!(
        gate.project_roles(
            &mut fresh()?,
            &RoleManifest {
                pins: &mixed,
                ..manifest
            },
            &[&bob, &stale, &alice],
            |_, _| Some(partition)
        )
        .is_err()
    );
    let targets = [&bob, &alice, &alice];
    let wrong_order = [second, first, last];
    let changed = [
        RolePin {
            ordinal: 1,
            ..first
        },
        second,
        last,
    ];
    let mut field = sale.clone();
    field
        .body
        .fields
        .insert("buyer".into(), serde_json::Value::Null);
    let mut missing = sale.clone();
    missing.body.roles.remove("seller");
    let mut bad_ref = checked.clone();
    bad_ref
        .references
        .first_mut()
        .ok_or("missing buyer")?
        .member = "field".into();
    for invalid in [
        RoleManifest {
            pins: &wrong_order,
            ..manifest
        },
        RoleManifest {
            pins: &changed,
            ..manifest
        },
        RoleManifest {
            relation: &field,
            ..manifest
        },
        RoleManifest {
            relation: &missing,
            ..manifest
        },
        RoleManifest {
            validated: &bad_ref,
            ..manifest
        },
    ] {
        let mut denied = fresh()?;
        assert!(
            gate.project_roles(&mut denied, &invalid, &targets, |_, _| Some(
                partition
            ))
            .is_err()
        );
        assert!(denied.current_label().is_err());
    }
    let mut other_workspace = alice.clone();
    other_workspace.workspace_id = "other".into();
    let mut retired = alice.clone();
    retired.state = "retired".into();
    let mut drift = alice.clone();
    drift.definition.generation = "1".repeat(32);
    for substitute in [&bob, &other_workspace, &retired, &drift] {
        assert!(
            gate.project_roles(
                &mut fresh()?,
                &manifest,
                &[&bob, substitute, &alice],
                |_, _| Some(partition)
            )
            .is_err()
        );
    }
    let mut revoked = fresh()?;
    assert!(
        gate.project_roles(&mut revoked, &manifest, &targets, |stage, _| {
            (stage == Stage::Read).then_some(partition)
        })
        .is_err()
    );
    assert!(revoked.current_label().is_err());

    let mut stages = Vec::new();
    let result = gate.project_roles(
        &mut fresh()?,
        &manifest,
        &targets,
        |stage, obligations| {
            assert!(obligations.contains(&[4; 32]));
            stages.push(stage);
            Some(partition)
        },
    )?;
    assert_eq!(stages, [Stage::Read, Stage::Release]);
    assert_eq!(result.label(), &sink);
    let projected = result
        .value()
        .iter()
        .map(|r| (r.member(), r.ordinal(), r.target_id()))
        .collect::<Vec<_>>();
    assert_eq!(
        projected,
        [
            ("buyer", 0, bob.instance_id.as_str()),
            ("buyer", 1, alice.instance_id.as_str()),
            ("seller", 0, alice.instance_id.as_str())
        ]
    );
    Ok(())
}
