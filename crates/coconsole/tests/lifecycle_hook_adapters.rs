//! Adapter coverage: every kind×mode slot invoked through
//! the registry, registry-only resolution (identity, optional, sync precheck,
//! trait binding), and ExecutionContext not injected without #[context].

mod common;
use crate::common::{record, take_calls};

use crate::common::ExecutionMode;

use crate::common::support::complete_immediately;
use coconsole::{
    CancellationObserver, CancellationToken, CommandError, HookKind, Hooks, after, before, finally,
    service, singleton,
};
use std::sync::Arc;

mod modes {
    use super::*;
    #[before]
    pub fn before_sync() -> Result<(), CommandError> {
        record("before_sync");
        Ok(())
    }
    #[before]
    pub async fn before_async() -> Result<(), CommandError> {
        record("before_async");
        Ok(())
    }
    #[after]
    pub fn after_sync() -> Result<(), CommandError> {
        record("after_sync");
        Ok(())
    }
    #[after]
    pub async fn after_async() -> Result<(), CommandError> {
        record("after_async");
        Ok(())
    }
    #[finally]
    pub fn finally_sync() -> Result<(), CommandError> {
        record("finally_sync");
        Ok(())
    }
    #[finally]
    pub async fn finally_async() -> Result<(), CommandError> {
        record("finally_async");
        Ok(())
    }
}

mod observes {
    use super::*;
    #[before]
    pub fn observe(#[cancellation] cancellation: CancellationObserver) -> Result<(), CommandError> {
        record(format!("observed:{}", cancellation.is_cancelled()));
        Ok(())
    }
}

mod deps {
    use super::*;
    #[service]
    pub fn config() -> String {
        "ready".to_string()
    }
    #[service]
    pub async fn async_number() -> u8 {
        7
    }

    #[before]
    pub fn needs_config(config: String) -> Result<(), CommandError> {
        record(format!("needs_config:{config}"));
        Ok(())
    }
    #[before]
    pub fn needs_cfg(cfg: String) -> Result<(), CommandError> {
        record(format!("needs_cfg:{cfg}"));
        Ok(())
    }
    #[before]
    pub fn mismatched(config: u32) -> Result<(), CommandError> {
        record(format!("mismatched:{config}"));
        Ok(())
    }
    #[before]
    pub fn optional(config: Option<String>) -> Result<(), CommandError> {
        record(format!("optional:{config:?}"));
        Ok(())
    }
    #[before]
    pub fn needs_async_number(async_number: u8) -> Result<(), CommandError> {
        record(format!("sync_num:{async_number}"));
        Ok(())
    }
    #[after]
    pub async fn awaits_async_number(async_number: u8) -> Result<(), CommandError> {
        record(format!("async_num:{async_number}"));
        Ok(())
    }
    #[before]
    pub fn context_param(context: coconsole::ExecutionContext) -> Result<(), CommandError> {
        let _ = context;
        record("context_param");
        Ok(())
    }
}

// The spelled `Arc<dyn Greeter>` types below are load-bearing: dependency
// classification reads the written form, so no alias can replace them.
#[allow(clippy::type_complexity)]
mod traits {
    use super::*;
    use std::sync::Arc;

    pub trait Greeter: Send + Sync {
        fn greet(&self) -> String;
    }
    pub struct English;
    impl Greeter for English {
        fn greet(&self) -> String {
            "hello".to_string()
        }
    }

    #[singleton(bind(reader = "dyn Greeter"))]
    pub fn english() -> English {
        English
    }

    #[before]
    pub fn greet_sync(reader: Arc<dyn Greeter>) -> Result<(), CommandError> {
        record(format!("greet_sync:{}", reader.greet()));
        Ok(())
    }
    #[after]
    pub async fn greet_async(reader: Arc<dyn Greeter>) -> Result<(), CommandError> {
        record(format!("greet_async:{}", reader.greet()));
        Ok(())
    }
    #[finally]
    pub fn greet_optional(reader: Option<Arc<dyn Greeter>>) -> Result<(), CommandError> {
        record(format!(
            "greet_optional:{:?}",
            reader.as_ref().map(|value| value.greet())
        ));
        Ok(())
    }
}

#[test]
fn adapter_resolution_contract() {
    let _serial = crate::common::lock_serial();
    // 1. Exactly one adapter slot per declared mode, for every kind.
    let set = Hooks::compose(|hooks| {
        hooks.register(modes::before_sync::HOOK);
        hooks.register(modes::before_async::HOOK);
        hooks.register(modes::after_sync::HOOK);
        hooks.register(modes::after_async::HOOK);
        hooks.register(modes::finally_sync::HOOK);
        hooks.register(modes::finally_async::HOOK);
    })
    .expect("modes compose");
    let expected = [
        (HookKind::Before, ExecutionMode::Sync),
        (HookKind::Before, ExecutionMode::Async),
        (HookKind::After, ExecutionMode::Sync),
        (HookKind::After, ExecutionMode::Async),
        (HookKind::Finally, ExecutionMode::Sync),
        (HookKind::Finally, ExecutionMode::Async),
    ];
    for (entry, (kind, mode)) in set.entries().iter().zip(expected) {
        assert_eq!(entry.kind(), kind);
        assert_eq!(entry.mode(), mode);
        let _clone = entry.clone();
        match mode {
            ExecutionMode::Sync => {
                assert!(entry.sync_adapter().is_some(), "{}", entry.declared_name());
                assert!(entry.async_adapter().is_none(), "{}", entry.declared_name());
                entry.sync_adapter().unwrap()(
                    None,
                    crate::common::observer(),
                    &crate::common::context(ExecutionMode::Sync),
                )
                .unwrap();
            }
            ExecutionMode::Async => {
                assert!(entry.sync_adapter().is_none(), "{}", entry.declared_name());
                assert!(entry.async_adapter().is_some(), "{}", entry.declared_name());
                complete_immediately(
                    entry.async_adapter().unwrap()(
                        None,
                        crate::common::observer(),
                        &crate::common::context(ExecutionMode::Async),
                    ),
                    "probe future must complete immediately",
                )
                .unwrap();
            }
            _ => unreachable!("unexpected execution mode"),
        }
    }
    assert_eq!(set.for_kind(HookKind::Before).count(), 2);
    assert_eq!(set.for_kind(HookKind::After).count(), 2);
    assert_eq!(set.for_kind(HookKind::Finally).count(), 2);
    assert_eq!(
        take_calls(),
        [
            "before_sync",
            "before_async",
            "after_sync",
            "after_async",
            "finally_sync",
            "finally_async"
        ]
    );

    // 2. Required dependency: missing registry, name identity, type identity.
    let registry = crate::common::registry_with(|services| {
        services.register(deps::config::SERVICE).unwrap();
        services.register(deps::async_number::SERVICE).unwrap();
    });

    let set = crate::common::hooks_of(deps::needs_config::HOOK);
    let adapter = set.entries()[0].sync_adapter().unwrap();
    let error = adapter(
        None,
        crate::common::observer(),
        &crate::common::context(ExecutionMode::Sync),
    )
    .unwrap_err();
    assert!(
        error.to_string().contains("no frozen service registry"),
        "{error}"
    );
    adapter(
        Some(&registry),
        crate::common::observer(),
        &crate::common::context(ExecutionMode::Sync),
    )
    .unwrap();
    assert_eq!(take_calls(), ["needs_config:ready"]);

    let set = crate::common::hooks_of(deps::needs_cfg::HOOK);
    let error = set.entries()[0].sync_adapter().unwrap()(
        Some(&registry),
        crate::common::observer(),
        &crate::common::context(ExecutionMode::Sync),
    )
    .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("service 'cfg' is not registered"),
        "{error}"
    );

    let set = crate::common::hooks_of(deps::mismatched::HOOK);
    let error = set.entries()[0].sync_adapter().unwrap()(
        Some(&registry),
        crate::common::observer(),
        &crate::common::context(ExecutionMode::Sync),
    )
    .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("service 'config' does not match the requested type"),
        "{error}"
    );

    // 3. Optional dependency: None without registry and without registration.
    let set = crate::common::hooks_of(deps::optional::HOOK);
    let adapter = set.entries()[0].sync_adapter().unwrap();
    adapter(
        None,
        crate::common::observer(),
        &crate::common::context(ExecutionMode::Sync),
    )
    .unwrap();
    let empty = crate::common::registry_with(|_| {});
    adapter(
        Some(&empty),
        crate::common::observer(),
        &crate::common::context(ExecutionMode::Sync),
    )
    .unwrap();
    adapter(
        Some(&registry),
        crate::common::observer(),
        &crate::common::context(ExecutionMode::Sync),
    )
    .unwrap();
    assert_eq!(
        take_calls(),
        ["optional:None", "optional:None", "optional:Some(\"ready\")"]
    );

    // 4. Sync hook with an async-only dependency: precheck rejects before
    // construction; without a registry the precheck is skipped.
    let set = crate::common::hooks_of(deps::needs_async_number::HOOK);
    let error = set.entries()[0].sync_adapter().unwrap()(
        Some(&registry),
        crate::common::observer(),
        &crate::common::context(ExecutionMode::Sync),
    )
    .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("synchronous dependency chain is incompatible with async"),
        "{error}"
    );
    assert!(
        error
            .to_string()
            .contains("needs_async_number -> async_number"),
        "{error}"
    );
    let error = set.entries()[0].sync_adapter().unwrap()(
        None,
        crate::common::observer(),
        &crate::common::context(ExecutionMode::Sync),
    )
    .unwrap_err();
    assert!(
        error.to_string().contains("no frozen service registry"),
        "{error}"
    );

    // 5. Async hook may await the same async dependency.
    let set = crate::common::hooks_of(deps::awaits_async_number::HOOK);
    complete_immediately(
        set.entries()[0].async_adapter().unwrap()(
            Some(&registry),
            crate::common::observer(),
            &crate::common::context(ExecutionMode::Async),
        ),
        "probe future must complete immediately",
    )
    .unwrap();
    assert_eq!(take_calls(), ["async_num:7"]);

    // 6. Without #[context], ExecutionContext is an ordinary owned service
    // dependency resolved from the registry by parameter name.
    let set = crate::common::hooks_of(deps::context_param::HOOK);
    let adapter = set.entries()[0].sync_adapter().unwrap();
    let error = adapter(
        None,
        crate::common::observer(),
        &crate::common::context(ExecutionMode::Sync),
    )
    .unwrap_err();
    assert!(
        error.to_string().contains("no frozen service registry"),
        "{error}"
    );
    let error = adapter(
        Some(&empty),
        crate::common::observer(),
        &crate::common::context(ExecutionMode::Sync),
    )
    .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("service 'context' is not registered"),
        "{error}"
    );

    // 7. Shared dyn-trait dependency through a singleton binding, sync and async.
    let registry = crate::common::registry_with(|services| {
        services.register(traits::english::SERVICE).unwrap();
    });
    let set = Hooks::compose(|hooks| {
        hooks.register(traits::greet_sync::HOOK);
        hooks.register(traits::greet_async::HOOK);
        hooks.register(traits::greet_optional::HOOK);
    })
    .unwrap();
    set.entries()[0].sync_adapter().unwrap()(
        Some(&registry),
        crate::common::observer(),
        &crate::common::context(ExecutionMode::Sync),
    )
    .unwrap();
    complete_immediately(
        set.entries()[1].async_adapter().unwrap()(
            Some(&registry),
            crate::common::observer(),
            &crate::common::context(ExecutionMode::Async),
        ),
        "probe future must complete immediately",
    )
    .unwrap();
    set.entries()[2].sync_adapter().unwrap()(
        Some(&registry),
        crate::common::observer(),
        &crate::common::context(ExecutionMode::Sync),
    )
    .unwrap();
    let empty = crate::common::registry_with(|_| {});
    set.entries()[2].sync_adapter().unwrap()(
        Some(&empty),
        crate::common::observer(),
        &crate::common::context(ExecutionMode::Sync),
    )
    .unwrap();
    assert_eq!(
        take_calls(),
        [
            "greet_sync:hello",
            "greet_async:hello",
            "greet_optional:Some(\"hello\")",
            "greet_optional:None"
        ]
    );
}

#[test]
fn hook_observer_observes_cancellation_without_requesting_it() {
    let _serial = crate::common::lock_serial();
    let source = CancellationToken::new();
    source.cancel();
    let observer = CancellationObserver::from_source(Arc::new(source));
    let set = crate::common::hooks_of(observes::observe::HOOK);
    set.entries()[0].sync_adapter().unwrap()(
        None,
        observer,
        &crate::common::context(ExecutionMode::Sync),
    )
    .unwrap();
    assert_eq!(take_calls(), ["observed:true"]);
}
