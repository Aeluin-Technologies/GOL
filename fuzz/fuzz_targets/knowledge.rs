#![no_main]

use galadril_ontology::composition::Plan;
use galadril_ontology::rules::Program;
use galadril_ontology::shapes::Schema;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    if let Ok(p) = Program::from_bytes(bytes) {
        assert_eq!(p.canonical_bytes().ok().as_deref(), Some(bytes));
    }
    if let Ok(p) = Schema::from_bytes(bytes) {
        assert_eq!(p.canonical_bytes().ok().as_deref(), Some(bytes));
    }
    if let Ok(p) = Plan::from_bytes(bytes, None) {
        assert_eq!(p.canonical_bytes().ok().as_deref(), Some(bytes));
    }
    let Ok(body) = std::str::from_utf8(bytes) else {
        return;
    };
    if let Ok(p) = Program::compile(body) {
        assert!(
            p.canonical_bytes()
                .and_then(|b| Program::from_bytes(&b))
                .is_ok()
        );
    }
    if let Ok(p) = Schema::compile(body) {
        assert!(
            p.canonical_bytes()
                .and_then(|b| Schema::from_bytes(&b))
                .is_ok()
        );
    }
    if let Ok(p) = Plan::compile(body, None) {
        assert!(
            p.canonical_bytes()
                .and_then(|b| Plan::from_bytes(&b, None))
                .is_ok()
        );
    }
});
