#[path = "../krond/dispatch.rs"]
mod dispatch;

use std::fs;
use std::io::{self, BufReader};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use kron_core::NodeCore;
use kron_ipc::transport::{
    TransportError, bind_listener, read_request_line, resolve_socket_path, resolve_timeout,
    write_response_line,
};
use kron_ipc::{ErrorBody, ErrorCode, PROTOCOL_VERSION, Response};

static RUNNING: AtomicBool = AtomicBool::new(true);

extern "C" fn on_signal(_sig: i32) {
    RUNNING.store(false, Ordering::SeqCst);
}

fn install_signal_handlers() {
    unsafe extern "C" {
        fn signal(sig: i32, func: extern "C" fn(i32)) -> usize;
    }
    unsafe {
        let _ = signal(15, on_signal); // SIGTERM
        let _ = signal(2, on_signal); // SIGINT
    }
}

fn handle_client(stream: UnixStream, core: Arc<Mutex<NodeCore>>) -> Result<(), TransportError> {
    let mut reader = BufReader::new(&stream);
    let mut writer = &stream;

    while let Some(req) = match read_request_line(&mut reader) {
        Ok(req) => req,
        Err(TransportError::Codec(err)) => {
            let resp = Response {
                version: PROTOCOL_VERSION,
                id: None,
                ok: false,
                text: None,
                state_json: None,
                error: Some(ErrorBody {
                    code: ErrorCode::InvalidJson,
                    message: err.to_string(),
                }),
            };
            let _ = write_response_line(&mut writer, &resp);
            return Ok(());
        }
        Err(e) => return Err(e),
    } {
        let resp = match core.lock() {
            Ok(mut guard) => dispatch::dispatch_request(&mut guard, &req),
            Err(_) => Response {
                version: PROTOCOL_VERSION,
                id: req.id.clone(),
                ok: false,
                text: None,
                state_json: None,
                error: Some(ErrorBody {
                    code: ErrorCode::InternalError,
                    message: "core state lock poisoned".to_string(),
                }),
            },
        };
        write_response_line(&mut writer, &resp)?;
    }
    Ok(())
}

fn main() {
    let sock_path: PathBuf = resolve_socket_path();
    let timeout = resolve_timeout();
    install_signal_handlers();

    let listener = match bind_listener(&sock_path, timeout) {
        Ok(l) => l,
        Err(err) => {
            eprintln!("krond: failed to bind {}: {err}", sock_path.display());
            std::process::exit(1);
        }
    };

    if let Err(err) = listener.set_nonblocking(true) {
        eprintln!("krond: failed to set nonblocking: {err}");
        let _ = fs::remove_file(&sock_path);
        std::process::exit(1);
    }

    let core = Arc::new(Mutex::new(NodeCore::new("kron-node")));
    eprintln!("krond: listening on {}", sock_path.display());

    while RUNNING.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _)) => {
                let core_ref = Arc::clone(&core);
                thread::spawn(move || {
                    if let Err(err) = handle_client(stream, core_ref) {
                        eprintln!("krond: client error: {err}");
                    }
                });
            }
            Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(50));
            }
            Err(e) => {
                if RUNNING.load(Ordering::SeqCst) {
                    eprintln!("krond: accept error: {e}");
                }
                break;
            }
        }
    }

    cleanup_socket(&sock_path);
    eprintln!("krond: stopped");
}

fn cleanup_socket(sock_path: &std::path::Path) {
    if let Err(err) = fs::remove_file(sock_path)
        && err.kind() != io::ErrorKind::NotFound
    {
        eprintln!(
            "krond: failed to remove socket {}: {err}",
            sock_path.display()
        );
    }
}
