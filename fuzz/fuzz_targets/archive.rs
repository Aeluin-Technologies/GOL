#![no_main]

use galadril_ontology::archive::{ArchivePin, ArchiveReader};
use libfuzzer_sys::fuzz_target;
use sha2::{Digest, Sha256};

fuzz_target!(|bytes: &[u8]| {
    if bytes.len() >= 8 && golc_wire::block_buffer_has_identifier(bytes) {
        let _verified = golc_wire::root_as_block(bytes);
    }
    if let Some(header) = bytes.get(..64) {
        // Only the harness self-pins to reach structural checks.
        let pin = ArchivePin(Sha256::digest(header).into());
        drop(ArchiveReader::open(bytes, pin));
    }
});
