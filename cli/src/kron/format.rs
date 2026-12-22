use kron_ipc::Response;

pub fn format_response(resp: &Response, as_json: bool) -> Result<String, String> {
    if as_json {
        let state = resp.state_json.as_deref().unwrap_or("null");
        if resp.ok {
            let text = resp.text.as_deref().unwrap_or("");
            Ok(format!(
                "{{\"ok\":true,\"text\":\"{}\",\"state\":{}}}",
                escape_json(text),
                state
            ))
        } else {
            let (code, msg) = match &resp.error {
                Some(e) => (e.code.as_str(), e.message.as_str()),
                None => ("INTERNAL_ERROR", "unknown error"),
            };
            Err(format!(
                "{{\"ok\":false,\"code\":\"{}\",\"message\":\"{}\"}}",
                escape_json(code),
                escape_json(msg)
            ))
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
    s.replace('\\', "\\\\").replace('"', "\\\"")
}
