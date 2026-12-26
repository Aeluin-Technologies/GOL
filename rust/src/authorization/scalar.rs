//! Canonical scalar frames shared by compilers and readers.

/// Representation of a scalar before any outer framing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum CanonicalScalar {
    /// UTF-8 bytes preserving the exact scalar sequence.
    Utf8,
    /// One octet, zero or one.
    Boolean,
    /// An exact case-sensitive variant identifier of the nominal enum.
    Variant,
}

/// Validated scalar representation. A variant name must additionally
/// belong to the declared enum at the value validation boundary.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Scalar<'a> {
    /// Exact Unicode scalar sequence, without normalization.
    Text(&'a str),
    /// Canonical boolean.
    Boolean(bool),
    /// Syntactically valid nominal variant identifier.
    Variant(crate::Name),
}

impl CanonicalScalar {
    /// Decodes one scalar frame, rejecting alternate or malformed spellings.
    #[must_use]
    pub fn decode(self, bytes: &[u8]) -> Option<Scalar<'_>> {
        match self {
            Self::Utf8 => Some(Scalar::Text(std::str::from_utf8(bytes).ok()?)),
            Self::Boolean => match bytes {
                [0] => Some(Scalar::Boolean(false)),
                [1] => Some(Scalar::Boolean(true)),
                _ => None,
            },
            Self::Variant => Some(Scalar::Variant(
                std::str::from_utf8(bytes).ok()?.parse().ok()?,
            )),
        }
    }
}

impl Scalar<'_> {
    /// Borrows the canonical bytes of the scalar without outer framing.
    #[must_use]
    pub fn encode(&self) -> &[u8] {
        match self {
            Self::Text(text) => text.as_bytes(),
            Self::Boolean(true) => &[1],
            Self::Boolean(false) => &[0],
            Self::Variant(name) => name.as_str().as_bytes(),
        }
    }
}
