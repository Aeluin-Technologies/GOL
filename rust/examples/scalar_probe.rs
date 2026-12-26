//! Test process for the shared Rust scalar codec. Accept one bounded frame.

use std::io::{self, Read, Write};
use std::process::ExitCode;

use galadril_ontology::authorization::CanonicalScalar;

fn main() -> ExitCode {
    let codec = match std::env::args().nth(1).as_deref() {
        Some("utf8") => CanonicalScalar::Utf8,
        Some("bool") => CanonicalScalar::Boolean,
        Some("variant") => CanonicalScalar::Variant,
        _ => return ExitCode::FAILURE,
    };
    let mut bytes = Vec::new();
    if io::stdin().take(1025).read_to_end(&mut bytes).is_err() ||
        bytes.len() > 1024
    {
        return ExitCode::FAILURE;
    }
    let Some(value) = codec.decode(&bytes) else {
        return ExitCode::FAILURE;
    };
    if io::stdout().write_all(value.encode()).is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
