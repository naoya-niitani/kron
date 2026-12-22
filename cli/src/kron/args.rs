use kron_ipc::{PROTOCOL_VERSION, Request};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedArgs {
    pub json: bool,
    pub request: Request,
}

pub fn parse_args<I>(args: I) -> Result<ParsedArgs, String>
where
    I: IntoIterator<Item = String>,
{
    let mut json = false;
    let mut positional = Vec::new();

    for arg in args {
        if arg == "--json" {
            json = true;
        } else {
            positional.push(arg);
        }
    }

    let cmd = positional
        .first()
        .cloned()
        .ok_or_else(|| "usage: kron [--json] <status|tick|health|load|trial|commit|rollback|events|snapshot> [args...]".to_string())?;

    let args_json = match cmd.as_str() {
        "status" | "snapshot" | "commit" | "rollback" => "{}".to_string(),
        "tick" => {
            let n = positional
                .get(1)
                .map(|s| s.parse::<u32>())
                .transpose()
                .map_err(|_| "tick expects positive integer n".to_string())?
                .unwrap_or(1);
            format!("{{\"n\":{n}}}")
        }
        "health" => {
            let val = positional
                .get(1)
                .ok_or_else(|| "health expects true|false".to_string())?;
            let healthy = match val.as_str() {
                "true" | "1" | "up" => true,
                "false" | "0" | "down" => false,
                _ => return Err("health expects true|false".to_string()),
            };
            format!("{{\"healthy\":{healthy}}}")
        }
        "load" => {
            let value = positional
                .get(1)
                .ok_or_else(|| "load expects u32 value".to_string())?
                .parse::<u32>()
                .map_err(|_| "load expects u32 value".to_string())?;
            format!("{{\"value\":{value}}}")
        }
        "trial" => match positional.get(1) {
            Some(mode) => format!("{{\"mode\":\"{}\"}}", escape_json(mode)),
            None => "{}".to_string(),
        },
        "events" => {
            let drain = positional.iter().any(|a| a == "--drain");
            format!("{{\"drain\":{drain}}}")
        }
        other => return Err(format!("unknown command: {other}")),
    };

    Ok(ParsedArgs {
        json,
        request: Request {
            version: PROTOCOL_VERSION,
            id: None,
            cmd,
            args_json,
        },
    })
}

fn escape_json(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}
