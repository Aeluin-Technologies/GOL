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
    fn shape(self) -> (usize, usize, usize) {
        match self {
            Self::Seals => (39, 39, ROWS),
            Self::Occurrences => (101, 108, ROWS),
            Self::Closure => (7, 14, ROWS),
            Self::Witnesses => (11, 18, ROWS),
            Self::Alternatives => (3, 19, SUPPORTS),
        }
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
        let (min, max, _) = self.shape();
        if !(min..=max).contains(&record) {
            return Err(Error::Fidelity);
        }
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
        let (min, max, limit) = self.role.shape();
        if self.count > limit {
            return Err(Error::Limit);
        }
        if !(self.count * min..=self.count * max).contains(&self.data.len()) {
            return Err(Error::Fidelity);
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
