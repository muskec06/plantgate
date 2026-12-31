// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! MQTT 3.1.1 in our own code (D-100): packets, a client that only listens, over TLS with rustls
//! where it is asked for, and a small broker that plays the devices of the simulator. Nothing here can publish to a broker
//! of others, and the broker takes no values from anybody (D-010).

mod broker;
mod client;
#[cfg(test)]
#[path = "../../stationowl-modbus/tests/noise/mod.rs"]
mod noise;
#[cfg(test)]
mod noisy;
mod packet;
mod secure;

pub use broker::{Broker, MAX_CONNECTIONS};
pub use client::{Client, Error, Login, Message, Refusal};
pub use packet::{MAX_BODY, MAX_TOPIC};
pub use secure::{Distrust, Trust};
