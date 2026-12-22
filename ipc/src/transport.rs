use std::env;
use std::fmt;
use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::codec::{self, CodecError};
use crate::{DEFAULT_SOCK_PATH, DEFAULT_TIMEOUT_MS, Request, Response};

pub const ENV_SOCK_PATH: &str = "KRON_SOCK";
pub const ENV_TIMEOUT_MS: &str = "KRON_TIMEOUT_MS";
pub const MAX_LINE_BYTES: usize = 1024 * 1024;

#[derive(Debug)]
pub enum TransportError {
    Io(io::Error),
    Codec(CodecError),
    LineTooLong(usize),
    UnexpectedEof,
    SocketBusy(PathBuf),
}

impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "unix socket I/O error: {err}"),
            Self::Codec(err) => write!(f, "NDJSON codec error: {err}"),
            Self::LineTooLong(len) => {
                write!(
                    f,
                    "NDJSON line exceeds max size ({len} > {MAX_LINE_BYTES} bytes)"
                )
            }
            Self::UnexpectedEof => write!(f, "unexpected EOF before NDJSON response"),
            Self::SocketBusy(path) => {
                write!(f, "socket is already in use: {}", path.display())
            }
        }
    }
}

impl std::error::Error for TransportError {}

impl From<io::Error> for TransportError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

impl From<CodecError> for TransportError {
    fn from(err: CodecError) -> Self {
        Self::Codec(err)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SocketProbe {
    Missing,
    Alive,
    Stale,
}

/// `KRON_SOCK` が設定されていればそれを返し、未設定時は既定の `/run/kron/krond.sock` を返します。
pub fn resolve_socket_path() -> PathBuf {
    match env::var_os(ENV_SOCK_PATH) {
        Some(val) if !val.is_empty() => PathBuf::from(val),
        _ => PathBuf::from(DEFAULT_SOCK_PATH),
    }
}

/// `KRON_TIMEOUT_MS` を解析し、未設定・不正値時は既定の `2000ms` を返します。
pub fn resolve_timeout() -> Duration {
    let ms = env::var(ENV_TIMEOUT_MS)
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .filter(|&v| v > 0)
        .unwrap_or(DEFAULT_TIMEOUT_MS);
    Duration::from_millis(ms)
}

/// 既存ソケットの生存確認を行います。
pub fn probe_socket(path: &Path, timeout: Duration) -> io::Result<SocketProbe> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(SocketProbe::Missing),
        Err(e) => return Err(e),
        Ok(_) => {}
    }

    match UnixStream::connect(path) {
        Ok(stream) => {
            let _ = stream.set_read_timeout(Some(timeout));
            let _ = stream.set_write_timeout(Some(timeout));
            Ok(SocketProbe::Alive)
        }
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::ConnectionRefused
                    | io::ErrorKind::NotFound
                    | io::ErrorKind::AddrNotAvailable
            ) =>
        {
            Ok(SocketProbe::Stale)
        }
        Err(e) => Err(e),
    }
}

/// 残留ソケットを掃除したうえで `UnixListener` をバインドします。
pub fn bind_listener(path: &Path, timeout: Duration) -> Result<UnixListener, TransportError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }

    match probe_socket(path, timeout)? {
        SocketProbe::Alive => return Err(TransportError::SocketBusy(path.to_path_buf())),
        SocketProbe::Stale => {
            let _ = fs::remove_file(path);
        }
        SocketProbe::Missing => {}
    }

    let listener = UnixListener::bind(path)?;
    Ok(listener)
}

/// クライアント側：指定ソケットへ 1 リクエスト送信し、1 レスポンスを受信します。
pub fn call_at(path: &Path, req: &Request, timeout: Duration) -> Result<Response, TransportError> {
    let stream = UnixStream::connect(path)?;
    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(timeout))?;

    let encoded = codec::encode_request(req)?;
    {
        let mut writer = &stream;
        writer.write_all(encoded.as_bytes())?;
        writer.flush()?;
    }

    let mut reader = BufReader::new(&stream);
    let line = read_line_bounded(&mut reader)?;
    if line.is_empty() {
        return Err(TransportError::UnexpectedEof);
    }

    let resp = codec::decode_response(&line)?;
    Ok(resp)
}

/// 環境変数解決済みの既定パス・タイムアウトで RPC を実行します。
pub fn call(req: &Request) -> Result<Response, TransportError> {
    let path = resolve_socket_path();
    let timeout = resolve_timeout();
    call_at(&path, req, timeout)
}

/// サーバ側：ストリームから 1 行の NDJSON リクエストを読み取ります。
pub fn read_request_line<R: BufRead>(reader: &mut R) -> Result<Option<Request>, TransportError> {
    let line = read_line_bounded(reader)?;
    if line.is_empty() {
        return Ok(None);
    }
    let req = codec::decode_request(&line)?;
    Ok(Some(req))
}

/// サーバ側：ストリームへ 1 行の NDJSON レスポンスを書き込みます。
pub fn write_response_line<W: Write>(
    writer: &mut W,
    resp: &Response,
) -> Result<(), TransportError> {
    let encoded = codec::encode_response(resp)?;
    writer.write_all(encoded.as_bytes())?;
    writer.flush()?;
    Ok(())
}

fn read_line_bounded<R: BufRead>(reader: &mut R) -> Result<String, TransportError> {
    let mut buf = Vec::with_capacity(256);
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            break;
        }
        if let Some(pos) = available.iter().position(|&b| b == b'\n') {
            let take = pos + 1;
            if buf.len() + take > MAX_LINE_BYTES {
                return Err(TransportError::LineTooLong(buf.len() + take));
            }
            buf.extend_from_slice(&available[..take]);
            reader.consume(take);
            break;
        } else {
            if buf.len() + available.len() > MAX_LINE_BYTES {
                return Err(TransportError::LineTooLong(buf.len() + available.len()));
            }
            buf.extend_from_slice(available);
            let len = available.len();
            reader.consume(len);
        }
    }

    let s = String::from_utf8(buf).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    Ok(s)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;
    use crate::PROTOCOL_VERSION;

    static SEQ: AtomicUsize = AtomicUsize::new(0);

    fn temp_sock_path() -> PathBuf {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        PathBuf::from(format!(
            "/tmp/kron-test-{}-{}-{}.sock",
            std::process::id(),
            ts,
            n
        ))
    }

    #[test]
    fn bind_cleans_stale_socket_and_roundtrips() {
        let path = temp_sock_path();
        let _ = fs::remove_file(&path);

        // 残留ソケットを擬似作成
        let stale = UnixListener::bind(&path).expect("bind stale");
        drop(stale);
        assert_eq!(
            probe_socket(&path, Duration::from_millis(200)).unwrap(),
            SocketProbe::Stale
        );

        let listener = bind_listener(&path, Duration::from_millis(200)).expect("rebind");
        let handle = thread::spawn(move || {
            let (stream, _) = listener.accept().expect("accept");
            let mut reader = BufReader::new(&stream);
            let mut writer = &stream;
            let req = read_request_line(&mut reader).unwrap().expect("request");
            assert_eq!(req.cmd, "status");
            let resp = Response {
                version: PROTOCOL_VERSION,
                id: req.id,
                ok: true,
                text: Some("node=kron-node".to_string()),
                state_json: Some(r#"{"node":"kron-node"}"#.to_string()),
                error: None,
            };
            write_response_line(&mut writer, &resp).unwrap();
        });

        let req = Request {
            version: PROTOCOL_VERSION,
            id: Some("req-1".to_string()),
            cmd: "status".to_string(),
            args_json: "{}".to_string(),
        };
        let resp = call_at(&path, &req, Duration::from_secs(1)).expect("call_at");
        assert!(resp.ok);
        assert_eq!(resp.text.as_deref(), Some("node=kron-node"));

        handle.join().unwrap();
        let _ = fs::remove_file(&path);
    }
}
