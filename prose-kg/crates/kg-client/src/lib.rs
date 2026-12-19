/// ADR-15 social-feed memory capture & deterministic 3-slot link suggestions.
pub mod capture;
/// Platform adapters converting `kg_core::model::PictureAddress` to/from raw bytes.
pub mod picture;
/// ADR-17 three-thread hexagonal client-server runtime (LSP backend, worker, UI port).
pub mod runtime;
