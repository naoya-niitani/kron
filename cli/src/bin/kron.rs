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

    if !resp.ok {
        let code = format::error_exit_code(resp.error.as_ref());
        if parsed.json {
            println!("{}", format::format_error_json(&resp));
        } else {
            match format::format_response(&resp, false) {
                Ok(out) => eprintln!("{out}"),
                Err(msg) => eprintln!("{msg}"),
            }
        }
        std::process::exit(code);
    }

    match format::format_response(&resp, parsed.json) {
        Ok(out) => {
            if let Err(err) = write_stdout_line(&out) {
                eprintln!("{err}");
                std::process::exit(1);
            }
        }
        Err(err) => {
            eprintln!("{err}");
            std::process::exit(1);
        }
    }
}

use std::io::{self, Write};

fn write_stdout_line(line: &str) -> io::Result<()> {
    let mut out = io::stdout().lock();
    match writeln!(out, "{line}") {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(err) => Err(err),
    }
}
