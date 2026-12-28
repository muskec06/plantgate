// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Modbus TCP with nothing but the standard library: frames, register images, a server and a
//! client. Reading only (D-010): the writing functions are answered with "illegal function".

mod client;
mod frame;
mod image;
mod server;
mod value;

pub use client::{Client, Error};
pub use frame::{Area, Exception, MAX_BITS, MAX_REGISTERS, Request, Response};
pub use image::{Image, Stations};
pub use server::{MAX_CONNECTIONS, Server};
pub use value::{decode, encode, registers};
