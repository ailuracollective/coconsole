//! Consolidated resolution diagnostics contract.
//!
//! Feature suites cover which variant each failure produces; this suite
//! covers the rendered contract behind those variants: the service and dependency
//! names, dependency paths, and preserved causes a caller can rely on when
//! reporting a registration, graph, or resolution failure.

use std::any::{Any, TypeId};
use std::error::Error;

mod common;
use common::required_dep;
use common::{OuterError, RootError};

use coconsole_container::__macro_support::{ErasedInvokeError, erase_dependency_error};
use coconsole_container::{
    ConstructorMode, DependencyGraphError, DependencyOwnership, DependencyRequest,
    GeneratedServiceDescriptor, Registry, RegistryError, ResolveError, ServiceCompositionError,
    ServiceIdentity, ServiceIdentityRef, ServiceLifetime, ServiceRegistrationError, Services,
};

#[derive(Debug)]
struct A;
#[derive(Debug)]
struct B;
#[derive(Debug)]
struct Local;

fn chain_messages(error: &(dyn Error + 'static)) -> Vec<String> {
    let mut messages = Vec::new();
    let mut current: Option<&(dyn Error + 'static)> = Some(error);
    while let Some(cause) = current {
        messages.push(format!("{cause}"));
        current = cause.source();
    }
    messages
}

fn build_a() -> A {
    A
}

fn build_outer() -> Result<Local, OuterError> {
    Err(OuterError(RootError))
}

#[test]
fn missing_dependency_names_service_and_dependency_at_graph_and_runtime() {
    const A_ID: ServiceIdentity<A> = ServiceIdentity::new("a");
    const B_ID: ServiceIdentity<B> = ServiceIdentity::new("b");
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
            || B,
        ))
        .unwrap();
    let graph_err = match services.freeze() {
        Err(ServiceCompositionError::Graph(error)) => error,
        Err(other) => panic!("unexpected error: {other:?}"),
        Ok(_) => panic!("expected missing dependency rejection"),
    };
    assert_eq!(
        graph_err,
        DependencyGraphError::MissingRequired {
            service: "b",
            dependency: "missing",
        }
    );
    assert_eq!(
        format!("{graph_err}"),
        "service 'b' requires missing dependency 'missing'"
    );
    assert!(graph_err.source().is_none());

    // A runtime lookup of an unregistered key reports the key alone.
    let empty = Services::new().freeze().unwrap();
    let missing = empty
        .resolver()
        .resolve_transient::<A, fn() -> A>(A_ID)
        .unwrap_err();
    assert_eq!(
        missing,
        ResolveError::Structural(RegistryError::Missing { name: "a" })
    );
    assert_eq!(format!("{missing}"), "service 'a' is not registered");
    assert!(missing.source().is_none());
}

#[test]
fn registration_diagnostics_name_the_rejected_key_and_keep_the_builder_usable() {
    const CACHE_ID: ServiceIdentity<A> = ServiceIdentity::new("cache");

    let mut services = Services::new();
    services
        .register(GeneratedServiceDescriptor::generated(
            CACHE_ID,
            ServiceLifetime::Transient,
            ConstructorMode::Sync,
            &[],
            build_a as fn() -> A,
        ))
        .unwrap();

    let duplicate = services
        .register(GeneratedServiceDescriptor::generated(
            CACHE_ID,
            ServiceLifetime::Transient,
            ConstructorMode::Sync,
            &[],
            build_a as fn() -> A,
        ))
        .unwrap_err();
    assert_eq!(
        duplicate,
        ServiceRegistrationError::Duplicate { name: "cache" }
    );
    assert_eq!(duplicate.name(), "cache");
    assert_eq!(
        format!("{duplicate}"),
        "service 'cache' is already registered"
    );
    assert!(duplicate.source().is_none());

    let ghost = services
        .replace(GeneratedServiceDescriptor::generated(
            ServiceIdentity::<A>::new("ghost"),
            ServiceLifetime::Transient,
            ConstructorMode::Sync,
            &[],
            build_a as fn() -> A,
        ))
        .unwrap_err();
    assert_eq!(ghost, ServiceRegistrationError::Missing { name: "ghost" });
    assert_eq!(format!("{ghost}"), "service 'ghost' is not registered");

    // The builder survives every rejected declaration above.
    let registry = services.freeze().unwrap();
    assert_eq!(registry.len(), 1);
    assert!(registry.contains("cache"));
}

#[test]
fn incompatible_dependency_diagnostics_attribute_both_sides() {
    #[derive(Debug)]
    struct Other;

    const A_ID: ServiceIdentity<A> = ServiceIdentity::new("a");
    const B_ID: ServiceIdentity<B> = ServiceIdentity::new("b");

    // Registered type identity differs from the declared request.
    const TYPE_DEPS: &[DependencyRequest] = &[required_dep(A_ID.as_ref(), TypeId::of::<Other>())];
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
            TYPE_DEPS,
            || B,
        ))
        .unwrap();
    let err = match services.freeze() {
        Err(ServiceCompositionError::Graph(error)) => error,
        Err(other) => panic!("unexpected error: {other:?}"),
        Ok(_) => panic!("expected type mismatch rejection"),
    };
    assert_eq!(
        err,
        DependencyGraphError::TypeMismatch {
            service: "b",
            dependency: "a",
            expected: TypeId::of::<Other>(),
            found: TypeId::of::<A>(),
        }
    );
    assert_eq!(
        format!("{err}"),
        format!(
            "service 'b' dependency 'a' type mismatch: expected {:?}, found {:?}",
            TypeId::of::<Other>(),
            TypeId::of::<A>()
        )
    );

    // Registered lifetime differs from the declared ownership.
    const OWNERSHIP_DEPS: &[DependencyRequest] = &[DependencyRequest::optional_typed(
        A_ID.as_ref(),
        TypeId::of::<A>(),
        DependencyOwnership::Shared,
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
            OWNERSHIP_DEPS,
            || B,
        ))
        .unwrap();
    let err = match services.freeze() {
        Err(ServiceCompositionError::Graph(error)) => error,
        Err(other) => panic!("unexpected error: {other:?}"),
        Ok(_) => panic!("expected ownership mismatch rejection"),
    };
    assert_eq!(
        err,
        DependencyGraphError::OwnershipMismatch {
            service: "b",
            dependency: "a",
            requested: DependencyOwnership::Shared,
            found: ServiceLifetime::Transient,
        }
    );
    assert_eq!(
        format!("{err}"),
        "service 'b' dependency 'a' ownership mismatch: requested Shared, \
         target lifetime Transient"
    );
}

const OUTER_ID: ServiceIdentity<Local> = ServiceIdentity::new("outer");

#[test]
fn constructor_failure_preserves_the_cause_chain_typed() {
    // Typed resolution keeps the concrete error and its own source chain.
    let typed_services = {
        let mut services = Services::new();
        services
            .register(GeneratedServiceDescriptor::generated(
                OUTER_ID,
                ServiceLifetime::Transient,
                ConstructorMode::Sync,
                &[],
                build_outer as fn() -> Result<Local, OuterError>,
            ))
            .unwrap();
        services.freeze().unwrap()
    };
    let typed = typed_services
        .resolver()
        .resolve_transient::<Local, fn() -> Result<Local, OuterError>>(OUTER_ID)
        .unwrap_err();
    assert_eq!(
        chain_messages(&typed),
        [
            "service constructor failed: outer failure",
            "outer failure",
            "root cause",
        ]
    );
}

#[derive(Debug)]
struct DepA;
#[derive(Debug)]
struct DepB;

const DEP_A_ID: ServiceIdentity<DepA> = ServiceIdentity::new("a");
const DEP_B_ID: ServiceIdentity<DepB> = ServiceIdentity::new("b");
const DEP_B_DEPS: &[DependencyRequest] = &[required_dep(DEP_A_ID.as_ref(), TypeId::of::<DepA>())];

fn erase_dep_a(_services: &Registry) -> Result<Box<dyn Any>, ErasedInvokeError> {
    let boxed: Box<dyn Error + Send + Sync> = Box::new(OuterError(RootError));
    Err(ErasedInvokeError::Constructor(Box::new(boxed)))
}

fn erase_dep_b(services: &Registry) -> Result<Box<dyn Any>, ErasedInvokeError> {
    match services
        .resolver()
        .resolve_transient_erased::<DepA>(DEP_A_ID)
    {
        Ok(_a) => Ok(Box::new(DepB)),
        Err(error) => Err(ErasedInvokeError::Dependency(erase_dependency_error(
            "a", error,
        ))),
    }
}

#[test]
fn dependency_failure_names_the_declared_dependency_and_keeps_the_chain() {
    let mut services = Services::new();
    services
        .register(
            GeneratedServiceDescriptor::generated(
                DEP_A_ID,
                ServiceLifetime::Transient,
                ConstructorMode::Sync,
                &[],
                || DepA,
            )
            .with_erased_invoker(erase_dep_a),
        )
        .unwrap();
    services
        .register(
            GeneratedServiceDescriptor::generated(
                DEP_B_ID,
                ServiceLifetime::Transient,
                ConstructorMode::Sync,
                DEP_B_DEPS,
                || DepB,
            )
            .with_erased_invoker(erase_dep_b),
        )
        .unwrap();
    let registry = services.freeze().unwrap();

    let err = registry
        .resolver()
        .resolve_transient_erased(DEP_B_ID)
        .unwrap_err();
    assert!(matches!(err, ResolveError::Dependency(_)), "{err:?}");

    // Every hop stays attributable: the outer resolution, the erased
    // carrier, the dependency-failure wrapper naming 'a', the dependency's
    // own resolution failure, and finally the preserved constructor cause.
    let attributed = "dependency 'a': service constructor failed: outer failure";
    assert_eq!(
        chain_messages(&err),
        [
            attributed,
            attributed,
            attributed,
            "service constructor failed: outer failure",
            "outer failure",
            "outer failure",
            "root cause",
        ]
    );
}
