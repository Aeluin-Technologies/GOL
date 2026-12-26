//! Project only authenticated, explicitly enumerated keys. A recursive shape
//! never implies an enumeration. No compiled profile or archive is created.

use std::collections::{BTreeMap, BTreeSet};

use super::nominal::MetadataBudget;
use super::{
    Dependency, Gate, ListPosition, ListView, ObservedList, Partition,
    Reviewed, Unavailable,
};
use crate::authorization::Computation;
use crate::connection::Stage;

/// Independently authenticated inverse in dictionary order. The dictionary
/// dependency must commit to the issuer (owner, installation, workspace and
/// collection), exact module, use site, ordered bytes, count and cut.
/// An empty slice means authenticated empty membership, never missing input.
pub struct DomainManifest<'a> {
    /// Exact declaration admitted for the key collection, including aliases.
    pub view: &'a ListView<'a>,
    /// Complete dictionary and membership authority under this partition.
    pub dictionary: &'a Dependency,
    /// The original typed canonical key for every zero-based ordinal.
    pub inverse: &'a [&'a [u8]],
}

/// Independently supplied collection in observation order. The host binds
/// the collection dependency to all bytes, guards, aliases and prior evidence.
pub struct DomainInput<'a> {
    /// Authenticated membership, completeness and absence dependencies.
    pub collection: &'a Dependency,
    /// Already authorized canonical values from the admitted declaration.
    pub keys: &'a ObservedList<'a>,
    /// One local dictionary ordinal per observed key.
    pub ordinals: &'a [u32],
}

/// A local substitution bound to one immutable authenticated manifest.
#[derive(Clone, Copy)]
pub struct DomainCode<'a> {
    manifest: &'a DomainManifest<'a>,
    ordinal: u32,
}

impl DomainCode<'_> {
    /// Local offset for indexing under the same manifest only.
    #[must_use]
    pub const fn ordinal(self) -> u32 {
        self.ordinal
    }
}

/// A checked in-memory bijection. Retain the enclosing review for every
/// subsequent operation. Lookup is local computation and grants no access.
pub struct FiniteDomain<'a> {
    manifest: &'a DomainManifest<'a>,
    keys: &'a ObservedList<'a>,
    forward: BTreeMap<&'a [u8], u32>,
}

impl<'a> FiniteDomain<'a> {
    fn check(
        manifest: &'a DomainManifest<'a>,
        input: &DomainInput<'a>,
    ) -> Result<Self, Unavailable> {
        let keys = input.keys.values();
        if !std::ptr::eq(manifest.view, input.keys.view()) ||
            manifest.view.position() != ListPosition::Read ||
            keys.len() != input.ordinals.len() ||
            keys.len() != manifest.inverse.len()
        {
            return Err(Unavailable);
        }
        let mut forward = BTreeMap::new();
        for (&key, &ordinal) in keys.iter().zip(input.ordinals) {
            let index = usize::try_from(ordinal).map_err(|_| Unavailable)?;
            if manifest.inverse.get(index) != Some(&key) ||
                forward.insert(key, ordinal).is_some()
            {
                return Err(Unavailable);
            }
        }
        // The inverse is borrowed from a separate authority. Before any
        // ordered lookup, each entry must equal a bounded observed key.
        for (index, key) in manifest.inverse.iter().enumerate() {
            let ordinal = u32::try_from(index).map_err(|_| Unavailable)?;
            if forward.get(key) != Some(&ordinal) {
                return Err(Unavailable);
            }
        }
        Ok(Self {
            manifest,
            keys: input.keys,
            forward,
        })
    }

    /// Original producer, canonical bytes, aliases and all source guards.
    #[must_use]
    pub const fn keys(&self) -> &ObservedList<'a> {
        self.keys
    }

    /// Looks up a canonical key under its independently selected manifest.
    ///
    /// # Errors
    ///
    /// Rejects foreign manifests and unknown keys, including alternate
    /// encodings.
    pub fn encode(
        &self,
        manifest: &DomainManifest<'_>,
        key: &[u8],
    ) -> Result<DomainCode<'a>, Unavailable> {
        if !std::ptr::eq(self.manifest, manifest) || key.len() > 65_536 {
            return Err(Unavailable);
        }
        let ordinal = self.forward.get(key).copied().ok_or(Unavailable)?;
        Ok(DomainCode {
            manifest: self.manifest,
            ordinal,
        })
    }

    /// Resolves an ordinal without losing the source tag.
    ///
    /// # Errors
    ///
    /// Rejects substitutions from another manifest even if the offset exists.
    pub fn decode(&self, code: DomainCode<'_>) -> Result<&[u8], Unavailable> {
        if !std::ptr::eq(self.manifest, code.manifest) {
            return Err(Unavailable);
        }
        let index = usize::try_from(code.ordinal).map_err(|_| Unavailable)?;
        self.manifest.inverse.get(index).copied().ok_or(Unavailable)
    }
}

impl Gate<'_> {
    /// Authorizes the full collection and independent dictionary before
    /// checking keys. Rechecks them before returning even an empty projection.
    /// The caller authenticates all dependencies and uses the same admitted
    /// list view and immutable manifest for all local substitutions.
    /// The prior, control, dictionary and collection flows together may
    /// contain at most 512 names before joins. The observed list limits
    /// admission to 4,096 keys and 65,536 bytes. For n members the two
    /// inverse checks take O(n log(2+n)) ordered comparisons and O(n)
    /// entries. The key bytes remain borrowed from both sources.
    ///
    /// # Errors
    ///
    /// Poison on mixed partitions, insufficient flow, failed authorization,
    /// stale inverse, malformed keys or incomplete coverage.
    pub fn project_domain<'a>(
        &self,
        context: &mut Computation,
        manifest: &'a DomainManifest<'a>,
        input: &DomainInput<'a>,
        authorize: impl FnMut(Stage, &BTreeSet<[u8; 32]>) -> Option<Partition>,
    ) -> Result<Reviewed<FiniteDomain<'a>>, Unavailable> {
        context.checked(|context| {
            let mut budget = MetadataBudget::new();
            for flow in [
                context.current_label().map_err(|_| Unavailable)?,
                &self.control.flow,
                &manifest.dictionary.flow,
                &input.collection.flow,
            ] {
                budget.flow(flow).map_err(|_| Unavailable)?;
            }
            if !input
                .collection
                .flow
                .dominates(&input.keys.requirements().flow)
            {
                return Err(Unavailable);
            }
            self.review(
                context,
                [manifest.dictionary, input.collection],
                authorize,
                || FiniteDomain::check(manifest, input),
            )
        })
    }
}
