//! Resolution cost scaling with registry size.
//!
//! Run with `cargo bench -p coconsole-container --bench resolution_scaling`.
//! Complements `examples/resolution_cost.rs` (fixed-size scenarios) with
//! the size grid the Tier B questions need: warm singleton hit vs
//! registry size, freeze+validate at 1024 nodes, and repeated failure
//! on a cyclic graph. Mean ns/op in one process on one host.

use std::any::TypeId;
use std::hint::black_box;
use std::time::Instant;

use coconsole_container::{
    ConstructorMode, DependencyOwnership, DependencyRequest, FrozenServices, ServiceDescriptor,
    ServiceIdentity, ServiceIdentityRef, ServiceLifetime, Services,
};

struct Root;
struct Node;

fn build_root() -> Root {
    Root
}

const ROOT_ID: ServiceIdentity<Root> = ServiceIdentity::new("root");

fn measure(label: &str, iterations: u32, mut run: impl FnMut()) {
    run();
    let start = Instant::now();
    for _ in 0..iterations {
        run();
    }
    let elapsed = start.elapsed();
    println!(
        "{label}: {} ns/op over {iterations} iterations",
        elapsed.as_nanos() / u128::from(iterations)
    );
}

fn chain_registry(nodes: usize) -> FrozenServices {
    let mut services = Services::new();
    let mut previous: Option<ServiceIdentityRef> = None;
    for index in 0..nodes {
        let name: &'static str = Box::leak(format!("node_{index}").into_boxed_str());
        let identity = ServiceIdentity::<Node>::new(name);
        let deps: &'static [DependencyRequest] = match previous {
            Some(previous) => Box::leak(
                vec![DependencyRequest::required_typed(
                    previous,
                    TypeId::of::<Node>(),
                    DependencyOwnership::Owned,
                )]
                .into_boxed_slice(),
            ),
            None => &[],
        };
        services
            .register(ServiceDescriptor::generated(
                identity,
                ServiceLifetime::Transient,
                ConstructorMode::Sync,
                deps,
                || Node,
            ))
            .expect("chain descriptors register");
        previous = Some(identity.as_ref());
    }
    services.freeze()
}

/// One warm singleton plus `fillers` unrelated transient entries.
fn warm_singleton_with_fillers(fillers: usize) -> FrozenServices {
    let mut services = Services::new();
    services
        .register(ServiceDescriptor::generated(
            ROOT_ID,
            ServiceLifetime::Singleton,
            ConstructorMode::Sync,
            &[],
            build_root as fn() -> Root,
        ))
        .expect("singleton registers");
    for index in 0..fillers {
        let name: &'static str = Box::leak(format!("filler_{index}").into_boxed_str());
        services
            .register(ServiceDescriptor::generated(
                ServiceIdentity::<Node>::new(name),
                ServiceLifetime::Transient,
                ConstructorMode::Sync,
                &[],
                || Node,
            ))
            .expect("filler registers");
    }
    let registry = services.freeze();
    black_box(
        registry
            .resolve_singleton::<Root, fn() -> Root>(ROOT_ID)
            .expect("singleton warms"),
    );
    registry
}

fn cyclic_registry() -> FrozenServices {
    let a = ServiceIdentity::<Node>::new("cyc_a");
    let b = ServiceIdentity::<Node>::new("cyc_b");
    let deps_a: &'static [DependencyRequest] = Box::leak(
        vec![DependencyRequest::required_typed(
            b.as_ref(),
            TypeId::of::<Node>(),
            DependencyOwnership::Owned,
        )]
        .into_boxed_slice(),
    );
    let deps_b: &'static [DependencyRequest] = Box::leak(
        vec![DependencyRequest::required_typed(
            a.as_ref(),
            TypeId::of::<Node>(),
            DependencyOwnership::Owned,
        )]
        .into_boxed_slice(),
    );
    let mut services = Services::new();
    services
        .register(ServiceDescriptor::generated(
            a,
            ServiceLifetime::Transient,
            ConstructorMode::Sync,
            deps_a,
            || Node,
        ))
        .expect("a registers");
    services
        .register(ServiceDescriptor::generated(
            b,
            ServiceLifetime::Transient,
            ConstructorMode::Sync,
            deps_b,
            || Node,
        ))
        .expect("b registers");
    services.freeze()
}

fn main() {
    for fillers in [0_usize, 9, 99, 999] {
        let registry = warm_singleton_with_fillers(fillers);
        let total = fillers + 1;
        measure(
            &format!("singleton_cached_hit_entries_{total}"),
            20_000,
            || {
                black_box(
                    registry
                        .resolve_singleton::<Root, fn() -> Root>(ROOT_ID)
                        .expect("singleton resolves"),
                );
            },
        );
    }

    measure("register_freeze_validate_chain_1024", 30, || {
        let registry = chain_registry(1024);
        let _ = black_box(registry.validate());
    });

    // Repeated resolution against a cyclic graph: validation fails with
    // the same cached error each time; this prices the per-call path.
    let cyclic = cyclic_registry();
    let a = ServiceIdentity::<Node>::new("cyc_a");
    measure("cyclic_failed_resolve_2node", 20_000, || {
        let failure = cyclic.resolve_transient::<Node, fn() -> Node>(a);
        assert!(failure.is_err(), "cyclic graph must fail validation");
        let _ = black_box(failure);
    });
}
