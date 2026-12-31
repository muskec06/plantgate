// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Frames as bytes. A frame is a 7-byte header (transaction, protocol 0, length, station) and a
//! body of a function code and its data.

/// Most registers and bits one request may ask for, from the protocol's 253-byte body.
pub const MAX_REGISTERS: u16 = 125;
pub const MAX_BITS: u16 = 2000;
pub(crate) const HEADER: usize = 7;
/// Largest body.
pub(crate) const MAX_BODY: usize = 253;

/// The four address spaces of a device.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Area {
    Coil,
    Discrete,
    Holding,
    Input,
}

impl Area {
    /// The word of the `.plant` language.
    pub fn from_word(word: &str) -> Option<Area> {
        match word {
            "coil" => Some(Area::Coil),
            "discrete" => Some(Area::Discrete),
            "holding" => Some(Area::Holding),
            "input" => Some(Area::Input),
            _ => None,
        }
    }

    /// The function code that reads it.
    fn function(self) -> u8 {
        match self {
            Area::Coil => 1,
            Area::Discrete => 2,
            Area::Holding => 3,
            Area::Input => 4,
        }
    }

    fn of_function(function: u8) -> Option<Area> {
        [Area::Coil, Area::Discrete, Area::Holding, Area::Input]
            .into_iter()
            .find(|a| a.function() == function)
    }

    pub fn is_bits(self) -> bool {
        matches!(self, Area::Coil | Area::Discrete)
    }

    pub fn max_count(self) -> u16 {
        if self.is_bits() {
            MAX_BITS
        } else {
            MAX_REGISTERS
        }
    }
}

/// Why a device refuses a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exception {
    IllegalFunction,
    IllegalAddress,
    IllegalValue,
    /// The device has something else to do; the same request is right a little later.
    Busy,
    /// A gateway's answer for a station that does not exist.
    NoStation,
    /// A code this crate has no name for.
    Other(u8),
}

impl Exception {
    pub fn code(self) -> u8 {
        match self {
            Exception::IllegalFunction => 1,
            Exception::IllegalAddress => 2,
            Exception::IllegalValue => 3,
            Exception::Busy => 6,
            Exception::NoStation => 11,
            Exception::Other(code) => code,
        }
    }

    fn from_code(code: u8) -> Exception {
        match code {
            1 => Exception::IllegalFunction,
            2 => Exception::IllegalAddress,
            3 => Exception::IllegalValue,
            6 => Exception::Busy,
            11 => Exception::NoStation,
            code => Exception::Other(code),
        }
    }
}

/// A request to read a block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    pub area: Area,
    pub start: u16,
    pub count: u16,
}

/// What comes back: one number per register, or 0 and 1 per bit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response(pub Vec<u16>);

/// The header in front of a body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Header {
    pub transaction: u16,
    pub station: u8,
    /// Bytes of the body that follows.
    pub body: usize,
}

impl Header {
    /// `None` when this is not Modbus TCP or the length is impossible; the stream cannot be
    /// trusted after that.
    pub fn decode(bytes: [u8; HEADER]) -> Option<Header> {
        let word = |i: usize| u16::from_be_bytes([bytes[i], bytes[i + 1]]);
        // the length counts the station byte
        let body = usize::from(word(4)).checked_sub(1)?;
        (word(2) == 0 && (1..=MAX_BODY).contains(&body)).then_some(Header {
            transaction: word(0),
            station: bytes[6],
            body,
        })
    }
}

/// A whole frame around a body.
pub(crate) fn frame(transaction: u16, station: u8, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER + body.len());
    out.extend(transaction.to_be_bytes());
    out.extend([0, 0]);
    out.extend((body.len() as u16 + 1).to_be_bytes());
    out.push(station);
    out.extend(body);
    out
}

impl Request {
    pub fn encode(self) -> Vec<u8> {
        let mut body = vec![self.area.function()];
        body.extend(self.start.to_be_bytes());
        body.extend(self.count.to_be_bytes());
        body
    }

    /// Reads a request body, or says how to refuse it.
    pub fn decode(body: &[u8]) -> Result<Request, Exception> {
        let area = body.first().and_then(|f| Area::of_function(*f));
        let area = area.ok_or(Exception::IllegalFunction)?;
        let &[_, a, b, c, d] = body else {
            return Err(Exception::IllegalValue);
        };
        let (start, count) = (u16::from_be_bytes([a, b]), u16::from_be_bytes([c, d]));
        if count == 0 || count > area.max_count() {
            return Err(Exception::IllegalValue);
        }
        if u32::from(start) + u32::from(count) > 0x1_0000 {
            return Err(Exception::IllegalAddress);
        }
        Ok(Request { area, start, count })
    }
}

/// The answer to a request body; `function` is its first byte.
pub(crate) fn encode_answer(function: u8, answer: &Result<(Area, Response), Exception>) -> Vec<u8> {
    let (area, values) = match answer {
        Err(exception) => return vec![function | 0x80, exception.code()],
        Ok((area, Response(values))) => (area, values),
    };
    let data: Vec<u8> = if area.is_bits() {
        let pack = |bits: &[u16]| {
            let bits = bits.iter().enumerate();
            bits.fold(0, |byte, (i, bit)| byte | (u8::from(*bit != 0) << i))
        };
        values.chunks(8).map(pack).collect()
    } else {
        values.iter().flat_map(|v| v.to_be_bytes()).collect()
    };
    let mut body = vec![function, data.len() as u8];
    body.extend(data);
    body
}

/// Reads the answer to `request`. The outer `None`: the bytes are not an answer to it.
pub(crate) fn decode_answer(request: Request, body: &[u8]) -> Option<Result<Response, Exception>> {
    let function = request.area.function();
    if let &[code, exception] = body
        && code == function | 0x80
    {
        return Some(Err(Exception::from_code(exception)));
    }
    let count = usize::from(request.count);
    let bits = request.area.is_bits();
    let expected = if bits { count.div_ceil(8) } else { count * 2 };
    let (&[code, length], data) = body.split_first_chunk::<2>()?;
    if code != function || usize::from(length) != expected || data.len() != expected {
        return None;
    }
    let values = if bits {
        (0..count)
            .map(|i| u16::from(data[i / 8] >> (i % 8) & 1))
            .collect()
    } else {
        data.as_chunks::<2>()
            .0
            .iter()
            .map(|b| u16::from_be_bytes(*b))
            .collect()
    };
    Some(Ok(Response(values)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const READ: Request = Request {
        area: Area::Holding,
        start: 0x006B,
        count: 3,
    };

    #[test]
    fn known_frames_byte_by_byte() {
        let body = READ.encode();
        assert_eq!(body, [0x03, 0x00, 0x6B, 0x00, 0x03]);
        let bytes = [0x15, 0x01, 0, 0, 0, 6, 0x11, 0x03, 0x00, 0x6B, 0x00, 0x03];
        assert_eq!(frame(0x1501, 0x11, &body), bytes);
        let header = Header::decode(bytes[..7].try_into().unwrap()).unwrap();
        assert_eq!(
            (header.transaction, header.station, header.body),
            (0x1501, 0x11, 5)
        );
        assert_eq!(Request::decode(&body), Ok(READ));

        let values = Response(vec![0x022B, 0, 0x64]);
        let answer = encode_answer(3, &Ok((Area::Holding, values.clone())));
        assert_eq!(answer, [0x03, 0x06, 0x02, 0x2B, 0x00, 0x00, 0x00, 0x64]);
        assert_eq!(decode_answer(READ, &answer), Some(Ok(values)));
    }

    #[test]
    fn bits_are_packed_lowest_first() {
        let request = Request {
            area: Area::Coil,
            start: 0,
            count: 10,
        };
        let bits = Response(vec![1, 0, 1, 1, 0, 0, 1, 1, 1, 0]);
        let answer = encode_answer(1, &Ok((Area::Coil, bits.clone())));
        assert_eq!(answer, [0x01, 0x02, 0xCD, 0x01]);
        assert_eq!(decode_answer(request, &answer), Some(Ok(bits)));
    }

    #[test]
    fn wrong_requests_are_refused() {
        let refused = |body: &[u8]| Request::decode(body).unwrap_err();
        // every writing function, and an empty body
        for function in [0, 5, 6, 15, 16, 22, 23, 0x2B, 0x83] {
            assert_eq!(refused(&[function, 0, 0, 0, 1]), Exception::IllegalFunction);
        }
        assert_eq!(refused(&[]), Exception::IllegalFunction);
        assert_eq!(refused(&[3, 0, 0, 0]), Exception::IllegalValue);
        assert_eq!(refused(&[3, 0, 0, 0, 1, 0]), Exception::IllegalValue);
        assert_eq!(refused(&[3, 0, 0, 0, 0]), Exception::IllegalValue);
        assert_eq!(refused(&[3, 0, 0, 0, 126]), Exception::IllegalValue);
        assert_eq!(refused(&[1, 0, 0, 0x07, 0xD1]), Exception::IllegalValue);
        assert_eq!(refused(&[3, 0xFF, 0xFF, 0, 2]), Exception::IllegalAddress);
        assert!(Request::decode(&[3, 0xFF, 0xFF, 0, 1]).is_ok());
    }

    #[test]
    fn wrong_headers_are_refused() {
        let header =
            |protocol: u8, high: u8, low: u8| Header::decode([0, 1, 0, protocol, high, low, 1]);
        assert!(header(0, 0, 6).is_some());
        assert!(header(1, 0, 6).is_none());
        assert!(header(0, 0, 0).is_none());
        assert!(header(0, 0, 1).is_none());
        assert!(header(0, 0, 254).is_some());
        assert!(header(0, 0, 255).is_none());
        assert!(header(0, 255, 255).is_none());
    }

    #[test]
    fn wrong_answers_are_refused() {
        assert_eq!(
            decode_answer(READ, &[0x83, 2]),
            Some(Err(Exception::IllegalAddress))
        );
        assert_eq!(decode_answer(READ, &[0x83, 6]), Some(Err(Exception::Busy)));
        let wrong: [&[u8]; 6] = [
            &[],
            &[3],
            &[0x84, 2],
            &[4, 6, 0, 0, 0, 0, 0, 0],
            &[3, 6, 0, 0, 0, 0, 0],
            &[3, 4, 0, 0, 0, 0],
        ];
        for body in wrong {
            assert_eq!(decode_answer(READ, body), None, "{body:?}");
        }
    }
}
