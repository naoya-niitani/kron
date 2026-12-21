use crate::telemetry::{read_linux_load_sample, read_linux_mem_usage_pct};
use crate::{CommandAction, CommandError, ShellState};
use kron_core::{AutonomyAction, AutonomyPolicy, EventKindFilter};
use std::io::Write;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EventsQuery {
    pub(crate) drain: bool,
    pub(crate) kind: Option<EventKindFilter>,
    pub(crate) limit: Option<usize>,
}

fn parse_event_kind_arg(raw: &str) -> Result<EventKindFilter, CommandError> {
    EventKindFilter::parse(raw).ok_or_else(|| {
        CommandError::new(
            2,
            format!(
                "events: unknown kind '{raw}' (valid: tick, health, load, trial, commit, rollback, peer, autonomy)"
            ),
        )
    })
}

pub(crate) fn parse_events_args(args: &[&str]) -> Result<EventsQuery, CommandError> {
    let mut drain = false;
    let mut kind: Option<EventKindFilter> = None;
    let mut limit: Option<usize> = None;
    let mut i = 0;

    while i < args.len() {
        let arg = args[i];
        if arg == "drain" {
            if drain {
                return Err(CommandError::new(2, "usage: events: duplicate 'drain'"));
            }
            drain = true;
        } else if arg == "--kind" || arg == "-k" {
            i += 1;
            let Some(&raw_kind) = args.get(i) else {
                return Err(CommandError::new(
                    2,
                    format!("events: '{arg}' requires a kind value"),
                ));
            };
            if kind.is_some() {
                return Err(CommandError::new(
                    2,
                    "events: duplicate kind filter specified",
                ));
            }
            kind = Some(parse_event_kind_arg(raw_kind)?);
        } else if let Some(raw_kind) = arg.strip_prefix("--kind=") {
            if kind.is_some() {
                return Err(CommandError::new(
                    2,
                    "events: duplicate kind filter specified",
                ));
            }
            kind = Some(parse_event_kind_arg(raw_kind)?);
        } else if let Ok(n) = arg.parse::<usize>() {
            if limit.is_some() {
                return Err(CommandError::new(2, "events: duplicate count specified"));
            }
            limit = Some(n);
        } else if let Some(parsed) = EventKindFilter::parse(arg) {
            if kind.is_some() {
                return Err(CommandError::new(
                    2,
                    "events: duplicate kind filter specified",
                ));
            }
            kind = Some(parsed);
        } else {
            return Err(CommandError::new(
                2,
                format!(
                    "usage: events [drain | [n] [--kind <tick|health|load|trial|commit|rollback|peer|autonomy>]] (unexpected '{arg}')"
                ),
            ));
        }
        i += 1;
    }

    if drain && (kind.is_some() || limit.is_some()) {
        return Err(CommandError::new(
            2,
            "events: 'drain' cannot be combined with kind filter or count limit",
        ));
    }

    Ok(EventsQuery { drain, kind, limit })
}

pub(crate) fn help_text() -> &'static str {
    concat!(
        "navigation: pwd, ls [path], cd [path], cat <target>, stat [path], tree [path], find [path]\n",
        "files/util: touch <target>, write <target> <value...>, rm <target>, reset [target], echo <text...>, clear, history, help, exit|quit\n",
        "node/gen  : status, tick [n], health [true|false], load <u32>, sample-load, sample-mem, trial [mode], commit, rollback, events [drain | [n] [--kind <kind>]]\n",
        "cluster   : peers [stale [window]], peer-update <id> <true|false> [gen] [load|none], peer-remove <id>, autonomy [eval|step] [--overload <u32>] [--stale-window <u64>] [--offload <u32>]\n",
        "keys (TTY): Up/Down history, Left/Right/Home/End/Backspace/Delete edit, Ctrl+C cancel, Ctrl+D eof, Ctrl+L clear"
    )
}

impl ShellState {
    pub(crate) fn dispatch(
        &mut self,
        cmd: &str,
        args: &[&str],
        out: &mut dyn Write,
    ) -> Result<CommandAction, CommandError> {
        match cmd {
            "exit" | "quit" => return Ok(CommandAction::Exit),
            "clear" => {
                let _ = write!(out, "\x1B[2J\x1B[H");
                let _ = out.flush();
            }
            "echo" => {
                let _ = writeln!(out, "{}", args.join(" "));
            }
            "help" => {
                let _ = writeln!(out, "{}", help_text());
            }
            "history" => {
                let _ = self.write_history(out);
            }
            "pwd" => {
                let _ = writeln!(out, "{}", self.cwd);
            }
            "ls" => {
                let text = self.cmd_ls(args.first().copied())?;
                let _ = writeln!(out, "{text}");
            }
            "cd" => {
                let next = match args.first().copied() {
                    Some(raw) => self.resolve_path(Some(raw)),
                    None => "/".to_string(),
                };
                if self.is_dir(&next) {
                    self.cwd = next;
                } else if self.entry_exists(&next) {
                    return Err(CommandError::new(1, format!("cd: not a directory: {next}")));
                } else {
                    return Err(CommandError::new(
                        1,
                        format!("cd: no such directory: {next}"),
                    ));
                }
            }
            "cat" => {
                let text = self.cmd_cat(args.first().copied())?;
                let _ = writeln!(out, "{text}");
            }
            "stat" => {
                let text = self.cmd_stat(args.first().copied())?;
                let _ = writeln!(out, "{text}");
            }
            "tree" => {
                let text = self.cmd_tree(args.first().copied())?;
                let _ = writeln!(out, "{text}");
            }
            "find" => {
                let text = self.cmd_find(args.first().copied())?;
                let _ = writeln!(out, "{text}");
            }
            "touch" => {
                let msg = self.cmd_touch(args.first().copied())?;
                let _ = writeln!(out, "{msg}");
            }
            "write" => {
                let msg = self.cmd_write(args)?;
                let _ = writeln!(out, "{msg}");
            }
            "rm" => {
                let msg = self.cmd_rm(args.first().copied())?;
                let _ = writeln!(out, "{msg}");
            }
            "reset" => {
                let msg = self.cmd_reset(args.first().copied())?;
                let _ = writeln!(out, "{msg}");
            }
            "health" => match args.first().copied() {
                None => {
                    let _ = writeln!(out, "healthy={}", self.node.status().healthy);
                }
                Some("true") => {
                    self.node.set_healthy(true);
                    let _ = self.write_status(out);
                }
                Some("false") => {
                    self.node.set_healthy(false);
                    let _ = self.write_status(out);
                }
                Some(other) => {
                    return Err(CommandError::new(
                        2,
                        format!("usage: health [true|false] (got '{other}')"),
                    ));
                }
            },
            "status" => {
                let _ = self.write_status(out);
            }
            "tick" => {
                let count = match args.first().copied() {
                    None => 1,
                    Some(raw) => raw.parse::<usize>().map_err(|_| {
                        CommandError::new(2, format!("usage: tick [n] (invalid count '{raw}')"))
                    })?,
                }
                .max(1);
                for _ in 0..count {
                    let _ = self.node.advance();
                }
                let _ = self.write_status(out);
            }
            "load" => {
                let Some(raw) = args.first().copied() else {
                    return Err(CommandError::new(2, "usage: load <u32>"));
                };
                let val = raw.parse::<u32>().map_err(|_| {
                    CommandError::new(2, format!("usage: load <u32> (got '{raw}')"))
                })?;
                self.node.record_load(val);
                let _ = writeln!(out, "load_sample={val}");
            }
            "trial" => {
                let mode = args.first().copied().unwrap_or("default-trial");
                if let Err(err) = self.node.begin_trial(mode) {
                    return Err(CommandError::new(1, format!("trial error: {err}")));
                }
                let _ = self.write_status(out);
            }
            "commit" => {
                if let Err(err) = self.node.commit_trial() {
                    return Err(CommandError::new(1, format!("commit error: {err}")));
                }
                let _ = self.write_status(out);
            }
            "rollback" => {
                if let Err(err) = self.node.rollback_trial() {
                    return Err(CommandError::new(1, format!("rollback error: {err}")));
                }
                let _ = self.write_status(out);
            }
            "sample-load" => {
                let info = read_linux_load_sample(&self.proc_root.join("loadavg"))
                    .map_err(|err| CommandError::new(1, format!("sample-load error: {err}")))?;
                self.node.record_load(info.sample);
                let _ = writeln!(
                    out,
                    "sampled /proc/loadavg (1m={:.2}) -> load_sample={}",
                    info.raw_1m, info.sample
                );
            }
            "sample-mem" => {
                let info = read_linux_mem_usage_pct(&self.proc_root.join("meminfo"))
                    .map_err(|err| CommandError::new(1, format!("sample-mem error: {err}")))?;
                self.node.record_load(info.pct);
                let _ = writeln!(
                    out,
                    "sampled /proc/meminfo (used={}/{} KiB) -> load_sample={}%",
                    info.used_kib, info.total_kib, info.pct
                );
            }
            "events" => {
                let query = parse_events_args(args)?;
                let _ = self.write_events(query, out);
            }
            "peers" => {
                let text = self.cmd_peers(args)?;
                let _ = writeln!(out, "{text}");
            }
            "peer-update" => {
                let text = self.cmd_peer_update(args)?;
                let _ = writeln!(out, "{text}");
            }
            "peer-remove" => {
                let text = self.cmd_peer_remove(args)?;
                let _ = writeln!(out, "{text}");
            }
            "autonomy" => {
                let text = self.cmd_autonomy(args)?;
                let _ = writeln!(out, "{text}");
            }
            "tui" => return Ok(CommandAction::Tui),
            other => {
                return Err(CommandError::new(
                    2,
                    format!("unknown command: {other} (type 'help')"),
                ));
            }
        }
        Ok(CommandAction::Continue)
    }

    fn cmd_peers(&self, args: &[&str]) -> Result<String, CommandError> {
        let default_window = AutonomyPolicy::default().peer_stale_window;
        let current_seq = self.node.status().monotonic_counter;

        match args {
            [] => {
                let peers = self.node.peers();
                if peers.is_empty() {
                    return Ok("(no peers registered)".to_string());
                }
                let summary = self.node.summarize_peers(default_window);
                let mut lines: Vec<String> = peers
                    .iter()
                    .map(|p| Self::format_peer_summary(p, current_seq, default_window))
                    .collect();
                let lowest = summary
                    .lowest_load_healthy_peer
                    .as_ref()
                    .map(|p| p.peer_id.as_str())
                    .unwrap_or("none");
                lines.push(format!(
                    "summary: total={} active={} healthy={} unhealthy={} stale={} lowest_load_healthy={}",
                    summary.total,
                    summary.active,
                    summary.healthy_active,
                    summary.unhealthy_active,
                    summary.stale,
                    lowest
                ));
                Ok(lines.join("\n"))
            }
            ["stale"] => self.format_stale_peers(current_seq, default_window),
            ["stale", raw_win] => {
                let window = raw_win.parse::<u64>().map_err(|_| {
                    CommandError::new(
                        2,
                        format!("usage: peers [stale [window]] (invalid window '{raw_win}')"),
                    )
                })?;
                self.format_stale_peers(current_seq, window)
            }
            _ => Err(CommandError::new(2, "usage: peers [stale [window]]")),
        }
    }

    fn format_stale_peers(&self, current_seq: u64, window: u64) -> Result<String, CommandError> {
        if self.node.peer_count() == 0 {
            return Ok("(no peers registered)".to_string());
        }
        let stale = self.node.stale_peers(window);
        if stale.is_empty() {
            return Ok(format!("(no stale peers for window={window})"));
        }
        Ok(stale
            .iter()
            .map(|p| Self::format_peer_summary(p, current_seq, window))
            .collect::<Vec<_>>()
            .join("\n"))
    }

    fn cmd_peer_update(&mut self, args: &[&str]) -> Result<String, CommandError> {
        if args.len() < 2 || args.len() > 4 {
            return Err(CommandError::new(
                2,
                "usage: peer-update <peer_id> <true|false> [gen] [load|none]",
            ));
        }

        let peer_id = args[0];
        let healthy = match args[1] {
            "true" => true,
            "false" => false,
            other => {
                return Err(CommandError::new(
                    2,
                    format!("peer-update: healthy must be 'true' or 'false' (got '{other}')"),
                ));
            }
        };

        let generation = match args.get(2).copied() {
            None => 0,
            Some(raw) => raw
                .parse::<u64>()
                .map_err(|_| CommandError::new(2, format!("peer-update: invalid gen '{raw}'")))?,
        };

        let load_sample = match args.get(3).copied() {
            None | Some("none") => None,
            Some(raw) => Some(raw.parse::<u32>().map_err(|_| {
                CommandError::new(
                    2,
                    format!("peer-update: load must be <u32> or 'none' (got '{raw}')"),
                )
            })?),
        };

        let updated = self
            .node
            .observe_peer(peer_id, healthy, generation, load_sample)
            .map_err(|err| CommandError::new(1, format!("peer-update error: {err}")))?;

        Ok(Self::format_peer_summary(
            &updated,
            self.node.status().monotonic_counter,
            AutonomyPolicy::default().peer_stale_window,
        ))
    }

    fn cmd_peer_remove(&mut self, args: &[&str]) -> Result<String, CommandError> {
        let [peer_id] = args else {
            return Err(CommandError::new(2, "usage: peer-remove <peer_id>"));
        };
        if self.node.remove_peer(peer_id).is_some() {
            Ok(format!("removed peer {peer_id}"))
        } else {
            Err(CommandError::new(
                1,
                format!("peer-remove: unknown peer '{peer_id}'"),
            ))
        }
    }

    fn cmd_autonomy(&mut self, args: &[&str]) -> Result<String, CommandError> {
        let mut step = false;
        let mut mode_set = false;
        let mut policy = AutonomyPolicy::default();
        let mut i = 0;

        while i < args.len() {
            match args[i] {
                "eval" if !mode_set => {
                    step = false;
                    mode_set = true;
                }
                "step" if !mode_set => {
                    step = true;
                    mode_set = true;
                }
                "--overload" => {
                    i += 1;
                    let Some(&raw) = args.get(i) else {
                        return Err(CommandError::new(
                            2,
                            "autonomy: '--overload' requires a <u32> value",
                        ));
                    };
                    policy.overload_threshold = raw.parse::<u32>().map_err(|_| {
                        CommandError::new(2, format!("autonomy: invalid overload '{raw}'"))
                    })?;
                }
                "--stale-window" => {
                    i += 1;
                    let Some(&raw) = args.get(i) else {
                        return Err(CommandError::new(
                            2,
                            "autonomy: '--stale-window' requires a <u64> value",
                        ));
                    };
                    policy.peer_stale_window = raw.parse::<u64>().map_err(|_| {
                        CommandError::new(2, format!("autonomy: invalid stale-window '{raw}'"))
                    })?;
                }
                "--offload" => {
                    i += 1;
                    let Some(&raw) = args.get(i) else {
                        return Err(CommandError::new(
                            2,
                            "autonomy: '--offload' requires a <u32> value",
                        ));
                    };
                    policy.offload_load_threshold = raw.parse::<u32>().map_err(|_| {
                        CommandError::new(2, format!("autonomy: invalid offload '{raw}'"))
                    })?;
                }
                other => {
                    return Err(CommandError::new(
                        2,
                        format!(
                            "usage: autonomy [eval|step] [--overload <u32>] [--stale-window <u64>] [--offload <u32>] (unexpected '{other}')"
                        ),
                    ));
                }
            }
            i += 1;
        }

        let decision = if step {
            self.node
                .step_autonomy(policy)
                .map_err(|err| CommandError::new(1, format!("autonomy step error: {err}")))?
        } else {
            self.node.evaluate_autonomy(policy)
        };
        let peer_summary = self.node.summarize_peers(policy.peer_stale_window);
        let spare_id = self
            .node
            .lowest_load_healthy_peer(policy.peer_stale_window, policy.offload_load_threshold)
            .map(|p| p.peer_id)
            .unwrap_or_else(|| "none".to_string());

        let action_desc = match &decision.action {
            AutonomyAction::BeginTrial { mode } => format!("BeginTrial({mode})"),
            other => format!("{other:?}"),
        };
        let load = decision
            .local_load
            .map(|v| v.to_string())
            .unwrap_or_else(|| "none".to_string());

        let mut summary = format!(
            "action={action_desc} reason=\"{}\" phase={:?} healthy={} load={} peers={} (healthy={}, unhealthy={}, stale={}, spare={}) seq={}",
            decision.reason,
            decision.phase,
            decision.healthy,
            load,
            decision.peer_count,
            decision.healthy_peer_count,
            peer_summary.unhealthy_active,
            decision.stale_peer_count,
            spare_id,
            decision.seq
        );

        if step {
            let st = self.node.status();
            summary.push_str(&format!(
                "\nstate: phase={:?} gen={} profile={} counter={}",
                st.phase, st.committed_generation, st.profile, st.monotonic_counter
            ));
        }

        Ok(summary)
    }
}
