//! Runtime coordination for dependency resolution.
//!
//! The wait-for graph turns would-be cross-task deadlocks into cycle
//! errors before they block, and the scope guards bound nested resolution
//! depth and track active lease frames. This crate is runtime-neutral: it
//! uses only std threads, condvars and wakers, and starts no executor.

pub mod wait_edges;
