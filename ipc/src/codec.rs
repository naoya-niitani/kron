use std::fmt;

use crate::{ErrorBody, ErrorCode, PROTOCOL_VERSION, Request, Response};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodecError {
    EmptyLine,
    TrailingNewline,
    InvalidJson(String),
    MissingField(&'static str),
    InvalidType(&'static str),
    UnsupportedVersion(u32),
}

impl fmt::Display for CodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLine => write!(f, "empty NDJSON line"),
            Self::TrailingNewline => write!(f, "NDJSON line must not contain embedded newlines"),
            Self::InvalidJson(msg) => write!(f, "invalid JSON: {msg}"),
            Self::MissingField(name) => write!(f, "missing required field: {name}"),
            Self::InvalidType(name) => write!(f, "invalid field type: {name}"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported protocol version: {v}"),
        }
    }
}

impl std::error::Error for CodecError {}

impl ErrorCode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidJson => "INVALID_JSON",
            Self::UnsupportedVersion => "UNSUPPORTED_VERSION",
            Self::UnknownCmd => "UNKNOWN_CMD",
            Self::InvalidArgs => "INVALID_ARGS",
            Self::StateConflict => "STATE_CONFLICT",
            Self::InternalError => "INTERNAL_ERROR",
        }
    }

    pub fn from_wire(s: &str) -> Option<Self> {
        match s {
            "INVALID_JSON" => Some(Self::InvalidJson),
            "UNSUPPORTED_VERSION" => Some(Self::UnsupportedVersion),
            "UNKNOWN_CMD" => Some(Self::UnknownCmd),
            "INVALID_ARGS" => Some(Self::InvalidArgs),
            "STATE_CONFLICT" => Some(Self::StateConflict),
            "INTERNAL_ERROR" => Some(Self::InternalError),
            _ => None,
        }
    }
}

/// Request を末尾 `\n` 付きの NDJSON 1 行へエンコードします。
pub fn encode_request(req: &Request) -> Result<String, CodecError> {
    validate_single_line(&req.cmd)?;
    if let Some(id) = &req.id {
        validate_single_line(id)?;
    }

    let args = normalize_object_json(&req.args_json)?;
    let mut out = String::new();
    out.push_str("{\"version\":");
    out.push_str(&req.version.to_string());

    if let Some(id) = &req.id {
        out.push_str(",\"id\":");
        push_json_string(&mut out, id);
    }

    out.push_str(",\"cmd\":");
    push_json_string(&mut out, &req.cmd);
    out.push_str(",\"args\":");
    out.push_str(args);
    out.push_str("}\n");
    Ok(out)
}

/// NDJSON 1 行を Request へデコードします。
pub fn decode_request(line: &str) -> Result<Request, CodecError> {
    let trimmed = line.trim_end_matches(&['\r', '\n'][..]).trim();
    if trimmed.is_empty() {
        return Err(CodecError::EmptyLine);
    }

    let obj = parse_top_object(trimmed)?;
    let version = match obj.get_u32("version")? {
        Some(v) => v,
        None => PROTOCOL_VERSION,
    };
    if version != PROTOCOL_VERSION {
        return Err(CodecError::UnsupportedVersion(version));
    }

    let id = obj.get_optional_string("id")?;
    let cmd = obj
        .get_optional_string("cmd")?
        .ok_or(CodecError::MissingField("cmd"))?;

    let args_json = match obj.get_raw("args") {
        Some(raw) => normalize_object_json(raw)?.to_string(),
        None => "{}".to_string(),
    };

    Ok(Request {
        version,
        id,
        cmd,
        args_json,
    })
}

/// Response を末尾 `\n` 付きの NDJSON 1 行へエンコードします。
pub fn encode_response(resp: &Response) -> Result<String, CodecError> {
    if let Some(id) = &resp.id {
        validate_single_line(id)?;
    }

    let mut out = String::new();
    out.push_str("{\"version\":");
    out.push_str(&resp.version.to_string());

    if let Some(id) = &resp.id {
        out.push_str(",\"id\":");
        push_json_string(&mut out, id);
    }

    out.push_str(",\"ok\":");
    out.push_str(if resp.ok { "true" } else { "false" });

    if let Some(text) = &resp.text {
        out.push_str(",\"text\":");
        push_json_string(&mut out, text);
    }

    if let Some(state_json) = &resp.state_json {
        let state = normalize_object_json(state_json)?;
        out.push_str(",\"state\":");
        out.push_str(state);
    }

    if let Some(err) = &resp.error {
        out.push_str(",\"error\":{\"code\":");
        push_json_string(&mut out, err.code.as_str());
        out.push_str(",\"message\":");
        push_json_string(&mut out, &err.message);
        out.push('}');
    }

    out.push_str("}\n");
    Ok(out)
}

/// NDJSON 1 行を Response へデコードします。
pub fn decode_response(line: &str) -> Result<Response, CodecError> {
    let trimmed = line.trim_end_matches(&['\r', '\n'][..]).trim();
    if trimmed.is_empty() {
        return Err(CodecError::EmptyLine);
    }

    let obj = parse_top_object(trimmed)?;
    let version = match obj.get_u32("version")? {
        Some(v) => v,
        None => PROTOCOL_VERSION,
    };
    if version != PROTOCOL_VERSION {
        return Err(CodecError::UnsupportedVersion(version));
    }

    let id = obj.get_optional_string("id")?;
    let ok = obj.get_bool("ok")?.ok_or(CodecError::MissingField("ok"))?;
    let text = obj.get_optional_string("text")?;
    let state_json = match obj.get_raw("state") {
        Some("null") | None => None,
        Some(raw) => Some(normalize_object_json(raw)?.to_string()),
    };

    let error = match obj.get_raw("error") {
        Some("null") | None => None,
        Some(raw) => {
            let err_obj = parse_top_object(raw)?;
            let code_str = err_obj
                .get_optional_string("code")?
                .ok_or(CodecError::MissingField("error.code"))?;
            let code =
                ErrorCode::from_wire(&code_str).ok_or(CodecError::InvalidType("error.code"))?;
            let message = err_obj
                .get_optional_string("message")?
                .ok_or(CodecError::MissingField("error.message"))?;
            Some(ErrorBody { code, message })
        }
    };

    Ok(Response {
        version,
        id,
        ok,
        text,
        state_json,
        error,
    })
}

fn validate_single_line(s: &str) -> Result<(), CodecError> {
    if s.contains('\n') || s.contains('\r') {
        return Err(CodecError::TrailingNewline);
    }
    Ok(())
}

fn normalize_object_json(raw: &str) -> Result<&str, CodecError> {
    let trimmed = raw.trim();
    if trimmed.starts_with('{') && trimmed.ends_with('}') {
        Ok(trimmed)
    } else {
        Err(CodecError::InvalidJson("expected JSON object".to_string()))
    }
}

fn push_json_string(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

struct JsonObject<'a> {
    entries: Vec<(&'a str, &'a str)>,
}

impl<'a> JsonObject<'a> {
    fn get_raw(&self, key: &str) -> Option<&'a str> {
        self.entries
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| *v)
    }

    fn get_u32(&self, key: &str) -> Result<Option<u32>, CodecError> {
        match self.get_raw(key) {
            None | Some("null") => Ok(None),
            Some(raw) => {
                raw.trim().parse::<u32>().map(Some).map_err(|_| {
                    CodecError::InvalidType(Box::leak(key.to_string().into_boxed_str()))
                })
            }
        }
    }

    fn get_bool(&self, key: &str) -> Result<Option<bool>, CodecError> {
        match self.get_raw(key) {
            None | Some("null") => Ok(None),
            Some("true") => Ok(Some(true)),
            Some("false") => Ok(Some(false)),
            Some(_) => Err(CodecError::InvalidJson(format!("invalid bool for {key}"))),
        }
    }

    fn get_optional_string(&self, key: &str) -> Result<Option<String>, CodecError> {
        match self.get_raw(key) {
            None | Some("null") => Ok(None),
            Some(raw) => parse_json_string(raw).map(Some),
        }
    }
}

fn parse_top_object(input: &str) -> Result<JsonObject<'_>, CodecError> {
    let bytes = input.as_bytes();
    let mut i = skip_ws(bytes, 0);
    if bytes.get(i) != Some(&b'{') {
        return Err(CodecError::InvalidJson("expected '{'".to_string()));
    }
    i += 1;
    i = skip_ws(bytes, i);

    let mut entries = Vec::new();
    if bytes.get(i) == Some(&b'}') {
        i = skip_ws(bytes, i + 1);
        if i != bytes.len() {
            return Err(CodecError::InvalidJson("trailing tokens".to_string()));
        }
        return Ok(JsonObject { entries });
    }

    loop {
        i = skip_ws(bytes, i);
        let key_start = i;
        let key_end = scan_json_string(bytes, i)?;
        let key_raw = &input[key_start..key_end];
        let key = parse_json_string(key_raw)?;
        let key_static: &'static str = Box::leak(key.into_boxed_str());

        i = skip_ws(bytes, key_end);
        if bytes.get(i) != Some(&b':') {
            return Err(CodecError::InvalidJson("expected ':'".to_string()));
        }
        i = skip_ws(bytes, i + 1);

        let val_start = i;
        let val_end = scan_json_value(bytes, i)?;
        let val_raw = input[val_start..val_end].trim();
        entries.push((key_static, val_raw));

        i = skip_ws(bytes, val_end);
        match bytes.get(i) {
            Some(&b',') => i += 1,
            Some(&b'}') => {
                i = skip_ws(bytes, i + 1);
                if i != bytes.len() {
                    return Err(CodecError::InvalidJson("trailing tokens".to_string()));
                }
                return Ok(JsonObject { entries });
            }
            _ => return Err(CodecError::InvalidJson("expected ',' or '}'".to_string())),
        }
    }
}

fn skip_ws(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    i
}

fn scan_json_string(bytes: &[u8], start: usize) -> Result<usize, CodecError> {
    if bytes.get(start) != Some(&b'"') {
        return Err(CodecError::InvalidJson("expected string".to_string()));
    }
    let mut i = start + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => return Ok(i + 1),
            b'\\' => {
                i += 2;
                if i > bytes.len() {
                    return Err(CodecError::InvalidJson("unterminated escape".to_string()));
                }
            }
            _ => i += 1,
        }
    }
    Err(CodecError::InvalidJson("unterminated string".to_string()))
}

fn scan_json_value(bytes: &[u8], start: usize) -> Result<usize, CodecError> {
    match bytes.get(start) {
        None => Err(CodecError::InvalidJson(
            "unexpected end of value".to_string(),
        )),
        Some(&b'"') => scan_json_string(bytes, start),
        Some(&b'{') | Some(&b'[') => {
            let mut depth = 0usize;
            let mut in_str = false;
            let mut i = start;
            while i < bytes.len() {
                let b = bytes[i];
                if in_str {
                    if b == b'\\' {
                        i += 2;
                        continue;
                    }
                    if b == b'"' {
                        in_str = false;
                    }
                } else {
                    match b {
                        b'"' => in_str = true,
                        b'{' | b'[' => depth += 1,
                        b'}' | b']' => {
                            depth = depth.saturating_sub(1);
                            if depth == 0 {
                                return Ok(i + 1);
                            }
                        }
                        _ => {}
                    }
                }
                i += 1;
            }
            Err(CodecError::InvalidJson(
                "unterminated container".to_string(),
            ))
        }
        _ => {
            let mut i = start;
            while i < bytes.len() && !matches!(bytes[i], b',' | b'}' | b']') {
                i += 1;
            }
            Ok(i)
        }
    }
}

fn parse_json_string(raw: &str) -> Result<String, CodecError> {
    let trimmed = raw.trim();
    if !(trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2) {
        return Err(CodecError::InvalidJson("expected JSON string".to_string()));
    }
    let inner = &trimmed[1..trimmed.len() - 1];
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some('/') => out.push('/'),
            Some('b') => out.push('\u{0008}'),
            Some('f') => out.push('\u{000c}'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('u') => {
                let hex: String = chars.by_ref().take(4).collect();
                if hex.len() != 4 {
                    return Err(CodecError::InvalidJson("invalid \\u escape".to_string()));
                }
                let code = u16::from_str_radix(&hex, 16)
                    .map_err(|_| CodecError::InvalidJson("invalid \\u hex".to_string()))?;
                let c = char::from_u32(code as u32)
                    .ok_or_else(|| CodecError::InvalidJson("invalid unicode scalar".to_string()))?;
                out.push(c);
            }
            _ => {
                return Err(CodecError::InvalidJson(
                    "invalid escape sequence".to_string(),
                ));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_roundtrip_with_japanese_and_escapes() {
        let req = Request {
            version: PROTOCOL_VERSION,
            id: Some("req-0001".to_string()),
            cmd: "tick".to_string(),
            args_json: r#"{"n":2,"note":"行1\n行2"}"#.to_string(),
        };
        let line = encode_request(&req).expect("encode");
        assert!(line.ends_with('\n'));
        let decoded = decode_request(&line).expect("decode");
        assert_eq!(decoded, req);
    }

    #[test]
    fn response_error_roundtrip() {
        let resp = Response {
            version: PROTOCOL_VERSION,
            id: Some("req-0002".to_string()),
            ok: false,
            text: None,
            state_json: None,
            error: Some(ErrorBody {
                code: ErrorCode::InvalidArgs,
                message: "tick expects positive integer n".to_string(),
            }),
        };
        let line = encode_response(&resp).expect("encode");
        let decoded = decode_response(&line).expect("decode");
        assert_eq!(decoded, resp);
    }

    #[test]
    fn rejects_unsupported_version() {
        let raw = r#"{"version":99,"cmd":"status","args":{}}"#;
        let err = decode_request(raw).unwrap_err();
        assert_eq!(err, CodecError::UnsupportedVersion(99));
    }
}
