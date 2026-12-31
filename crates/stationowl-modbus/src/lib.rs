// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Modbus TCP with nothing but the standard library: frames, register images, a server and a
//! client. Reading only (D-010, D-028): the client has no other request, and a server answers the
//! writing functions with "illegal function" unless somebody else answers for it.

mod client;
mod frame;
mod image;
#[cfg(test)]
#[path = "../tests/noise/mod.rs"]
mod noise;
#[cfg(test)]
mod noisy;
mod server;
mod value;

pub use client::{Client, Error};
pub use frame::{Area, Exception, MAX_BITS, MAX_REGISTERS, Request, Response};
pub use image::{Image, Stations};
pub use server::{MAX_CONNECTIONS, Other, Server};
pub use value::{bits, decode, encode, registers};
