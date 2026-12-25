use ::renamed_facade::{Args, Authorization, command};

#[command]
fn direct(#[planned] authorization: Authorization) -> String {
    authorization.dry_run().to_string()
}

#[derive(Args)]
struct PlannedArgs {
    #[planned]
    authorization: Authorization,
    #[positional]
    target: String,
}

#[command]
fn grouped(#[args] args: PlannedArgs) -> String {
    format!("{} {}", args.authorization.force(), args.target)
}

fn main() {}
