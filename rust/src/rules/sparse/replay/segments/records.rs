//! Borrow exact record spans and check ordering before map insertion.

use super::{Error, Meter, ROWS, SUPPORTS};

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum Role {
    Seals = 1,
    Occurrences,
    Closure,
    Witnesses,
    Alternatives,
}

#[derive(Clone, Copy)]
pub(super) struct Table<'a> {
    pub(super) role: Role,
    pub(super) count: usize,
    pub(super) data: &'a [u8],
}

pub(super) fn take<'a, const N: usize>(
    data: &mut &'a [u8],
) -> Result<&'a [u8; N], Error> {
    let (value, rest) = data.split_first_chunk().ok_or(Error::Fidelity)?;
    *data = rest;
    Ok(value)
}

pub(super) fn count(data: &mut &[u8]) -> Result<usize, Error> {
    usize::try_from(u32::from_be_bytes(*take(data)?)).map_err(|_| Error::Limit)
}

impl Role {
    pub(super) const ORDER: [Self; 5] = [
        Self::Seals,
        Self::Occurrences,
        Self::Closure,
        Self::Witnesses,
        Self::Alternatives,
    ];

    fn extent(self, n: usize, bytes: usize) -> Result<(), Error> {
        let limit = if self == Self::Alternatives {
            SUPPORTS
        } else {
            ROWS
        };
        if n > limit {
            return Err(Error::Limit);
        }
        let count = u32::try_from(n).map_err(|_| Error::Limit)?;
        let size = u32::try_from(bytes).map_err(|_| Error::Limit)?;
        if !crate::knowledge_kernel::segment_extent(self as u8, count, size) {
            return Err(Error::Fidelity);
        }
        Ok(())
    }

    /// Parse only the fixed header. The caller must independently verify
    /// the binding and manifest before using any of the records.
    pub(super) fn header(
        self,
        bytes: &[u8],
    ) -> Result<(&[u8; 32], Table<'_>), Error> {
        let mut rest = bytes
            .strip_prefix(b"GSCS\x01")
            .and_then(|b| b.strip_prefix(&[self as u8]))
            .ok_or(Error::Scope)?;
        let binding = take(&mut rest)?;
        let mut data = rest.strip_prefix(&[0, 0]).ok_or(Error::Scope)?;
        let count = count(&mut data)?;
        self.extent(count, data.len())?;
        Ok((
            binding,
            Table {
                role: self,
                count,
                data,
            },
        ))
    }

    fn widths(self, data: &[u8]) -> Result<(usize, usize), Error> {
        let width = |index: usize| {
            data.get(index)
                .copied()
                .map(usize::from)
                .ok_or(Error::Fidelity)
        };
        let (key, record) = match self {
            Self::Seals => (3, 39),
            Self::Occurrences => (32, 100 + width(98)?),
            Self::Closure => (4 + width(2)?, 6 + width(2)?),
            Self::Witnesses => (6 + width(4)?, 10 + width(4)?),
            Self::Alternatives => (3 + width(2)?, 3 + width(2)?),
        };
        self.extent(1, record)?;
        Ok((key, record))
    }
}

impl<'a> Table<'a> {
    pub(super) fn scan(
        &self,
        meter: &mut Meter<'_>,
        mut visit: impl FnMut(
            &'a [u8],
            &'a [u8],
            &mut Meter<'_>,
        ) -> Result<(), Error>,
    ) -> Result<(&'a [u8], &'a [u8]), Error> {
        if self.count != 0 || !self.data.is_empty() {
            self.role.extent(self.count, self.data.len())?;
        }
        let mut rest = self.data;
        let mut first = &[][..];
        let mut last = &[][..];
        for i in 0..self.count {
            meter.charge()?;
            let (k, n) = self.role.widths(rest)?;
            let (record, tail) =
                rest.split_at_checked(n).ok_or(Error::Fidelity)?;
            rest = tail;
            let (key, value) =
                record.split_at_checked(k).ok_or(Error::Fidelity)?;
            if key <= last {
                return Err(Error::Duplicate);
            }
            if i == 0 {
                first = key;
            }
            last = key;
            visit(key, value, meter)?;
        }
        if !rest.is_empty() {
            return Err(Error::Fidelity);
        }
        Ok((first, last))
    }
}
