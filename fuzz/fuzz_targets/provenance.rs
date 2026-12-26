#![no_main]

use galadril_ontology::provenance::{Manifest, Scope};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(scope) = Scope::new(b"tenant", b"v1", b"effect") else {
        return;
    };
    if let Ok(parsed) = Manifest::parse(scope, data) {
        assert_eq!(parsed.encode(), data);
    }
    if let Ok(root) = Manifest::build(scope, data) {
        let mut wire = root.encode();
        if let Some((index, rest)) = data.split_first() &&
            let Some(byte) = wire.get_mut(usize::from(*index))
        {
            *byte ^= rest.first().copied().unwrap_or(1);
        }
        if let Ok(parsed) = Manifest::parse(scope, &wire) {
            let mut reader = parsed.reader();
            for page in data.chunks(32768) {
                if reader.push(page).is_err() {
                    assert!(reader.finish().is_err());
                    return;
                }
            }
            if let Ok(recovered) = reader.finish() {
                assert_eq!(recovered, data);
                assert_eq!(root, parsed);
            }
        }
    }
});
