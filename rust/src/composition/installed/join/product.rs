//! Indexed generation and an independent count-and-membership checker.

use std::collections::BTreeMap;

use super::{
    Contribution, Error, InnerJoin, Multiplicity, Occurrence, ValidAt,
};

type Group = (i64, ValidAt);
type Tuple<'a> = Vec<&'a Occurrence>;

pub(super) fn build<'a>(
    columns: &[&'a Contribution],
    limit: usize,
) -> Result<Vec<Tuple<'a>>, Error> {
    let mut index = BTreeMap::<Group, Vec<Tuple<'a>>>::new();
    for (column, input) in columns.iter().enumerate() {
        for row in &input.rows {
            index
                .entry((row.key, row.tick))
                .or_insert_with(|| vec![vec![]; columns.len()])
                .get_mut(column)
                .ok_or(Error::Binding)?
                .push(row);
        }
    }
    index.retain(|_, groups| groups.iter().all(|group| !group.is_empty()));
    let mut total = 0_usize;
    for groups in index.values_mut() {
        let mut size = 1_usize;
        for group in groups {
            size = size.checked_mul(group.len()).ok_or(Error::Limit)?;
            group.sort_unstable_by_key(|row| row.id);
        }
        total = total
            .checked_add(size)
            .filter(|n| *n <= limit)
            .ok_or(Error::Limit)?;
    }
    let mut products = Vec::with_capacity(total);
    for groups in index.values() {
        emit(
            groups,
            &mut Vec::with_capacity(columns.len()),
            &mut products,
        );
    }
    Ok(products)
}

// Recursion is bounded by the validated slot count, never by row count.
fn emit<'a>(
    groups: &[Tuple<'a>],
    prefix: &mut Tuple<'a>,
    output: &mut Vec<Tuple<'a>>,
) {
    if let Some((head, tail)) = groups.split_first() {
        for row in head {
            prefix.push(row);
            emit(tail, prefix, output);
            prefix.pop();
        }
    } else {
        output.push(prefix.clone());
    }
}

// Independently count complete groups by intersecting successive per-source
// histograms. Do not multiply unmatched prefixes, which can be arbitrarily
// larger than the requested output even for a bounded input.
fn cardinality(
    columns: &[&Contribution],
    join: &InnerJoin,
) -> Result<usize, Error> {
    let mut histograms = Vec::new();
    for (input, slot) in columns.iter().zip(&join.slots) {
        let mut counts = BTreeMap::<Group, usize>::new();
        for row in &input.rows {
            let count = counts.entry((row.key, row.tick)).or_default();
            if *count > 0 && slot.multiplicity == Multiplicity::Functional {
                return Err(Error::Conflict);
            }
            *count += 1;
        }
        histograms.push(counts);
    }
    let (first, rest) = histograms.split_first().ok_or(Error::Binding)?;
    let mut total = 0_usize;
    for (key, &count) in first {
        if rest.iter().all(|column| column.contains_key(key)) {
            let size = rest.iter().try_fold(count, |size, column| {
                size.checked_mul(*column.get(key).ok_or(Error::Binding)?)
                    .ok_or(Error::Limit)
            })?;
            total = total.checked_add(size).ok_or(Error::Limit)?;
        }
    }
    Ok(total)
}

/// Exact cardinality plus strictly ordered distinct members of the Cartesian
/// product proves completeness without trusting generation's grouped index.
pub(super) fn verify(
    join: &InnerJoin,
    columns: &[&Contribution],
    products: &[Tuple<'_>],
) -> Result<(), Error> {
    if columns.len() != join.slots.len() ||
        products.len() > join.product_limit ||
        products.len() != cardinality(columns, join)?
    {
        return Err(Error::Encoding);
    }
    let mut origins = BTreeMap::new();
    for (position, (column, slot)) in
        columns.iter().zip(&join.slots).enumerate()
    {
        if column.port != slot.port || column.producer != slot.producer {
            return Err(Error::Binding);
        }
        for row in &column.rows {
            if origins.insert((position, row.id), row).is_some() {
                return Err(Error::Conflict);
            }
        }
    }
    let mut previous = None;
    for product in products {
        let first = product.first().ok_or(Error::Encoding)?;
        if product.len() != columns.len() {
            return Err(Error::Encoding);
        }
        let mut ids = Vec::with_capacity(columns.len());
        for (position, &row) in product.iter().enumerate() {
            if row.key != first.key ||
                row.tick != first.tick ||
                !origins
                    .get(&(position, row.id))
                    .is_some_and(|&source| std::ptr::eq(source, row))
            {
                return Err(Error::Encoding);
            }
            ids.push(row.id);
        }
        let rank = (first.key, first.tick, ids);
        if previous.as_ref().is_some_and(|prior| prior >= &rank) {
            return Err(Error::Encoding);
        }
        previous = Some(rank);
    }
    Ok(())
}
