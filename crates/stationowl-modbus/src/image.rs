// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! What a server answers from: the registers and bits of each station.

use crate::frame::{Area, Exception, Request, Response};
use std::collections::BTreeMap;

/// The registers and bits of one station. Only addresses that were set exist.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Image {
    cells: BTreeMap<(Area, u16), u16>,
}

/// The stations behind one address.
pub type Stations = BTreeMap<u8, Image>;

impl Image {
    /// Sets consecutive registers, or bits as 0 and 1. What would lie above the last address
    /// is left out.
    pub fn set(&mut self, area: Area, start: u16, values: &[u16]) {
        for (address, value) in (start..=u16::MAX).zip(values) {
            self.cells.insert((area, address), *value);
        }
    }

    /// Sets one bit (0 to 15) of a register and leaves the others.
    pub fn set_bit(&mut self, area: Area, address: u16, bit: u8, on: bool) {
        let cell = self.cells.entry((area, address)).or_default();
        let mask = 1u16.checked_shl(u32::from(bit)).unwrap_or(0);
        *cell = if on { *cell | mask } else { *cell & !mask };
    }

    /// Answers a request; one missing address refuses the whole block, like most devices do.
    pub fn read(&self, request: Request) -> Result<Response, Exception> {
        let first = (request.area, request.start);
        let last = request.start.checked_add(request.count.saturating_sub(1));
        let last = (request.area, last.ok_or(Exception::IllegalAddress)?);
        let values: Vec<u16> = self.cells.range(first..=last).map(|(_, v)| *v).collect();
        if values.len() == usize::from(request.count) {
            Ok(Response(values))
        } else {
            Err(Exception::IllegalAddress)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_are_read_whole_or_not_at_all() {
        let mut image = Image::default();
        image.set(Area::Input, 10, &[1, 2, 3]);
        image.set_bit(Area::Input, 13, 4, true);
        image.set_bit(Area::Input, 13, 0, true);
        image.set_bit(Area::Input, 13, 4, false);
        image.set(Area::Input, 65_535, &[7, 8]);
        let read = |area, start, count| image.read(Request { area, start, count });
        assert_eq!(read(Area::Input, 10, 4), Ok(Response(vec![1, 2, 3, 1])));
        assert_eq!(read(Area::Input, 65_535, 1), Ok(Response(vec![7])));
        assert_eq!(read(Area::Input, 9, 2), Err(Exception::IllegalAddress));
        assert_eq!(read(Area::Input, 65_535, 2), Err(Exception::IllegalAddress));
        assert_eq!(read(Area::Holding, 10, 1), Err(Exception::IllegalAddress));
    }
}
