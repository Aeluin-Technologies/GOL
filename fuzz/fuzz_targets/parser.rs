#![no_main]

use galadril_ontology::ExternalTypeRegistry;
use galadril_ontology::semantic::{Environment, analyze_project};
use galadril_ontology::syntax::parse_source;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|source: &str| {
    if let Ok(tree) = parse_source("input.gol", source) {
        let types = ExternalTypeRegistry::default();
        drop(analyze_project(&[tree], &Environment::new(&types)));
    }
});
