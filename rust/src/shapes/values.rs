//! Strict wire validation inside an authorized computation.

use serde_json::Value;

use super::{Error, Layout, MAX_BODY, Requirements, Schema};
use crate::authorization::Computation;
use crate::knowledge::Unavailable;
use crate::knowledge_kernel;

const MAX_DEPTH: usize = 32;
const MAX_NODES: usize = 4096;

impl Schema {
    /// Validates canonical JSON in an already authorized trusted boundary.
    /// Returns the whole static floor, even when a branch was not selected.
    /// Call [Self::observe] for context accounting on observed inputs.
    ///
    /// # Errors
    ///
    /// Rejects oversized values, noncanonical JSON, unknown types, invalid
    /// discriminators and any member that violates the concrete contract.
    /// Keep diagnostic distinctions inside the trusted boundary.
    pub fn validate(
        &self,
        name: &str,
        bytes: &[u8],
    ) -> Result<&Requirements, Error> {
        let requirements = self.requirements(name)?;
        if bytes.len() > MAX_BODY {
            return Err(Error::Limit);
        }
        let mut value: Value =
            serde_json::from_slice(bytes).map_err(|_| Error::Value)?;
        value.sort_all_objects();
        if serde_json::to_vec(&value).map_err(|_| Error::Value)? != bytes {
            return Err(Error::Value);
        }
        let mut budget = MAX_NODES;
        self.visit(name, &value, 0, &mut budget)?;
        Ok(requirements)
    }

    /// Observes static, control and data floors before inspecting the value.
    /// The caller authenticates the bytes and the complete dependency history,
    /// checks permissions before calling, carries forward the returned guards
    /// and reauthorizes them together before effects. The IFC computation
    /// records labels only. This operation never grants a permission.
    ///
    /// # Errors
    ///
    /// Poisons the calculation and returns a single opaque error on any
    /// rejection, including a failed label check or an invalid value.
    pub fn observe(
        &self,
        context: &mut Computation,
        name: &str,
        bytes: &[u8],
        history: &Requirements,
    ) -> Result<Requirements, Unavailable> {
        context.checked(|context| {
            let result = (|| {
                let mut observed = self.requirements(name).ok()?.join(history);
                context.observe(&observed.flow).ok()?;
                self.validate(name, bytes).ok()?;
                observed.flow.clone_from(context.current_label().ok()?);
                Some(observed)
            })();
            result.ok_or(Unavailable)
        })
    }

    fn visit(
        &self,
        name: &str,
        value: &Value,
        depth: usize,
        budget: &mut usize,
    ) -> Result<(), Error> {
        if depth > MAX_DEPTH {
            return Err(Error::Limit);
        }
        *budget = budget.checked_sub(1).ok_or(Error::Limit)?;
        let valid = match self.layouts.get(name).ok_or(Error::Reference)? {
            Layout::Integer(low, high) => value
                .as_i64()
                .is_some_and(|n| knowledge_kernel::covers(*low, *high, n, n)),
            Layout::Boolean => value.is_boolean(),
            Layout::Text => value.is_string(),
            Layout::Record(_) | Layout::Interface(_) => {
                return self.visit_record(name, value, depth + 1, budget);
            },
            Layout::Union(variants) => {
                let (tag, body) = pair(value, "tag", "value")?;
                let ty = variants.get(tag).ok_or(Error::Value)?;
                return self.visit(ty.as_str(), body, depth + 1, budget);
            },
        };
        valid.then_some(()).ok_or(Error::Value)
    }

    fn visit_record(
        &self,
        expected: &str,
        value: &Value,
        depth: usize,
        budget: &mut usize,
    ) -> Result<(), Error> {
        let (tag, body) = pair(value, "type", "fields")?;
        let Some(Layout::Record(fields)) = self.layouts.get(tag) else {
            return Err(Error::Value);
        };
        let values = body.as_object().ok_or(Error::Value)?;
        if !self.assignable(tag, expected) || fields.len() != values.len() {
            return Err(Error::Value);
        }
        for (field, ty) in fields {
            let member = values.get(field.as_str()).ok_or(Error::Value)?;
            self.visit(ty.as_str(), member, depth, budget)?;
        }
        Ok(())
    }
}

fn pair<'a>(
    value: &'a Value,
    key: &str,
    payload: &str,
) -> Result<(&'a str, &'a Value), Error> {
    let object = value
        .as_object()
        .filter(|o| o.len() == 2)
        .ok_or(Error::Value)?;
    let tag = object
        .get(key)
        .and_then(Value::as_str)
        .ok_or(Error::Value)?;
    Ok((tag, object.get(payload).ok_or(Error::Value)?))
}
