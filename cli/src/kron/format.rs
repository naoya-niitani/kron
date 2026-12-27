use kron_ipc::{ErrorBody, ErrorCode, Response};

pub fn error_exit_code(err: Option<&ErrorBody>) -> i32 {
    match err.map(|e| &e.code) {
        Some(
            ErrorCode::InvalidJson
            | ErrorCode::UnsupportedVersion
            | ErrorCode::UnknownCmd
            | ErrorCode::InvalidArgs,
        ) => 2,
        _ => 1,
    }
}

pub fn format_error_json(resp: &Response) -> String {
    let (code, msg) = match &resp.error {
        Some(e) => (e.code.as_str(), e.message.as_str()),
        None => ("INTERNAL_ERROR", "unknown error"),
    };
    format!(
        "{{\"ok\":false,\"code\":\"{}\",\"message\":\"{}\"}}",
        escape_json(code),
        escape_json(msg)
    )
}

pub fn format_response(resp: &Response, as_json: bool) -> Result<String, String> {
    if as_json {
        if resp.ok {
            let state = resp.state_json.as_deref().unwrap_or("null");
            let text = resp.text.as_deref().unwrap_or("");
            Ok(format!(
                "{{\"ok\":true,\"text\":\"{}\",\"state\":{}}}",
                escape_json(text),
                state
            ))
        } else {
            Ok(format_error_json(resp))
        }
    } else if resp.ok {
        Ok(resp.text.clone().unwrap_or_default())
    } else {
        let msg = resp
            .error
            .as_ref()
            .map(|e| format!("{}: {}", e.code.as_str(), e.message))
            .unwrap_or_else(|| "request failed".to_string());
        Err(msg)
    }
}

fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}
