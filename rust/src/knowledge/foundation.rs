//! Versioned identity and contextual participation independent of host IDs.

use super::{Interval, Unavailable, ValidAt};
use crate::{QualifiedName, SymbolRef};

/// Immutable issuing namespace, pinned kind and case-sensitive local key.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Identity {
    issuer: QualifiedName,
    kind: SymbolRef,
    local_id: Box<str>,
}

pub(super) fn local_key(value: &str) -> Result<Box<str>, Unavailable> {
    if !(1..=128).contains(&value.len()) ||
        !value.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() ||
                matches!(byte, b'_' | b'-' | b'.' | b':')
        })
    {
        return Err(Unavailable);
    }
    Ok(value.into())
}

impl Identity {
    /// Checks the local identifier without normalizing or guessing aliases.
    ///
    /// # Errors
    ///
    /// Requires 1 through 128 ASCII letters, digits or `_-.:`.
    pub fn new(
        issuer: QualifiedName,
        kind: SymbolRef,
        local_id: &str,
    ) -> Result<Self, Unavailable> {
        Ok(Self {
            issuer,
            kind,
            local_id: local_key(local_id)?,
        })
    }

    /// Returns the authority namespace for this key.
    #[must_use]
    pub const fn issuer(&self) -> &QualifiedName {
        &self.issuer
    }

    /// Returns the exact sortal revision under which this key was issued.
    #[must_use]
    pub const fn kind(&self) -> &SymbolRef {
        &self.kind
    }

    /// Returns the key within the issuer and kind.
    #[must_use]
    pub fn local_id(&self) -> &str {
        &self.local_id
    }
}

/// An enduring bearer whose identity is independent of every role.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Individual(Identity);

impl Individual {
    /// Admits a bearer after the host has resolved its identity.
    #[must_use]
    pub const fn new(identity: Identity) -> Self {
        Self(identity)
    }

    /// Returns the permanent key.
    #[must_use]
    pub const fn identity(&self) -> &Identity {
        &self.0
    }
}

/// An occurrence with a nonempty interval on the selected timeline.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Event {
    identity: Identity,
    occurrence: Interval,
}

impl Event {
    /// Associates an event key with its occurrence interval.
    #[must_use]
    pub const fn new(identity: Identity, occurrence: Interval) -> Self {
        Self {
            identity,
            occurrence,
        }
    }

    /// Returns the event key.
    #[must_use]
    pub const fn identity(&self) -> &Identity {
        &self.identity
    }

    /// Returns the interval in which the event takes place.
    #[must_use]
    pub const fn occurrence(&self) -> Interval {
        self.occurrence
    }
}

/// A context which holds for a bounded interval.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Situation {
    identity: Identity,
    holds: Interval,
}

impl Situation {
    /// Binds an independently identified context to its lifetime.
    #[must_use]
    pub const fn new(identity: Identity, holds: Interval) -> Self {
        Self { identity, holds }
    }

    /// Returns the context key.
    #[must_use]
    pub const fn identity(&self) -> &Identity {
        &self.identity
    }

    /// Returns the context lifetime.
    #[must_use]
    pub const fn holds(&self) -> Interval {
        self.holds
    }
}

/// A temporary role that cannot outlast its context.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Participation<'a> {
    bearer: &'a Individual,
    setting: &'a Situation,
    role: SymbolRef,
    during: Interval,
}

impl<'a> Participation<'a> {
    /// Assigns a role without changing the bearer's type or key.
    ///
    /// # Errors
    ///
    /// Rejects intervals extending beyond either boundary of the situation.
    pub fn new(
        bearer: &'a Individual,
        setting: &'a Situation,
        role: SymbolRef,
        during: Interval,
    ) -> Result<Self, Unavailable> {
        if !setting.holds.encloses(during) {
            return Err(Unavailable);
        }
        Ok(Self {
            bearer,
            setting,
            role,
            during,
        })
    }

    /// Returns the independent individual participating in this role.
    #[must_use]
    pub const fn bearer(&self) -> &'a Individual {
        self.bearer
    }

    /// Returns the context of participation.
    #[must_use]
    pub const fn setting(&self) -> &'a Situation {
        self.setting
    }

    /// Returns the nominal role kind.
    #[must_use]
    pub const fn role(&self) -> &SymbolRef {
        &self.role
    }

    /// Tests applicability of this role at an instant.
    #[must_use]
    pub fn active(&self, instant: ValidAt) -> bool {
        self.during.contains(instant)
    }
}

/// A measurable property of a particular bearer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Quality<'a> {
    identity: Identity,
    bearer: &'a Individual,
    kind: SymbolRef,
}

impl<'a> Quality<'a> {
    /// Binds a quality to one bearer and one nominal quantity kind.
    #[must_use]
    pub const fn new(
        identity: Identity,
        bearer: &'a Individual,
        kind: SymbolRef,
    ) -> Self {
        Self {
            identity,
            bearer,
            kind,
        }
    }

    /// Returns the property identity, distinct from its current value.
    #[must_use]
    pub const fn identity(&self) -> &Identity {
        &self.identity
    }

    /// Returns the bearer on which this quality depends.
    #[must_use]
    pub const fn bearer(&self) -> &'a Individual {
        self.bearer
    }

    /// Returns the quantity kind accepted by this property.
    #[must_use]
    pub const fn kind(&self) -> &SymbolRef {
        &self.kind
    }
}
