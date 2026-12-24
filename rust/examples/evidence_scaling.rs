//! Single-threaded in-memory page transport benchmark with exact replay.

use std::collections::BTreeMap;
use std::time::Instant;

use galadril_ontology::provenance::{Manifest, Scope};
use sha2::{Digest, Sha256};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let scope = Scope::new(b"benchmark", b"v1", b"synthetic-route")?;
    println!("rows,distinct,raw,root,stored,iteration,issue_ns,replay_ns");
    for rows in [256_u32, 4095, 4096, 4097, 8192, 16384] {
        for distinct in [false, true] {
            let mut raw = Vec::new();
            for index in 0..rows {
                let key = if distinct { index } else { index % 256 };
                raw.extend(Sha256::digest(key.to_be_bytes()));
            }
            for iteration in 0..=100 {
                let start = Instant::now();
                let root = Manifest::build(scope, &raw)?;
                let pages = root
                    .pages(&raw)?
                    .map(|(id, bytes)| (id, bytes.to_vec()))
                    .collect::<BTreeMap<_, _>>();
                let wire = root.encode();
                let issue = start.elapsed().as_nanos();
                let start = Instant::now();
                let parsed = Manifest::parse(scope, &wire)?;
                let mut reader = parsed.reader();
                while let Some(id) = reader.next_id() {
                    reader.push(pages.get(&id).ok_or("missing page")?)?;
                }
                let recovered = reader.finish()?;
                let replay = start.elapsed().as_nanos();
                assert_eq!(recovered, raw);
                let stored: usize = pages.values().map(Vec::len).sum();
                println!(
                    "{rows},{distinct},{},{},{stored},{iteration},{issue},{replay}",
                    raw.len(),
                    wire.len()
                );
            }
        }
    }
    Ok(())
}
