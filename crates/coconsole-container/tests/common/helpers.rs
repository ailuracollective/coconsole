//! Helpers shared by this crate's integration tests.
//!
//! Generic bounded waits, the rendezvous gate and the root/outer error
//! generic fixtures live in `common::support`; only container-shaped
//! helpers stay here. Each integration test file is its own crate, so
//! shared helpers are pulled in with `mod common;`.
use coconsole_container::{
    ConstructorMode, DependencyOwnership, DependencyRequest, GeneratedServiceDescriptor,
    ServiceIdentity, ServiceIdentityRef, ServiceLifetime, Services,
};

/// Registers one generated service descriptor, panicking on failure.
#[allow(dead_code)]
pub fn register<T: ?Sized + 'static, I: 'static + Send + Sync>(
    services: &mut Services,
    identity: ServiceIdentity<T>,
    lifetime: ServiceLifetime,
    mode: ConstructorMode,
    dependencies: &'static [DependencyRequest],
    invocation: I,
) {
    services
        .register(GeneratedServiceDescriptor::generated(
            identity,
            lifetime,
            mode,
            dependencies,
            invocation,
        ))
        .unwrap();
}

/// Trivial `u32` constructor fixture shared by registry tests.
#[allow(dead_code)]
pub fn build_one() -> u32 {
    1
}

/// An empty declared-dependency list shared by single-service fixtures.
#[allow(dead_code)]
pub const NO_DEPS: &[DependencyRequest] = &[];

/// Trivial async `u32` constructor fixture shared by registry tests.
#[allow(dead_code)]
pub fn build_async_one() -> Pin<Box<dyn Future<Output = u32> + Send>> {
    Box::pin(async move { 1 })
}

/// Builds a frozen registry by running `register` over a fresh composition.
#[allow(dead_code)]
pub fn registry_with(register: impl FnOnce(&mut Services)) -> Registry {
    let mut services = Services::new();
    register(&mut services);
    services.freeze().unwrap()
}

/// Empty erased payload for generated binding fixtures.
#[allow(dead_code)]
pub fn erase_unit() -> Box<dyn std::any::Any + Send + Sync> {
    Box::new(())
}
#[allow(dead_code, unused_imports)]
pub use super::support::{AsyncGate, Gate, OuterError, RootError, run_bounded};
use std::sync::Barrier;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
/// Shorthand for a required, owned typed dependency request.
#[allow(dead_code)]
pub const fn required_dep(
    identity: ServiceIdentityRef,
    type_id: std::any::TypeId,
) -> DependencyRequest {
    DependencyRequest::required_typed(identity, type_id, DependencyOwnership::Owned)
}
/// Shorthand for a required, shared typed dependency request.
#[allow(dead_code)]
pub const fn shared_dep(
    identity: ServiceIdentityRef,
    type_id: std::any::TypeId,
) -> DependencyRequest {
    DependencyRequest::required_typed(identity, type_id, DependencyOwnership::Shared)
}
use coconsole_container::{Registry, TypedInvokeError};
use std::future::Future;
use std::pin::Pin;
use std::sync::Mutex;
/// Serializes the gated async-resolution tests in their binary. The
/// gated tests share one gate; run them one at a time.
#[allow(dead_code)]
pub static GATE_SERIAL: Mutex<()> = Mutex::new(());
/// Tests that reset and assert on `TRANSIENT_BUILDS` must not interleave.
#[allow(dead_code)]
pub static COUNTER_SERIAL: Mutex<()> = Mutex::new(());
/// Shared counters/gate for the async-resolution cases.
#[allow(dead_code)]
pub static TRANSIENT_BUILDS: AtomicUsize = AtomicUsize::new(0);
#[allow(dead_code)]
pub static GATED_BUILDS: AtomicUsize = AtomicUsize::new(0);
#[allow(dead_code)]
pub static GATE: AsyncGate = AsyncGate::new();
/// Cycle-coordination state for the concurrent-initialization cases:
/// first-attempt flags rendezvousing constructors on barriers so the
/// wait cycle forms deterministically, plus the recorded cycle paths.
#[allow(dead_code)]
pub static A_FIRST: AtomicBool = AtomicBool::new(true);
#[allow(dead_code)]
pub static B_FIRST: AtomicBool = AtomicBool::new(true);
#[allow(dead_code)]
pub static C_FIRST: AtomicBool = AtomicBool::new(true);
#[allow(dead_code)]
pub static CYCLE_ENABLED: AtomicBool = AtomicBool::new(true);
#[allow(dead_code)]
pub static PAIR_BARRIER: Barrier = Barrier::new(2);
#[allow(dead_code)]
pub static CHAIN_BARRIER: Barrier = Barrier::new(3);
#[allow(dead_code)]
pub static CYCLE_PATHS: Mutex<Vec<Vec<&'static str>>> = Mutex::new(Vec::new());
/// Resets the cycle-coordination state above to its initial values.
#[allow(dead_code)]
pub fn reset_cycle_state() {
    A_FIRST.store(true, Ordering::SeqCst);
    B_FIRST.store(true, Ordering::SeqCst);
    C_FIRST.store(true, Ordering::SeqCst);
    CYCLE_ENABLED.store(true, Ordering::SeqCst);
    CYCLE_PATHS
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clear();
}
/// Serializes tests that share process-wide counters/statics in this
/// binary (one instance per linked test binary; poison-tolerant).
#[allow(unused_imports)] // Used only by the tests that serialize on it.
pub use super::support::lock_serial as lock_tests;
/// Reader trait fixture shared by the graph/optional trait-binding cases.
#[allow(dead_code)]
pub trait Reader: Send + Sync {
    fn value(&self) -> u32;
}
/// `Reader` implementation fixture.
#[allow(dead_code)]
pub struct Impl(pub u32);
impl Reader for Impl {
    fn value(&self) -> u32 {
        self.0
    }
}
/// Builds the shared `Impl(7)` fixture.
#[allow(dead_code)]
pub fn build_impl() -> Impl {
    Impl(7)
}
/// Build counters for the lazy-initialization cases (per binary).
#[allow(dead_code)]
pub static LEFT_BUILDS: AtomicUsize = AtomicUsize::new(0);
#[allow(dead_code)]
pub static RIGHT_BUILDS: AtomicUsize = AtomicUsize::new(0);
#[allow(dead_code)]
pub static ROOT_BUILDS: AtomicUsize = AtomicUsize::new(0);
#[allow(dead_code)]
pub static UNUSED_BUILDS: AtomicUsize = AtomicUsize::new(0);
#[allow(dead_code)]
pub fn reset_lazy_builds() {
    LEFT_BUILDS.store(0, Ordering::SeqCst);
    RIGHT_BUILDS.store(0, Ordering::SeqCst);
    ROOT_BUILDS.store(0, Ordering::SeqCst);
    UNUSED_BUILDS.store(0, Ordering::SeqCst);
}
/// Build counters for the singleton-resolution cases (per binary).
#[allow(dead_code)]
pub static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
#[allow(dead_code)]
pub static BUILDS: AtomicUsize = AtomicUsize::new(0);
#[allow(dead_code)]
pub fn reset_singleton_counters() {
    NEXT_ID.store(0, Ordering::SeqCst);
    BUILDS.store(0, Ordering::SeqCst);
}
/// Failure/retry state for the singleton-failure-retry cases.
#[allow(dead_code)]
pub static RETRY_BUILDS: AtomicUsize = AtomicUsize::new(0);
#[allow(dead_code)]
pub static FAIL_BUDGET: AtomicUsize = AtomicUsize::new(0);
#[allow(dead_code)]
pub static PANIC_ONCE: AtomicBool = AtomicBool::new(false);
#[allow(dead_code)]
pub static ARM_GATE: AtomicBool = AtomicBool::new(false);
#[allow(dead_code)]
pub static RETRY_GATE: Gate = Gate::new();
#[allow(dead_code)]
pub fn reset_retry_state(fail_budget: usize) {
    RETRY_BUILDS.store(0, Ordering::SeqCst);
    FAIL_BUDGET.store(fail_budget, Ordering::SeqCst);
    PANIC_ONCE.store(false, Ordering::SeqCst);
    ARM_GATE.store(false, Ordering::SeqCst);
    RETRY_GATE.reset();
}
/// Async erased invoker fixture returning `Impl(9)`.
#[allow(dead_code)]
pub fn invoke_impl_async<'a>(
    _services: &'a Registry,
) -> Pin<
    Box<dyn Future<Output = Result<Impl, TypedInvokeError<std::convert::Infallible>>> + Send + 'a>,
> {
    Box::pin(async move { Ok(Impl(9)) })
}
