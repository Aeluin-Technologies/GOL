//! Type-checked relational templates without Cartesian instantiation.

use super::{Error, Schema, source};

/// In-memory relational schema. No publication or authorization capability.
#[derive(Debug, Eq, PartialEq)]
pub struct SparseProgram {
    schema: Schema,
}

impl SparseProgram {
    /// Checks the entire block including unused signatures without allocating
    /// absent tuples or clauses for unmatched substitutions.
    ///
    /// # Errors
    ///
    /// Returns a syntax, nominal typing, range restriction or budget error.
    pub fn compile(body: &str) -> Result<Self, Error> {
        let schema = source::parse(body)?;
        schema.validate()?;
        Ok(Self { schema })
    }
}
