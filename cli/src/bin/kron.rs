#[path = "../kron/args.rs"]
mod args;
#[path = "../kron/format.rs"]
mod format;

use kron_ipc::transport::call;

fn main() {
    let parsed = match args::parse_args(std::env::args().skip(1)) {
        Ok(p) => p,
        Err(msg) => {
            eprintln!("{msg}");
            std::process::exit(2);
        }
    };

    let resp = match call(&parsed.request) {
        Ok(r) => r,
        Err(err) => {
            eprintln!("kron: ipc error: {err}");
            std::process::exit(1);
        }
    };

    match format::format_response(&resp, parsed.json) {
        Ok(out) => println!("{out}"),
        Err(err) => {
            eprintln!("{err}");
            std::process::exit(1);
        }
    }
}
