use renamed_facade::__internal::{ExecutionMode, Invocation, generated_invocation_context};
use renamed_facade::services::Services;
use renamed_facade::{CancellationObserver, CancellationToken, HookKind, Hooks};
use std::sync::Arc;

fn context() -> renamed_facade::ExecutionContext {
    generated_invocation_context("tool", &Invocation::default(), ExecutionMode::Sync)
}

fn observer() -> CancellationObserver {
    CancellationObserver::from_source(Arc::new(CancellationToken::new()))
}

mod local {
    use std::sync::Mutex;

    use renamed_facade::{
        CancellationObserver, CommandError, ExecutionContext, Hooks, after, before, finally,
        service,
    };

    pub static CALLS: Mutex<Vec<String>> = Mutex::new(Vec::new());

    #[service]
    pub fn config() -> String {
        "ready".to_string()
    }

    #[before]
    pub fn pub_before(
        config: String,
        #[cancellation] cancellation: CancellationObserver,
        #[context] context: ExecutionContext,
    ) -> Result<(), CommandError> {
        CALLS.lock().unwrap().push(format!(
            "pub:{config}:{}:{}",
            context.identity().name(),
            cancellation.is_cancelled()
        ));
        Ok(())
    }

    #[after]
    pub(crate) async fn crate_after(config: String) -> Result<(), CommandError> {
        CALLS.lock().unwrap().push(format!("crate:{config}"));
        Ok(())
    }

    #[finally]
    fn plain_finally() -> Result<(), CommandError> {
        CALLS.lock().unwrap().push("plain".to_string());
        Ok(())
    }

    pub fn register_plain(hooks: &mut Hooks) {
        hooks.register(plain_finally::HOOK);
    }
}

// The `complete` helper in this fixture source polls a future
// once and panics if the poll is pending, exercising
// single-poll completion of the generated async hook
// adapter in this fixture source.
fn complete<T>(future: impl std::future::Future<Output = T>) -> T {
    let mut future = std::pin::pin!(future);
    match future
        .as_mut()
        .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
    {
        std::task::Poll::Ready(value) => value,
        std::task::Poll::Pending => panic!("fixture future must complete immediately"),
    }
}

fn main() {
    let mut services = Services::new();
    services.register(local::config::SERVICE).unwrap();
    let registry = services.freeze().unwrap();

    let set = Hooks::compose(|hooks| {
        hooks.register(local::pub_before::HOOK);
        hooks.register(local::crate_after::HOOK);
        local::register_plain(hooks);
    })
    .expect("hooks compose");

    let before = set.for_kind(HookKind::Before).next().unwrap();
    assert!(before.sync_adapter().is_some());
    assert!(before.async_adapter().is_none());
    let after = set.for_kind(HookKind::After).next().unwrap();
    assert!(after.sync_adapter().is_none());
    assert!(after.async_adapter().is_some());
    let finally = set.for_kind(HookKind::Finally).next().unwrap();
    assert!(finally.sync_adapter().is_some());

    let missing = before.sync_adapter().unwrap()(None, observer(), &context()).unwrap_err();
    assert!(missing.to_string().contains("no frozen service registry"));

    before.sync_adapter().unwrap()(Some(&registry), observer(), &context()).unwrap();
    complete(after.async_adapter().unwrap()(
        Some(&registry),
        observer(),
        &context(),
    ))
    .unwrap();
    finally.sync_adapter().unwrap()(None, observer(), &context()).unwrap();

    // Typed descriptors carry mode, kind, and declared name.
    let sync_typed = local::pub_before::HOOK.__typed();
    assert!(matches!(
        sync_typed.invoker(),
        renamed_facade::__internal::HookInvoker::Sync(_)
    ));
    assert_eq!(sync_typed.meta().declared_name(), "pub_before");
    assert_eq!(sync_typed.meta().kind(), HookKind::Before);
    let async_typed = local::crate_after::HOOK.__typed();
    assert!(matches!(
        async_typed.invoker(),
        renamed_facade::__internal::HookInvoker::Async(_)
    ));
    assert_eq!(async_typed.meta().kind(), HookKind::After);

    let summary: Vec<(&str, HookKind, ExecutionMode)> = set
        .entries()
        .iter()
        .map(|entry| (entry.declared_name(), entry.kind(), entry.mode()))
        .collect();
    assert_eq!(
        summary,
        [
            ("pub_before", HookKind::Before, ExecutionMode::Sync),
            ("crate_after", HookKind::After, ExecutionMode::Async),
            ("plain_finally", HookKind::Finally, ExecutionMode::Sync),
        ]
    );

    let calls = local::CALLS.lock().unwrap().clone();
    assert_eq!(calls, ["pub:ready:tool:false", "crate:ready", "plain"]);
    println!("hook adapters ok");
}
