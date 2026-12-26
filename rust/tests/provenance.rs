//! Exercise page identity independently from the host's authentication.
#![cfg(feature = "archive")]

use galadril_ontology::provenance::{Manifest, Scope};

#[test]
fn scoped_manifest_reconstructs_only_complete_ordered_evidence()
-> Result<(), Box<dyn std::error::Error>> {
    let scope = Scope::new(b"tenant-a", b"v1", b"command")?;
    let payload: Vec<u8> = (0..=u8::MAX).cycle().take(131_073).collect();
    let manifest = Manifest::build(scope, &payload)?;
    let wire = manifest.encode();
    assert!(wire.len() < 1024);
    for other in [
        Scope::new(b"tenant-b", b"v1", b"command")?,
        Scope::new(b"tenant-a", b"v2", b"command")?,
        Scope::new(b"tenant-a", b"v1", b"effect")?,
    ] {
        assert!(Manifest::parse(other, &wire).is_err());
    }
    let parsed = Manifest::parse(scope, &wire)?;
    let mut reader = parsed.reader();
    assert!(parsed.reader().finish().is_err());
    for (id, page) in parsed.pages(&payload)? {
        assert_eq!(reader.next_id(), Some(id));
        let mut corrupt = page.to_vec();
        if let Some(first) = corrupt.first_mut() {
            *first ^= 1;
        }
        assert!(parsed.reader().push(&corrupt).is_err());
        reader.push(page)?;
    }
    assert!(reader.next_id().is_none());
    assert_eq!(reader.finish()?, payload);
    Ok(())
}

#[test]
fn malformed_frames_cannot_amplify_work()
-> Result<(), Box<dyn std::error::Error>> {
    let scope = Scope::new(b"a", b"bc", b"d")?;
    assert_ne!(scope, Scope::new(b"ab", b"c", b"d")?);
    assert!(Scope::new(b"", b"v", b"d").is_err());
    assert!(Manifest::build(scope, &[]).is_err());
    assert!(Manifest::build(scope, &vec![0; 8 * 1024 * 1024 + 1]).is_err());
    let data = vec![1; 65_537];
    let manifest = Manifest::build(scope, &data)?;
    assert!(manifest.pages(&vec![2; data.len()]).is_err());
    let mut wire = manifest.encode();
    for i in 0..wire.len() {
        assert!(
            Manifest::parse(scope, wire.get(..i).ok_or("prefix")?).is_err()
        );
    }
    wire.push(0);
    assert!(Manifest::parse(scope, &wire).is_err());
    Ok(())
}

#[test]
fn order_and_failure_are_sticky() -> Result<(), Box<dyn std::error::Error>> {
    let scope = Scope::new(b"a", b"v1", b"test")?;
    let mut payload = vec![1; 32768];
    payload.extend(vec![2; 32768]);
    let manifest = Manifest::build(scope, &payload)?;
    let (a, b) = payload.split_at_checked(32768).ok_or("short payload")?;
    let mut reader = manifest.reader();
    assert!(reader.push(b).is_err());
    assert!(reader.push(a).is_err());
    assert!(reader.finish().is_err());
    let mut reader = manifest.reader();
    reader.push(a)?;
    reader.push(b)?;
    assert!(reader.push(&[]).is_err());
    assert!(reader.finish().is_err());
    Ok(())
}

#[test]
fn boundary_round_trips() -> Result<(), Box<dyn std::error::Error>> {
    let scope = Scope::new(b"a", b"v1", b"boundary")?;
    for size in [1, 32767, 32768, 32769, 65535, 65536, 65537, 8 * 1024 * 1024]
    {
        let data = vec![3; size];
        let wire = Manifest::build(scope, &data)?.encode();
        assert_eq!(wire.len(), 41 + 32 * size.div_ceil(32768));
        let root = Manifest::parse(scope, &wire)?;
        let mut reader = root.reader();
        for page in data.chunks(32768) {
            reader.push(page)?;
        }
        assert_eq!(reader.finish()?, data);
    }
    Ok(())
}

#[test]
fn frozen_v1_manifest_matches_independent_sha256_vector()
-> Result<(), Box<dyn std::error::Error>> {
    let scope = Scope::new(b"t", b"r", b"v")?;
    let expected = [
        71, 79, 76, 80, 1, 124, 234, 133, 185, 88, 139, 243, 33, 1, 30, 61, 3,
        185, 228, 241, 182, 4, 53, 135, 74, 201, 11, 132, 194, 186, 57, 197,
        225, 106, 129, 239, 205, 0, 0, 0, 3, 176, 12, 248, 234, 169, 247, 3,
        111, 182, 240, 94, 254, 247, 90, 109, 221, 135, 106, 146, 5, 84, 89,
        172, 92, 55, 170, 141, 64, 203, 204, 62, 42,
    ];
    assert_eq!(Manifest::build(scope, b"abc")?.encode(), expected);
    let parsed = Manifest::parse(scope, &expected)?;
    let mut reader = parsed.reader();
    reader.push(b"abc")?;
    assert_eq!(reader.finish()?, b"abc");
    Ok(())
}
