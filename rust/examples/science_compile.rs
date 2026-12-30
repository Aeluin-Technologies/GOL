//! Compile one protected JSON candidate. No file, network or execution access.
use std::io::{self, Read};

use galadril_ontology::scientific::{Compilation, MAX_BYTES};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut bytes = Vec::new();
    io::stdin()
        .lock()
        .take(u64::try_from(MAX_BYTES)? + 1)
        .read_to_end(&mut bytes)?;
    let compiled = Compilation::compile(&bytes)?;
    let mut args = std::env::args_os().skip(1);
    let stdout = io::stdout().lock();
    match (args.next(), args.next()) {
        (None, None) => serde_json::to_writer(stdout, compiled.certificate())?,
        (Some(flag), None) if flag == "--effective" => {
            serde_json::to_writer(stdout, &compiled.effective())?
        },
        _ => return Err("unsupported option".into()),
    }
    Ok(())
}
