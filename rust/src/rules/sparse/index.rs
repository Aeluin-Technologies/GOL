//! One append-only table per signed relation, with positional postings.

use std::collections::BTreeMap;

use crate::rules::{Literal, Polarity, Term, Tuple};

pub(super) type Binding<'a> = BTreeMap<&'a str, &'a str>;

pub(super) struct Row {
    pub(super) depth: usize,
    pub(super) tuple: Tuple,
}

#[derive(Default)]
struct Relation {
    rows: Vec<Row>,
    columns: BTreeMap<usize, BTreeMap<String, Vec<usize>>>,
}

#[derive(Default)]
pub(super) struct Index {
    tables: BTreeMap<String, BTreeMap<Polarity, Relation>>,
}

impl Index {
    pub(super) fn insert(&mut self, tuple: Tuple, depth: usize) {
        let relation = self
            .tables
            .entry(tuple.predicate.clone())
            .or_default()
            .entry(tuple.polarity)
            .or_default();
        for (column, value) in tuple.values.iter().enumerate() {
            relation
                .columns
                .entry(column)
                .or_default()
                .entry(value.clone())
                .or_default()
                .push(relation.rows.len());
        }
        relation.rows.push(Row { tuple, depth });
    }

    pub(super) fn probe(
        &self,
        literal: &Literal,
        binding: &Binding<'_>,
        delta: Option<usize>,
    ) -> Candidates<'_> {
        let Some(table) = self
            .tables
            .get(&literal.predicate)
            .and_then(|signs| signs.get(&literal.polarity))
        else {
            return Candidates::Scan([].iter());
        };
        let mut shortest: Option<&[usize]> = None;
        for (column, term) in literal.arguments.iter().enumerate() {
            let value = match term {
                Term::Constant(c) => c.as_str(),
                Term::Variable(v) => match binding.get(v.as_str()) {
                    Some(bound) => *bound,
                    None => continue,
                },
            };
            let Some(ids) = table
                .columns
                .get(&column)
                .and_then(|values| values.get(value))
            else {
                return Candidates::Scan([].iter());
            };
            if shortest.is_none_or(|old| ids.len() < old.len()) {
                shortest = Some(ids);
            }
        }
        let start = delta.map_or(0, |round| {
            table.rows.partition_point(|row| row.depth < round)
        });
        match shortest {
            Some(ids) => {
                let first = ids.partition_point(|id| *id < start);
                Candidates::Lookup(&table.rows, ids.iter().skip(first))
            },
            None => Candidates::Scan(
                table.rows.get(start..).unwrap_or_default().iter(),
            ),
        }
    }
}

pub(super) enum Candidates<'a> {
    Scan(std::slice::Iter<'a, Row>),
    Lookup(&'a [Row], std::iter::Skip<std::slice::Iter<'a, usize>>),
}

impl<'a> Iterator for Candidates<'a> {
    type Item = &'a Row;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Self::Scan(rows) => rows.next(),
            Self::Lookup(rows, ids) => rows.get(*ids.next()?),
        }
    }
}
