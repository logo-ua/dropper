//! The part of DROPPER that has no window: a small web server in the local
//! network, which a phone opens by scanning a code.

pub mod hub;
pub mod names;
pub mod net;
pub mod server;
mod words;
mod zip;

pub use hub::{Batch, Config, Hub, Item, Overview, Stage, Way};
pub use net::{addresses, Address, Beacon};
