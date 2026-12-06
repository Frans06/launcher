//! The Luncher Worker. [`application`] holds the routes and takes every port by injection;
//! the `wasm32` entry point wires it to Cloudflare bindings.

pub mod application;
mod lunch_routes;
pub mod password;
mod places_routes;
pub mod ports;
pub mod session;

#[cfg(target_arch = "wasm32")]
mod worker_entry;
