//! Canonical type text inside a length-delimited, versioned GOLT payload.

use super::{
    Declaration, Error, Fields, Kind, MAX_BODY, Requirements, Schema,
};
use crate::{Classification, Name, QualifiedName};

const HEADER: &[u8] = b"GOLT\x01";

impl Schema {
    /// Encodes the complete nominal module. The enclosing archive must still
    /// authenticate its bytes and bind the module to its security anchor.
    ///
    /// # Errors
    ///
    /// Fails if normalization exceeded the supported body size.
    pub fn canonical_bytes(&self) -> Result<Vec<u8>, Error> {
        let mut text = format!(
            "module {} version\"{}\";",
            self.module.ontology(),
            self.module.version()
        );
        for (name, declaration) in &self.declarations {
            declaration.emit(name, &mut text);
        }
        if text.len() > MAX_BODY {
            return Err(Error::Limit);
        }
        let length = u32::try_from(text.len()).map_err(|_| Error::Limit)?;
        let mut bytes = HEADER.to_vec();
        bytes.extend_from_slice(&length.to_be_bytes());
        bytes.extend_from_slice(text.as_bytes());
        Ok(bytes)
    }

    /// Rebuilds the layouts, subtyping relation and information dependencies
    /// from canonical declarations. Precomputed compatibility is never
    /// trusted.
    ///
    /// # Errors
    ///
    /// Rejects unsupported versions, malformed or oversized bodies, invalid
    /// declarations, trailing bytes and noncanonical spellings.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        let (size, text) = bytes
            .strip_prefix(HEADER)
            .and_then(<[u8]>::split_first_chunk::<4>)
            .ok_or(Error::Encoding)?;
        if text.len() > MAX_BODY ||
            u32::try_from(text.len()) != Ok(u32::from_be_bytes(*size))
        {
            return Err(Error::Encoding);
        }
        let schema = Self::compile(
            std::str::from_utf8(text).map_err(|_| Error::Encoding)?,
        )?;
        if schema.canonical_bytes()? != bytes {
            return Err(Error::Encoding);
        }
        Ok(schema)
    }
}

impl Declaration {
    fn emit(&self, name: &Name, output: &mut String) {
        let members = match &self.kind {
            Kind::Refine { base, low, high } => {
                output
                    .push_str(&format!("refine {name}={base}[{low}..{high}]"));
                None
            },
            Kind::Instance { template, argument } => {
                output.push_str(&format!(
                    "instantiate {name}={template}<{argument}>"
                ));
                None
            },
            Kind::Union(fields) => {
                output.push_str(&format!("union {name}"));
                Some(fields)
            },
            Kind::Template {
                parameter,
                bound,
                fields,
            } => {
                output
                    .push_str(&format!("record {name}<{parameter}:{bound}>"));
                Some(fields)
            },
            Kind::Record {
                interface,
                extends,
                implements,
                fields,
            } => {
                output.push_str(if *interface {
                    "interface "
                } else {
                    "record "
                });
                output.push_str(name.as_str());
                if let Some(base) = extends {
                    output.push_str(&format!(" extends {base}"));
                }
                for (ordinal, contract) in implements.iter().enumerate() {
                    output.push_str(if ordinal == 0 {
                        " implements "
                    } else {
                        ","
                    });
                    output.push_str(contract.as_str());
                }
                Some(fields)
            },
        };
        emit_policy(output, &self.policy);
        if let Some(fields) = members {
            emit_fields(output, fields);
        } else {
            output.push(';');
        }
    }
}

fn emit_fields(output: &mut String, fields: &Fields) {
    output.push('{');
    for (field, ty) in fields {
        output.push_str(&format!("{field}:{ty};"));
    }
    output.push('}');
}

fn emit_policy(output: &mut String, policy: &Requirements) {
    let flow = &policy.flow;
    let label = match flow.classification {
        Classification::Public => "",
        Classification::Internal => "@label(Internal)",
        Classification::Confidential => "@label(Confidential)",
        Classification::Restricted => "@label(Restricted)",
    };
    output.push_str(label);
    items(output, "compartment", &flow.compartments);
    if let Some(destinations) = &flow.destinations {
        items(output, "destination", destinations);
    }
    if let Some(purposes) = &flow.purposes {
        items(output, "purpose", purposes);
    }
    items(output, "requires", &policy.obligations);
}

fn items<'a>(
    output: &mut String,
    key: &str,
    values: impl IntoIterator<Item = &'a QualifiedName>,
) {
    for value in values {
        output.push_str(&format!("@{key}({value})"));
    }
}
