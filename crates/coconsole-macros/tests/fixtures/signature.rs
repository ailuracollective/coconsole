use coconsole_macro_probe::signature_probe;

struct Options;
struct Arg;
type Reply = Result<String, std::io::Error>;

// The same Rust type can be positional or injected; only markers determine its source.
#[signature_probe(
    "Sync;unit;value:Positional:Arg:positional|flag:Flag:bool:option|group:Grouped:Options:args|service:Injected:Arg:"
)]
fn sync(#[positional] mut value: Arg, #[option] flag: bool, #[args] group: Options, service: Arg) {
    if flag {
        value = service;
    }
    let _ = (value, group);
}

// The async handler preserves its async mode and original return alias as written.
#[signature_probe("Async;Reply;service:Injected:Arg:")]
async fn asynchronous(service: Arg) -> Reply {
    let _ = service;
    Ok(String::from("ok"))
}

fn main() {
    sync(Arg, true, Options, Arg);
    drop(asynchronous(Arg));
}
