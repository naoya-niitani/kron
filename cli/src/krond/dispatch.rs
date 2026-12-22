use kron_core::NodeCore;
use kron_ipc::{ErrorBody, ErrorCode, PROTOCOL_VERSION, Request, Response};

pub fn dispatch_request(core: &mut NodeCore, req: &Request) -> Response {
    if req.version != PROTOCOL_VERSION {
        return err_resp(
            req.id.clone(),
            ErrorCode::UnsupportedVersion,
            format!("unsupported protocol version: {}", req.version),
        );
    }

    match req.cmd.as_str() {
        "status" | "snapshot" => ok_status(core, req.id.clone()),
        "tick" => {
            // NodeCore 側に tick 相当のメソッドがある場合はそれへ置き換える
            err_resp(
                req.id.clone(),
                ErrorCode::UnknownCmd,
                "tick is not supported by NodeCore yet",
            )
        }
        "health" => {
            if let Some(healthy) = parse_bool_arg(&req.args_json, "healthy") {
                core.set_healthy(healthy);
            }
            ok_status(core, req.id.clone())
        }
        "load" => match parse_u32_arg(&req.args_json, "value") {
            Some(value) => {
                core.record_load(value);
                ok_status(core, req.id.clone())
            }
            None => err_resp(
                req.id.clone(),
                ErrorCode::InvalidArgs,
                "load expects u32 field 'value'",
            ),
        },
        "trial" => {
            let mode = parse_string_arg(&req.args_json, "mode")
                .unwrap_or_else(|| "default-trial".to_string());
            match core.begin_trial(&mode) {
                Ok(_gen) => ok_status(core, req.id.clone()),
                Err(msg) => err_resp(req.id.clone(), ErrorCode::StateConflict, msg),
            }
        }
        "commit" => match core.commit_trial() {
            Ok(_gen) => ok_status(core, req.id.clone()),
            Err(msg) => err_resp(req.id.clone(), ErrorCode::StateConflict, msg),
        },
        "rollback" => match core.rollback_trial() {
            Ok(_gen) => ok_status(core, req.id.clone()),
            Err(msg) => err_resp(req.id.clone(), ErrorCode::StateConflict, msg),
        },
        "events" => {
            let drain = parse_bool_arg(&req.args_json, "drain").unwrap_or(false);
            let limit = parse_usize_arg(&req.args_json, "limit");
            let events_owned = if drain {
                core.drain_events()
            } else {
                let all = core.events();
                match limit {
                    Some(n) if all.len() > n => all[all.len() - n..].to_vec(),
                    _ => all.to_vec(),
                }
            };
            let text = if events_owned.is_empty() {
                "events: (none)".to_string()
            } else {
                events_owned
                    .iter()
                    .map(|e| format!("seq={} {:?}", e.seq, e.kind))
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            let state_json = build_state_json(core, &format_status(core));
            Response {
                version: PROTOCOL_VERSION,
                id: req.id.clone(),
                ok: true,
                text: Some(text),
                state_json: Some(state_json),
                error: None,
            }
        }
        other => err_resp(
            req.id.clone(),
            ErrorCode::UnknownCmd,
            format!("unknown command: {other}"),
        ),
    }
}

fn ok_status(core: &NodeCore, id: Option<String>) -> Response {
    let summary = format_status(core);
    let state_json = build_state_json(core, &summary);
    Response {
        version: PROTOCOL_VERSION,
        id,
        ok: true,
        text: Some(summary),
        state_json: Some(state_json),
        error: None,
    }
}

fn err_resp(id: Option<String>, code: ErrorCode, message: impl Into<String>) -> Response {
    Response {
        version: PROTOCOL_VERSION,
        id,
        ok: false,
        text: None,
        state_json: None,
        error: Some(ErrorBody {
            code,
            message: message.into(),
        }),
    }
}

fn format_status(core: &NodeCore) -> String {
    let st = core.status();
    format!(
        "node={} healthy={} phase={:?} gen={} counter={}",
        st.node_id, st.healthy, st.phase, st.committed_generation, st.monotonic_counter
    )
}

fn build_state_json(core: &NodeCore, summary: &str) -> String {
    let st = core.status();
    format!(
        "{{\"node\":\"{}\",\"healthy\":{},\"phase\":\"{:?}\",\"gen\":{},\"counter\":{},\"summary\":\"{}\"}}",
        escape_json(&st.node_id),
        st.healthy,
        st.phase,
        st.committed_generation,
        st.monotonic_counter,
        escape_json(summary)
    )
}

fn escape_json(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn find_json_field<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{key}\"");
    let pos = json.find(&needle)?;
    let rest = &json[pos + needle.len()..];
    let colon = rest.find(':')?;
    Some(rest[colon + 1..].trim_start())
}

fn parse_u32_arg(json: &str, key: &str) -> Option<u32> {
    let raw = find_json_field(json, key)?;
    let token: String = raw.chars().take_while(|c| c.is_ascii_digit()).collect();
    token.parse().ok()
}

fn parse_usize_arg(json: &str, key: &str) -> Option<usize> {
    let raw = find_json_field(json, key)?;
    let token: String = raw.chars().take_while(|c| c.is_ascii_digit()).collect();
    token.parse().ok()
}

fn parse_bool_arg(json: &str, key: &str) -> Option<bool> {
    let raw = find_json_field(json, key)?;
    if raw.starts_with("true") {
        Some(true)
    } else if raw.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

fn parse_string_arg(json: &str, key: &str) -> Option<String> {
    let raw = find_json_field(json, key)?;
    let inner = raw.strip_prefix('"')?;
    let end = inner.find('"')?;
    Some(inner[..end].to_string())
}
