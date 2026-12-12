#![cfg_attr(not(feature = "std"), no_std)]
extern crate alloc;

pub mod model;
pub mod validate;
pub mod matcher;

#[cfg(feature = "std")]
pub mod pack;
