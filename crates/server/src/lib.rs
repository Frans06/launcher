//! The Luncher Worker. [`application`] holds the routes and takes every port by injection;
//! the `wasm32` entry point wires it to Cloudflare bindings.

pub mod application;
pub mod ports;

#[cfg(target_arch = "wasm32")]
mod worker_entry;
