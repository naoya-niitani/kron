// ipc/src/lib.rs
pub mod codec;
pub mod transport;

pub const PROTOCOL_VERSION: u32 = 1;
pub const DEFAULT_SOCK_PATH: &str = "/run/kron/krond.sock";
pub const DEFAULT_TIMEOUT_MS: u64 = 2000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorCode {
    InvalidJson,
    UnsupportedVersion,
    UnknownCmd,
    InvalidArgs,
    StateConflict,
    InternalError,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorBody {
    pub code: ErrorCode,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub version: u32,
    pub id: Option<String>,
    pub cmd: String,
    pub args_json: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub version: u32,
    pub id: Option<String>,
    pub ok: bool,
    pub text: Option<String>,
    pub state_json: Option<String>,
    pub error: Option<ErrorBody>,
}
