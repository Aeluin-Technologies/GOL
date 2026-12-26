//! Additive collaboration over the same sealed, typed installation used
//! for inner joins. There is no key intersection or matching step.

use std::collections::BTreeMap;

use super::{
    Computation, Contribution, InnerJoin, InstalledPlan, Name, Occurrence,
    Requirements, Schema, Unavailable,
};

mod quota;

/// Closed additive mode. Every required producer has one distinct port
/// and one complete manifest. Hosts reconcile authenticated retries before
/// admission. Duplicate ordinals in one source always fail validation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdditiveUnion {
    /// Reuse the exact slots, multiplicities, bounds, window and cut.
    /// The product limit now caps the sum of all occurrence counts.
    pub roster: InnerJoin,
    /// Exact common immutable argument type declared by the consumer.
    /// Each occurrence keeps its original producer tag and guards.
    pub element: Name,
}

type Tagged<'a> = (&'a Contribution, &'a Occurrence);

/// Immutable tagged union retaining the entire admitted evidence.
pub struct UnionResult<'a> {
    contract: &'a AdditiveUnion,
    installed: &'a InstalledPlan,
    columns: Vec<&'a Contribution>,
    rows: Vec<Tagged<'a>>,
    requirements: Requirements,
}

impl<'a> UnionResult<'a> {
    /// Exact contract and installation including transfer routes.
    pub fn binding(&self) -> (&AdditiveUnion, &InstalledPlan) {
        (self.contract, self.installed)
    }

    /// All contributor snapshots in slot order, including empty sources.
    pub fn columns(&self) -> &[&'a Contribution] {
        &self.columns
    }

    /// Pairs ordered by producer, installation, port and occurrence ID.
    pub fn rows(&self) -> &[(&'a Contribution, &'a Occurrence)] {
        &self.rows
    }

    /// Whole-result requirements before any host-controlled transfer.
    pub fn requirements(&self) -> &Requirements {
        &self.requirements
    }
}

impl AdditiveUnion {
    /// Includes every typed occurrence once regardless of key, timestamp
    /// or payload equality with other sources. The callback authenticates
    /// this exact mode, installed roster, manifests and histories before
    /// payload inspection and again after replay. No release is granted.
    ///
    /// # Errors
    ///
    /// Binding, type, seal, budget, replay and authority failures poison
    /// the computation and return one opaque error.
    pub fn evaluate<'a>(
        &'a self,
        installed: &'a InstalledPlan,
        schema: &Schema,
        inputs: &'a [Contribution],
        context: &mut Computation,
        mut authorize: impl FnMut(
            &Self,
            &InstalledPlan,
            &[Contribution],
            &Requirements,
        ) -> bool,
    ) -> Result<UnionResult<'a>, Unavailable> {
        context.checked(|context| {
            let columns = self
                .roster
                .bind(installed, schema, inputs)
                .map_err(|_| Unavailable)?;
            let consumer = installed
                .actions
                .get(&self.roster.consumer)
                .ok_or(Unavailable)?;
            if consumer.reads.values().any(|name| name != &self.element) {
                return Err(Unavailable);
            }
            let count = columns
                .iter()
                .try_fold(0, |total, input| {
                    quota::extend_count(
                        total,
                        input.count,
                        self.roster.product_limit,
                    )
                })
                .ok_or(Unavailable)?;
            let requirements =
                self.roster.observe(installed, schema, &columns, context)?;
            if !authorize(self, installed, inputs, &requirements) {
                return Err(Unavailable);
            }
            self.roster
                .validate(schema, &columns)
                .map_err(|_| Unavailable)?;
            let mut rows = Vec::with_capacity(count);
            for &source in &columns {
                rows.extend(source.rows.iter().map(|row| (source, row)));
            }
            rows.sort_unstable_by_key(|&(source, row)| {
                (&source.producer, &source.installation, &source.port, row.id)
            });
            replay(&columns, &rows)?;
            if !authorize(self, installed, inputs, &requirements) {
                return Err(Unavailable);
            }
            Ok(UnionResult {
                contract: self,
                installed,
                columns,
                rows,
                requirements,
            })
        })
    }
}

// Rebuild the complete ordered identity space directly from the manifests.
// Comparing immutable references detects replacement by equal-valued rows.
pub(super) fn replay(
    columns: &[&Contribution],
    rows: &[Tagged<'_>],
) -> Result<(), Unavailable> {
    let mut expected = BTreeMap::new();
    for &source in columns {
        for row in &source.rows {
            let key =
                (&source.producer, &source.installation, &source.port, row.id);
            if expected.insert(key, (source, row)).is_some() {
                return Err(Unavailable);
            }
        }
    }
    if expected.len() != rows.len() {
        return Err(Unavailable);
    }
    for ((source, row), &(claimed, value)) in expected.into_values().zip(rows)
    {
        if !std::ptr::eq(source, claimed) || !std::ptr::eq(row, value) {
            return Err(Unavailable);
        }
    }
    Ok(())
}
