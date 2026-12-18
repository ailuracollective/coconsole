//! Static declared dependency graph projection.

mod common;
use common::{Impl, Reader, invoke_impl_async, required_dep};

use std::any::TypeId;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};

use coconsole_container::__macro_support::{
    GeneratedBinding, TypedAsyncServiceInvoker, erase_binding_none, generated_binding,
};
use coconsole_container::{
    ConstructorMode, DependencyGraph, DependencyGraphError, DependencyKind, DependencyOwnership,
    DependencyRequest, GeneratedServiceDescriptor, ServiceCompositionError, ServiceIdentity,
    ServiceIdentityRef, ServiceLifetime, Services,
};

struct Db;
struct Cache {
    _db: Db,
}

static SYNC_CALLS: AtomicUsize = AtomicUsize::new(0);
static ASYNC_CALLS: AtomicUsize = AtomicUsize::new(0);

fn build_db() -> Db {
    SYNC_CALLS.fetch_add(1, Ordering::Relaxed);
    Db
}

fn build_cache(_db: Db) -> Cache {
    ASYNC_CALLS.fetch_add(1, Ordering::Relaxed);
    Cache { _db }
}

#[test]
fn mixed_graph_preserves_identity_ownership_edges_and_absence() {
    const DB: ServiceIdentity<Db> = ServiceIdentity::new("db");
    const CACHE: ServiceIdentity<Cache> = ServiceIdentity::new("cache");
    const FLAG: ServiceIdentity<i32> = ServiceIdentity::new("flag");
    const DEPS: &[DependencyRequest] = &[
        required_dep(DB.as_ref(), TypeId::of::<Db>()),
        DependencyRequest::optional_typed(
            FLAG.as_ref(),
            TypeId::of::<i32>(),
            coconsole_container::DependencyOwnership::Owned,
        ),
    ];

    let mut services = Services::new();
    services
        .register(GeneratedServiceDescriptor::generated(
            DB,
            ServiceLifetime::Transient,
            ConstructorMode::Sync,
            &[],
            build_db as fn() -> Db,
        ))
        .unwrap();
    services
        .register(GeneratedServiceDescriptor::generated(
            CACHE,
            ServiceLifetime::Singleton,
            ConstructorMode::Async,
            DEPS,
            build_cache as fn(Db) -> Cache,
        ))
        .unwrap();
    let registry = services.freeze().unwrap();

    let graph: &DependencyGraph = registry.dependency_graph();
    assert_eq!(graph.len(), 2);
    assert_eq!(SYNC_CALLS.load(Ordering::Relaxed), 0);
    assert_eq!(ASYNC_CALLS.load(Ordering::Relaxed), 0);

    let db = &graph[0];
    assert_eq!(db.name, "db");
    assert_eq!(db.type_id, TypeId::of::<Db>());
    assert_eq!(db.lifetime, ServiceLifetime::Transient);
    assert_eq!(db.constructor_mode, ConstructorMode::Sync);
    assert!(db.dependencies.is_empty());
    assert!(db.binding_target.is_none());

    let cache = &graph[1];
    assert_eq!(cache.name, "cache");
    assert_eq!(cache.type_id, TypeId::of::<Cache>());
    assert_eq!(cache.lifetime, ServiceLifetime::Singleton);
    assert_eq!(cache.constructor_mode, ConstructorMode::Async);
    assert_eq!(cache.dependencies.len(), 2);
    assert_eq!(cache.dependencies[0].identity().name(), "db");
    assert_eq!(cache.dependencies[0].kind(), DependencyKind::Required);
    assert_eq!(cache.dependencies[1].identity().name(), "flag");
    assert_eq!(cache.dependencies[1].kind(), DependencyKind::Optional);

    assert!(!registry.contains("flag"));
    assert!(graph.iter().all(|node| node.name != "flag"));
}

#[test]
fn trait_binding_is_linked_and_constructors_do_not_run() {
    const LOCAL: ServiceIdentity<i32> = ServiceIdentity::new("local");

    fn erase() -> Box<dyn std::any::Any + Send + Sync> {
        Box::new(())
    }
    const BINDING: coconsole_container::__macro_support::GeneratedBinding =
        coconsole_container::__macro_support::generated_binding(
            "reader",
            "local",
            TypeId::of::<i32>(),
            erase,
        );
    static BINDINGS: &[coconsole_container::__macro_support::GeneratedBinding] = &[BINDING];

    let mut services = Services::new();
    services
        .register(
            GeneratedServiceDescriptor::generated(
                LOCAL,
                ServiceLifetime::Singleton,
                ConstructorMode::Sync,
                &[],
                || 7_i32,
            )
            .with_generated_bindings(BINDINGS),
        )
        .unwrap();
    let registry = services.freeze().unwrap();

    let graph = registry.dependency_graph();
    assert_eq!(graph.len(), 2);
    assert_eq!(graph[0].name, "local");
    assert_eq!(graph[0].binding_target, None);
    assert_eq!(graph[1].name, "reader");
    assert_eq!(graph[1].binding_target, Some("local"));
    assert_eq!(graph[1].type_id, TypeId::of::<i32>());
    assert_eq!(graph[1].lifetime, ServiceLifetime::Singleton);
}

#[test]
fn missing_required_target_is_rejected() {
    struct A;
    struct B {
        _a: A,
    }
    static A_CALLS: AtomicUsize = AtomicUsize::new(0);
    static B_CALLS: AtomicUsize = AtomicUsize::new(0);
    fn build_a() -> A {
        A_CALLS.fetch_add(1, Ordering::SeqCst);
        A
    }
    fn build_b(_a: A) -> B {
        B_CALLS.fetch_add(1, Ordering::SeqCst);
        B { _a }
    }

    const A_ID: ServiceIdentity<A> = ServiceIdentity::new("a");
    const B_ID: ServiceIdentity<B> = ServiceIdentity::new("b");
    // b requires "missing", which is not registered
    const B_DEPS: &[DependencyRequest] = &[required_dep(
        ServiceIdentityRef::new("missing"),
        TypeId::of::<A>(),
    )];

    let mut services = Services::new();
    services
        .register(GeneratedServiceDescriptor::generated(
            A_ID,
            ServiceLifetime::Transient,
            ConstructorMode::Sync,
            &[],
            build_a as fn() -> A,
        ))
        .unwrap();
    services
        .register(GeneratedServiceDescriptor::generated(
            B_ID,
            ServiceLifetime::Transient,
            ConstructorMode::Sync,
            B_DEPS,
            build_b as fn(A) -> B,
        ))
        .unwrap();
    let err = match services.freeze() {
        Err(ServiceCompositionError::Graph(error)) => error,
        Err(other) => panic!("unexpected error: {other:?}"),
        Ok(_) => panic!("expected missing dependency rejection"),
    };
    match err {
        coconsole_container::DependencyGraphError::MissingRequired {
            service,
            dependency,
        } => {
            assert_eq!(service, "b");
            assert_eq!(dependency, "missing");
        }
        other => panic!("unexpected error: {other:?}"),
    }
    // No construction occurs.
    assert_eq!(A_CALLS.load(Ordering::SeqCst), 0);
    assert_eq!(B_CALLS.load(Ordering::SeqCst), 0);
    assert_eq!(B_CALLS.load(Ordering::SeqCst), 0);
}

#[test]
fn optional_absent_vs_wrong_type_or_ownership_when_present() {
    struct A;
    struct B;
    const A_ID: ServiceIdentity<A> = ServiceIdentity::new("a");
    const B_ID: ServiceIdentity<B> = ServiceIdentity::new("b");

    // The a service is transient, and b depends optionally on a but requests
    // Shared (singleton) ownership.
    let mut services = Services::new();
    services
        .register(GeneratedServiceDescriptor::generated(
            A_ID,
            ServiceLifetime::Transient,
            ConstructorMode::Sync,
            &[],
            || A,
        ))
        .unwrap();
    const DEPS: &[DependencyRequest] = &[DependencyRequest::optional_typed(
        A_ID.as_ref(),
        TypeId::of::<A>(),
        coconsole_container::DependencyOwnership::Shared,
    )];
    services
        .register(GeneratedServiceDescriptor::generated(
            B_ID,
            ServiceLifetime::Transient,
            ConstructorMode::Sync,
            DEPS,
            || B,
        ))
        .unwrap();
    let err = match services.freeze() {
        Err(ServiceCompositionError::Graph(error)) => error,
        Err(other) => panic!("unexpected error: {other:?}"),
        Ok(_) => panic!("expected ownership mismatch rejection"),
    };
    assert!(matches!(
        err,
        coconsole_container::DependencyGraphError::OwnershipMismatch { .. }
    ));

    // An absent optional target produces no error from graph validation.
    let mut services2 = Services::new();
    const C_ID: ServiceIdentity<B> = ServiceIdentity::new("c");
    const DEPS2: &[DependencyRequest] = &[DependencyRequest::optional_typed(
        ServiceIdentityRef::new("nope"),
        TypeId::of::<A>(),
        coconsole_container::DependencyOwnership::Owned,
    )];
    services2
        .register(GeneratedServiceDescriptor::generated(
            C_ID,
            ServiceLifetime::Transient,
            ConstructorMode::Sync,
            DEPS2,
            || B,
        ))
        .unwrap();
    let registry2 = services2.freeze().unwrap();
    assert!(registry2.validate().is_ok());
}

#[test]
fn sync_sync_async_precise_failing_path() {
    struct S1;
    struct S2;
    struct A;

    const I1: ServiceIdentity<S1> = ServiceIdentity::new("s1");
    const I2: ServiceIdentity<S2> = ServiceIdentity::new("s2");
    const IA: ServiceIdentity<A> = ServiceIdentity::new("a");
    const ROOT_ID: ServiceIdentity<S1> = ServiceIdentity::new("root");

    const S2_DEPS: &[DependencyRequest] = &[required_dep(IA.as_ref(), TypeId::of::<A>())];
    const ROOT_DEPS: &[DependencyRequest] = &[DependencyRequest::required_typed(
        I2.as_ref(),
        TypeId::of::<S2>(),
        coconsole_container::DependencyOwnership::Owned,
    )];

    let mut services = Services::new();
    services
        .register(GeneratedServiceDescriptor::generated(
            ROOT_ID,
            ServiceLifetime::Transient,
            ConstructorMode::Sync,
            ROOT_DEPS,
            || S1,
        ))
        .unwrap();
    services
        .register(GeneratedServiceDescriptor::generated(
            I2,
            ServiceLifetime::Transient,
            ConstructorMode::Sync,
            S2_DEPS,
            |_a: A| S2,
        ))
        .unwrap();
    services
        .register(GeneratedServiceDescriptor::generated(
            IA,
            ServiceLifetime::Transient,
            ConstructorMode::Async,
            &[],
            || A,
        ))
        .unwrap();
    services
        .register(GeneratedServiceDescriptor::generated(
            I1,
            ServiceLifetime::Transient,
            ConstructorMode::Sync,
            &[],
            || S1,
        ))
        .unwrap();
    let err = match services.freeze() {
        Err(ServiceCompositionError::Graph(error)) => error,
        Err(other) => panic!("unexpected error: {other:?}"),
        Ok(_) => panic!("expected sync/async incompatibility rejection"),
    };
    assert_eq!(
        format!("{err}"),
        "synchronous dependency chain is incompatible with async: root -> s2 -> a"
    );
    match err {
        coconsole_container::DependencyGraphError::SyncAsyncIncompatibility { path } => {
            assert_eq!(path, vec!["root", "s2", "a"]);
        }
        other => panic!("unexpected: {other:?}"),
    }
}

#[test]
fn successful_mixed_graph_validates() {
    struct Db;
    struct Cache {
        _db: Db,
    }
    const DB_ID: ServiceIdentity<Db> = ServiceIdentity::new("db");
    const CACHE_ID: ServiceIdentity<Cache> = ServiceIdentity::new("cache");
    const DEPS: &[DependencyRequest] = &[required_dep(DB_ID.as_ref(), TypeId::of::<Db>())];
    let mut services = Services::new();
    services
        .register(GeneratedServiceDescriptor::generated(
            DB_ID,
            ServiceLifetime::Transient,
            ConstructorMode::Sync,
            &[],
            || Db,
        ))
        .unwrap();
    services
        .register(GeneratedServiceDescriptor::generated(
            CACHE_ID,
            ServiceLifetime::Singleton,
            ConstructorMode::Async,
            DEPS,
            |db: Db| Cache { _db: db },
        ))
        .unwrap();
    let registry = services.freeze().unwrap();
    assert!(registry.validate().is_ok());
    // Integrated resolution of cache would construct, but validation alone does not.
}

const NO_DEPS: &[DependencyRequest] = &[];

fn build_one() -> u32 {
    1
}

fn build_async_one() -> Pin<Box<dyn Future<Output = u32> + Send>> {
    Box::pin(async move { 1 })
}

fn build_sync_root() -> u32 {
    3
}

const IMPL_ASYNC_ID: ServiceIdentity<Impl> = ServiceIdentity::new("implsvc_async");

#[test]
fn validate_sync_handler_rejects_async_roots_and_transitive_async() {
    const ASYNC_SVC: ServiceIdentity<u32> = ServiceIdentity::new("async_svc");

    let mut services = Services::new();
    services
        .register(GeneratedServiceDescriptor::generated(
            ASYNC_SVC,
            ServiceLifetime::Singleton,
            ConstructorMode::Async,
            NO_DEPS,
            build_async_one as fn() -> Pin<Box<dyn Future<Output = u32> + Send>>,
        ))
        .unwrap();
    let registry = services.freeze().unwrap();

    let err = registry
        .validate_sync_handler("handler", &["async_svc"])
        .expect_err("async root rejected");
    assert_eq!(
        err,
        DependencyGraphError::SyncAsyncIncompatibility {
            path: vec!["handler", "async_svc"]
        }
    );

    assert!(
        registry
            .validate_sync_handler("handler", &["missing_root"])
            .is_ok()
    );
}

#[test]
fn validate_sync_handler_accepts_all_sync_chains() {
    const LEAF: ServiceIdentity<u32> = ServiceIdentity::new("leaf");
    const ROOT: ServiceIdentity<u32> = ServiceIdentity::new("root");
    const DEPS: &[DependencyRequest] = &[DependencyRequest::required_typed(
        LEAF.as_ref(),
        TypeId::of::<u32>(),
        DependencyOwnership::Owned,
    )];

    let mut services = Services::new();
    services
        .register(GeneratedServiceDescriptor::generated(
            LEAF,
            ServiceLifetime::Transient,
            ConstructorMode::Sync,
            NO_DEPS,
            build_one as fn() -> u32,
        ))
        .unwrap();
    services
        .register(GeneratedServiceDescriptor::generated(
            ROOT,
            ServiceLifetime::Transient,
            ConstructorMode::Sync,
            DEPS,
            build_sync_root as fn() -> u32,
        ))
        .unwrap();
    let registry = services.freeze().unwrap();

    assert!(registry.validate_sync_handler("handler", &["root"]).is_ok());
    assert!(registry.validate().is_ok());
}

#[test]
fn validate_sync_handler_repeated_calls_on_same_registry_are_deterministic() {
    const ASYNC_SVC: ServiceIdentity<u32> = ServiceIdentity::new("async_svc");
    const ISOLATED: ServiceIdentity<u32> = ServiceIdentity::new("isolated");

    let mut services = Services::new();
    services
        .register(GeneratedServiceDescriptor::generated(
            ASYNC_SVC,
            ServiceLifetime::Singleton,
            ConstructorMode::Async,
            NO_DEPS,
            build_async_one as fn() -> Pin<Box<dyn Future<Output = u32> + Send>>,
        ))
        .unwrap();
    services
        .register(GeneratedServiceDescriptor::generated(
            ISOLATED,
            ServiceLifetime::Transient,
            ConstructorMode::Sync,
            NO_DEPS,
            build_one as fn() -> u32,
        ))
        .unwrap();
    let registry = services.freeze().unwrap();
    assert!(registry.validate().is_ok());

    // Repeated handler validation of the same frozen registry must report the
    // identical diagnostic, while unrelated and missing roots stay valid.
    for _ in 0..3 {
        let err = registry
            .validate_sync_handler("handler", &["async_svc"])
            .expect_err("async root rejected on every call");
        assert_eq!(
            err,
            DependencyGraphError::SyncAsyncIncompatibility {
                path: vec!["handler", "async_svc"]
            }
        );
        assert!(
            registry
                .validate_sync_handler("handler", &["isolated"])
                .is_ok()
        );
        assert!(
            registry
                .validate_sync_handler("handler", &["missing_root"])
                .is_ok()
        );
    }
}

#[test]
fn validate_allows_legacy_unknown_dependency_shape() {
    const DB: ServiceIdentity<u32> = ServiceIdentity::new("db");
    const SVC: ServiceIdentity<u32> = ServiceIdentity::new("svc");
    const LEGACY: &[DependencyRequest] =
        &[DependencyRequest::required(ServiceIdentityRef::new("db"))];

    let mut services = Services::new();
    services
        .register(GeneratedServiceDescriptor::generated(
            DB,
            ServiceLifetime::Transient,
            ConstructorMode::Sync,
            NO_DEPS,
            build_one as fn() -> u32,
        ))
        .unwrap();
    services
        .register(GeneratedServiceDescriptor::generated(
            SVC,
            ServiceLifetime::Transient,
            ConstructorMode::Sync,
            LEGACY,
            build_sync_root as fn() -> u32,
        ))
        .unwrap();

    assert!(services.freeze().unwrap().validate().is_ok());
}

#[test]
fn validate_rejects_unknown_ownership_with_mismatched_type() {
    const DB: ServiceIdentity<u32> = ServiceIdentity::new("db");
    const SVC: ServiceIdentity<u32> = ServiceIdentity::new("svc");
    const MIXED: &[DependencyRequest] = &[DependencyRequest::required_typed(
        ServiceIdentityRef::new("db"),
        TypeId::of::<u64>(),
        DependencyOwnership::Unknown,
    )];

    let mut services = Services::new();
    services
        .register(GeneratedServiceDescriptor::generated(
            DB,
            ServiceLifetime::Transient,
            ConstructorMode::Sync,
            NO_DEPS,
            build_one as fn() -> u32,
        ))
        .unwrap();
    services
        .register(GeneratedServiceDescriptor::generated(
            SVC,
            ServiceLifetime::Transient,
            ConstructorMode::Sync,
            MIXED,
            build_sync_root as fn() -> u32,
        ))
        .unwrap();

    let err = match services.freeze() {
        Err(ServiceCompositionError::Graph(error)) => error,
        Err(other) => panic!("unexpected error: {other:?}"),
        Ok(_) => panic!("expected type mismatch rejection"),
    };
    assert!(
        matches!(err, DependencyGraphError::TypeMismatch { .. }),
        "{err:?}"
    );
}

#[test]
fn validate_sync_handler_follows_binding_edges_to_async() {
    let binding = generated_binding(
        "reader",
        "implsvc_async",
        TypeId::of::<dyn Reader>(),
        erase_binding_none,
    );
    let bindings: &'static [GeneratedBinding] = Box::leak(Box::new([binding]));

    let mut services = Services::new();
    services
        .register(
            GeneratedServiceDescriptor::generated(
                IMPL_ASYNC_ID,
                ServiceLifetime::Singleton,
                ConstructorMode::Async,
                NO_DEPS,
                TypedAsyncServiceInvoker::<Impl, std::convert::Infallible>(invoke_impl_async),
            )
            .with_generated_bindings(bindings),
        )
        .unwrap();
    let err = match services.freeze() {
        Err(ServiceCompositionError::Graph(error)) => error,
        Err(other) => panic!("unexpected error: {other:?}"),
        Ok(_) => panic!("expected sync binding edge to async rejection"),
    };
    assert_eq!(
        err,
        DependencyGraphError::SyncAsyncIncompatibility {
            path: vec!["reader", "implsvc_async"]
        }
    );
}

#[test]
fn compose_validates_the_declared_graph_before_returning_a_registry() {
    struct A;
    fn build() -> A {
        A
    }
    const A_ID: ServiceIdentity<A> = ServiceIdentity::new("compose_a");
    const MISSING: &[DependencyRequest] = &[required_dep(
        ServiceIdentityRef::new("missing"),
        TypeId::of::<A>(),
    )];

    let invalid = Services::compose(|services| {
        services.register(GeneratedServiceDescriptor::generated(
            A_ID,
            ServiceLifetime::Transient,
            ConstructorMode::Sync,
            MISSING,
            build as fn() -> A,
        ))?;
        Ok(())
    });
    assert_eq!(
        invalid.unwrap_err(),
        ServiceCompositionError::Graph(DependencyGraphError::MissingRequired {
            service: "compose_a",
            dependency: "missing",
        })
    );

    let valid = Services::compose(|services| {
        services.register(GeneratedServiceDescriptor::generated(
            A_ID,
            ServiceLifetime::Transient,
            ConstructorMode::Sync,
            &[],
            build as fn() -> A,
        ))?;
        Ok(())
    });
    assert_eq!(valid.expect("valid composition freezes").len(), 1);
}
