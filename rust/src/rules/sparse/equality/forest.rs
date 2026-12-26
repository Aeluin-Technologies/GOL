//! Shared paths for all normalized arguments. Parent IDs identify exact
//! evidence occurrences. Opposing evidence never contributes connectivity.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::{EqualityEdit, Error, Ledger, Meter, Polarity};
use crate::knowledge::Status;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Link<'a> {
    root: &'a str,
    pub(super) parent: Option<(&'a str, u64)>,
}

#[derive(Default)]
pub(super) struct Forest<'a> {
    pub(super) paths: BTreeMap<&'a str, Link<'a>>,
    opposing: BTreeMap<(&'a str, &'a str), Vec<u64>>,
}

impl<'a> Forest<'a> {
    pub(super) fn build(
        members: &'a BTreeSet<String>,
        ledger: &Ledger<'a>,
        meter: &mut Meter<'_>,
    ) -> Result<Self, Error> {
        meter.reserve(0, members.len(), 1024)?;
        meter.reserve(0, ledger.originals.len(), 1024)?;
        let mut adjacent = BTreeMap::<_, BTreeSet<_>>::new();
        for (&id, &edit) in &ledger.originals {
            meter.charge()?;
            if ledger.active(id) &&
                let EqualityEdit::Edge {
                    left,
                    right,
                    polarity: Polarity::Support,
                    ..
                } = edit
            {
                adjacent.entry(left).or_default().insert((right, id));
                adjacent.entry(right).or_default().insert((left, id));
            }
        }
        let mut forest = Self::default();
        for member in members {
            meter.charge()?;
            let root = member.as_str();
            if forest.paths.contains_key(root) {
                continue;
            }
            forest.paths.insert(root, Link { root, parent: None });
            let mut pending = VecDeque::from([root]);
            while let Some(node) = pending.pop_front() {
                meter.charge()?;
                for &(next, id) in adjacent.get(node).into_iter().flatten() {
                    meter.charge()?;
                    if let std::collections::btree_map::Entry::Vacant(slot) =
                        forest.paths.entry(next)
                    {
                        slot.insert(Link {
                            root,
                            parent: Some((node, id)),
                        });
                        pending.push_back(next);
                    }
                }
            }
        }
        for (&id, &edit) in &ledger.originals {
            meter.charge()?;
            if ledger.active(id) &&
                let EqualityEdit::Edge {
                    left,
                    right,
                    polarity: Polarity::Refute,
                    ..
                } = edit
            {
                let pair = forest.pair(left, right)?;
                forest.opposing.entry(pair).or_default().push(id);
            }
        }
        Ok(forest)
    }

    pub(super) fn root(&self, key: &str) -> Result<&'a str, Error> {
        Ok(self.paths.get(key).ok_or(Error::Fidelity)?.root)
    }

    fn pair(&self, a: &str, b: &str) -> Result<(&'a str, &'a str), Error> {
        let a = self.root(a)?;
        let b = self.root(b)?;
        Ok((a.min(b), a.max(b)))
    }

    pub(super) fn status(&self, a: &str, b: &str) -> Result<Status, Error> {
        let pair = self.pair(a, b)?;
        Ok(Status::from_bits(
            pair.0 == pair.1,
            self.opposing.contains_key(&pair),
        ))
    }

    /// Replay from an ordered flat edge stream independently of generator
    /// adjacency. Parent edges prove paths. Every active positive edge must
    /// also stay within one component.
    pub(super) fn verify(
        &self,
        members: &BTreeSet<String>,
        ledger: &Ledger<'_>,
        meter: &mut Meter<'_>,
    ) -> Result<(), Error> {
        if self.paths.len() != members.len() {
            return Err(Error::Fidelity);
        }
        let mut edges = BTreeSet::new();
        let mut opposing = BTreeMap::<_, Vec<_>>::new();
        for (&id, &edit) in &ledger.originals {
            meter.charge()?;
            let EqualityEdit::Edge {
                left,
                right,
                polarity,
                ..
            } = edit
            else {
                continue;
            };
            if !ledger.active(id) {
                continue;
            }
            let a = self.root(left)?;
            let b = self.root(right)?;
            if !crate::knowledge_kernel::equality_edge(
                polarity == Polarity::Support,
                a == b,
            ) {
                return Err(Error::Fidelity);
            }
            match polarity {
                Polarity::Support => {
                    edges.extend([(left, right, id), (right, left, id)]);
                },
                Polarity::Refute => {
                    let pair = if a <= b { (a, b) } else { (b, a) };
                    opposing.entry(pair).or_default().push(id);
                    if self.status(left, right)? !=
                        Status::from_bits(a == b, true)
                    {
                        return Err(Error::Fidelity);
                    }
                },
            }
        }
        if opposing != self.opposing {
            return Err(Error::Fidelity);
        }
        self.verify_paths(members, &edges, meter)
    }

    fn verify_paths(
        &self,
        members: &BTreeSet<String>,
        edges: &BTreeSet<(&str, &str, u64)>,
        meter: &mut Meter<'_>,
    ) -> Result<(), Error> {
        let mut visited = BTreeSet::new();
        for root in members {
            meter.charge()?;
            if !visited.insert(root.as_str()) {
                continue;
            }
            let mut bfs = vec![(root.as_str(), None)];
            let mut cursor = 0;
            while let Some(&(node, parent)) = bfs.get(cursor) {
                meter.charge()?;
                if self.paths.get(node) != Some(&Link { root, parent }) {
                    return Err(Error::Fidelity);
                }
                cursor += 1;
                for &(_, neighbor, id) in edges
                    .range((node, "", 0)..)
                    .take_while(|edge| edge.0 == node)
                {
                    meter.charge()?;
                    if visited.insert(neighbor) {
                        bfs.push((neighbor, Some((node, id))));
                    }
                }
            }
        }
        Ok(())
    }
}
