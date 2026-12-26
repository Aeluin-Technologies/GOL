//! Parser-free downgrade and cache regression tests.

use super::builder::Writer;
use super::container::{AUTHORITY, Content};
use super::{
    ArchiveError, ArchiveExpectation, ArchivePin, ArchiveReader,
    DefinitionCache, MinimumProfile, RangeReader,
};

type Test = Result<(), Box<dyn std::error::Error>>;

pub(super) fn fixture(
    content: Content,
) -> Result<(Vec<u8>, ArchivePin), ArchiveError> {
    let revision = serde_json::json!({
        "version": {"name": "demo.reader", "version": "1.0.0"},
        "sha256": ([0_u8; 32])
    });
    let authority = serde_json::json!({
        "versions": {
            "ontologies": [], "contract": revision, "bridge": revision,
            "cedar": revision, "relationship_schema": revision, "ifc": "1.0.0"
        },
        "fragments": ["entity User;"],
        "policies": {"templates": {}, "staticPolicies": {}, "templateLinks": []},
        "principal": "User", "sinks": {}
    });
    let mut writer = Writer::new();
    writer.add(
        golc_wire::Kind::Authority,
        AUTHORITY.into(),
        &super::encode(&authority)?,
    )?;
    writer.finish(content)
}

#[tokio::test]
async fn warm_cache_rejects_independently_required_p2() -> Test {
    let (bytes, pin) = fixture(Content::Knowledge)?;
    let cache = DefinitionCache::default();
    ArchiveReader::open_cached(bytes.as_slice(), pin, &cache).await?;
    // The host now requires P2 for the same valid, freshly pinned bytes.
    let expected = ArchiveExpectation {
        pin,
        minimum_profile: MinimumProfile::P2,
    };
    let result =
        ArchiveReader::open_cached(bytes.as_slice(), expected, &cache).await;
    assert!(matches!(result, Err(ArchiveError::Version)));
    Ok(())
}

struct HeaderOnly<'a>(&'a [u8]);

impl RangeReader for HeaderOnly<'_> {
    fn length(&self) -> std::io::Result<u64> {
        self.0.length()
    }

    fn read_exact_at(
        &self,
        offset: u64,
        buffer: &mut [u8],
    ) -> std::io::Result<()> {
        if offset != 0 || buffer.len() != super::container::HEADER_LEN {
            return Err(std::io::Error::other("unexpected directory read"));
        }
        self.0.read_exact_at(offset, buffer)
    }
}

#[tokio::test]
async fn cold_refusal_precedes_directory_and_authority_reads() -> Test {
    for (content, matched, swapped) in [
        (
            Content::Definitions,
            MinimumProfile::Definitions,
            MinimumProfile::Knowledge,
        ),
        (
            Content::Knowledge,
            MinimumProfile::Knowledge,
            MinimumProfile::Definitions,
        ),
    ] {
        let (bytes, pin) = fixture(content)?;
        let expected = ArchiveExpectation {
            pin,
            minimum_profile: matched,
        };
        ArchiveReader::open(bytes.as_slice(), expected)?;
        ArchiveReader::open_async(bytes.as_slice(), expected).await?;
        for minimum_profile in [
            swapped,
            MinimumProfile::P2,
            MinimumProfile::Revision,
            MinimumProfile::Snapshot,
        ] {
            let mismatch = ArchiveExpectation {
                pin,
                minimum_profile,
            };
            assert!(matches!(
                ArchiveReader::open(HeaderOnly(&bytes), mismatch),
                Err(ArchiveError::Version)
            ));
            assert!(matches!(
                ArchiveReader::open_async(HeaderOnly(&bytes), mismatch).await,
                Err(ArchiveError::Version)
            ));
        }
        let wrong_pin = ArchiveExpectation {
            pin: ArchivePin([0; 32]),
            ..expected
        };
        assert!(matches!(
            ArchiveReader::open(bytes.as_slice(), wrong_pin),
            Err(ArchiveError::Invalid)
        ));
    }
    Ok(())
}

#[tokio::test]
async fn cache_separates_requirements_and_retains_valid_entries_on_refusal()
-> Test {
    use std::sync::Arc;
    let (bytes, pin) = fixture(Content::Definitions)?;
    let cache = DefinitionCache::default();
    let legacy = cache.select(pin.into())?;
    let exact = ArchiveExpectation {
        pin,
        minimum_profile: MinimumProfile::Definitions,
    };
    let admitted = cache.select(exact)?;
    ArchiveReader::open_cached(bytes.as_slice(), exact, &cache).await?;
    assert!(!Arc::ptr_eq(&legacy, &admitted));
    let stronger = ArchiveExpectation {
        pin,
        minimum_profile: MinimumProfile::P2,
    };
    assert!(matches!(
        ArchiveReader::open_cached(HeaderOnly(&bytes), stronger, &cache).await,
        Err(ArchiveError::Version)
    ));
    ArchiveReader::open_cached(bytes.as_slice(), exact, &cache).await?;
    assert!(Arc::ptr_eq(&admitted, &cache.select(exact)?));
    Ok(())
}

#[tokio::test]
async fn instance_profile_is_checked_before_manifest_lookup() -> Test {
    use super::instances::{ArchiveScope, InstanceReader};

    let scope = ArchiveScope {
        tenant: "tenant".into(),
        workspace: "workspace".into(),
        installation: "installation".into(),
        owner_id: "owner".into(),
        capability_id: "demo.catalog".into(),
    };
    for (content, matched, swapped) in [
        (
            Content::Revision,
            MinimumProfile::Revision,
            MinimumProfile::Snapshot,
        ),
        (
            Content::Snapshot,
            MinimumProfile::Snapshot,
            MinimumProfile::Revision,
        ),
    ] {
        let manifest = serde_json::json!({
            "scope": scope, "ontology_id": "demo.catalog",
            "module_version": "1.0.0", "source_revision": "a".repeat(40),
            "generation": "a".repeat(32), "sha256": "b".repeat(64)
        });
        let mut writer = Writer::new();
        writer.add(
            golc_wire::Kind::Module,
            "instance-manifest".into(),
            &super::encode(&manifest)?,
        )?;
        let (bytes, pin) = writer.finish(content)?;
        let exact = ArchiveExpectation {
            pin,
            minimum_profile: matched,
        };
        let reader =
            InstanceReader::open(bytes.as_slice(), exact, &scope).await?;
        assert_eq!(reader.is_snapshot(), matched == MinimumProfile::Snapshot);
        for minimum_profile in [
            swapped,
            MinimumProfile::P2,
            MinimumProfile::Knowledge,
            MinimumProfile::Definitions,
        ] {
            let mismatch = ArchiveExpectation {
                pin,
                minimum_profile,
            };
            assert!(matches!(
                InstanceReader::open(HeaderOnly(&bytes), mismatch, &scope)
                    .await,
                Err(ArchiveError::Version)
            ));
        }
    }
    Ok(())
}

#[test]
fn refreshed_pins_cannot_upgrade_a_legacy_header() -> Test {
    use super::container::{HEADER_LEN, digest};
    let (mut bytes, _) = fixture(Content::Knowledge)?;
    for version in [0_u32, 1, 2, 3, u32::MAX] {
        for kind in [0_u32, 1, 2, 3, 4, u32::MAX] {
            bytes
                .get_mut(4..8)
                .ok_or("missing version")?
                .copy_from_slice(&version.to_le_bytes());
            bytes
                .get_mut(28..32)
                .ok_or("missing kind")?
                .copy_from_slice(&kind.to_le_bytes());
            let pin = ArchivePin(digest(
                bytes.get(..HEADER_LEN).ok_or("missing header")?,
            ));
            let expected = ArchiveExpectation {
                pin,
                minimum_profile: MinimumProfile::P2,
            };
            assert!(matches!(
                ArchiveReader::open(HeaderOnly(&bytes), expected),
                Err(ArchiveError::Version)
            ));
            if !matches!((version, kind), (1, 0..=2) | (2, 3)) {
                assert!(matches!(
                    ArchiveReader::open(HeaderOnly(&bytes), pin),
                    Err(ArchiveError::Version)
                ));
            }
        }
    }
    Ok(())
}
