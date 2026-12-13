#![cfg_attr(not(feature = "std"), no_std)]
extern crate alloc;

pub mod model;
pub mod validate;
pub mod matcher;
/// for words that should not be aliased, etc
pub mod common_words;

#[cfg(feature = "std")]
pub mod pack;
