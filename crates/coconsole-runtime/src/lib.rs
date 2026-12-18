//! Runtime coordination for dependency resolution.
//!
//! The wait-for graph turns would-be cross-task deadlocks into cycle
//! errors before they block; the container's singleton resolution builds
//! on it. This crate is runtime-neutral: it uses only std threads, condvars
//! and wakers, and starts no executor.

pub mod wait_edges;
