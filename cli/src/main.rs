mod commands;
mod telemetry;
mod tty;
mod tui;
mod vfs;

use commands::EventsQuery;
use kron_core::{NodeCore, PeerState};
use std::collections::BTreeMap;
use std::env;
use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;
use tty::{ReadLineOutcome, read_fallback_line, read_interactive_line};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CommandError {
    pub(crate) code: i32,
    pub(crate) message: String,
}

impl CommandError {
    pub(crate) fn new(code: i32, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

pub(crate) enum CommandAction {
    Continue,
    Exit,
    Tui,
}

pub(crate) struct ShellState {
    pub(crate) node: NodeCore,
    pub(crate) cwd: String,
    pub(crate) history: Vec<String>,
    pub(crate) tmp: BTreeMap<String, String>,
    pub(crate) proc_root: PathBuf,
}

impl ShellState {
    pub(crate) fn new() -> Self {
        Self::with_proc_root("/proc")
    }

    pub(crate) fn with_proc_root(proc_root: impl Into<PathBuf>) -> Self {
        Self {
            node: NodeCore::new("kron-node"),
            cwd: "/".to_string(),
            history: Vec::new(),
            tmp: BTreeMap::new(),
            proc_root: proc_root.into(),
        }
    }

    pub(crate) fn load_display(&self) -> String {
        self.node
            .current_load()
            .map(|v| v.to_string())
            .unwrap_or_else(|| "none".to_string())
    }

    pub(crate) fn trial_mode_display(mode: Option<&str>) -> String {
        mode.unwrap_or("none").to_string()
    }

    pub(crate) fn format_latest_event(&self) -> String {
        self.node
            .latest_event()
            .map(|ev| format!("seq={}: {:?}", ev.seq, ev.kind))
            .unwrap_or_else(|| "(none)".to_string())
    }

    pub(crate) fn format_peer_summary(
        peer: &PeerState,
        current_seq: u64,
        stale_window: u64,
    ) -> String {
        let load = peer
            .load_sample
            .map(|v| v.to_string())
            .unwrap_or_else(|| "none".to_string());
        format!(
            "{} healthy={} gen={} load={} last_seq={} age={} stale={}",
            peer.peer_id,
            peer.healthy,
            peer.committed_generation,
            load,
            peer.last_seen_seq,
            peer.staleness(current_seq),
            peer.is_stale(current_seq, stale_window)
        )
    }

    pub(crate) fn write_history(&self, out: &mut dyn Write) -> io::Result<()> {
        if self.history.is_empty() {
            return writeln!(out, "(no history yet)");
        }
        for (idx, entry) in self.history.iter().enumerate() {
            writeln!(out, "{}: {}", idx + 1, entry)?;
        }
        Ok(())
    }

    pub(crate) fn write_status(&self, out: &mut dyn Write) -> io::Result<()> {
        let st = self.node.status();
        let load = self.load_display();
        writeln!(
            out,
            "node={} healthy={} phase={:?} gen={} profile={} load={} counter={}",
            st.node_id,
            st.healthy,
            st.phase,
            st.committed_generation,
            st.profile,
            load,
            st.monotonic_counter
        )
    }

    pub(crate) fn write_events(
        &mut self,
        query: EventsQuery,
        out: &mut dyn Write,
    ) -> io::Result<()> {
        if query.drain {
            let list = self.node.drain_events();
            if list.is_empty() {
                return writeln!(out, "(no events yet)");
            }
            for ev in list {
                writeln!(out, "seq={}: {:?}", ev.seq, ev.kind)?;
            }
            return Ok(());
        }

        if self.node.event_count() == 0 {
            return writeln!(out, "(no events yet)");
        }

        let list = self.node.query_events(query.kind, query.limit);
        if list.is_empty() {
            return writeln!(out, "(no matching events)");
        }

        for ev in list {
            writeln!(out, "seq={}: {:?}", ev.seq, ev.kind)?;
        }
        Ok(())
    }

    fn execute_line(&mut self, line: &str) -> (bool, i32) {
        let stdout = io::stdout();
        let stderr = io::stderr();
        let mut out = stdout.lock();
        let mut err = stderr.lock();
        self.execute_line_with_io(line, &mut out, &mut err)
    }

    pub(crate) fn execute_line_with_io(
        &mut self,
        line: &str,
        out: &mut dyn Write,
        err_out: &mut dyn Write,
    ) -> (bool, i32) {
        let trimmed = line.trim();
        let tokens: Vec<&str> = trimmed.split_whitespace().collect();
        let Some((&cmd, args)) = tokens.split_first() else {
            return (true, 0);
        };

        if cmd != "history" {
            self.history.push(trimmed.to_string());
        }

        match self.dispatch(cmd, args, out) {
            Ok(CommandAction::Continue) => (true, 0),
            Ok(CommandAction::Exit) => (false, 0),
            Ok(CommandAction::Tui) => {
                if let Err(err) = tui::run_tui(self) {
                    let _ = writeln!(err_out, "tui error: {err}");
                    (true, 1)
                } else {
                    (true, 0)
                }
            }
            Err(err) => {
                let _ = writeln!(err_out, "{}", err.message);
                (true, err.code)
            }
        }
    }
}

fn main() {
    let mut shell = ShellState::new();
    let args: Vec<String> = env::args().skip(1).collect();

    if !args.is_empty() {
        if args.len() == 1 && args[0] == "tui" {
            if let Err(err) = tui::run_tui(&mut shell) {
                eprintln!("tui error: {err}");
                std::process::exit(1);
            }
            return;
        }
        let joined = args.join(" ");
        let (_, code) = shell.execute_line(&joined);
        if code != 0 {
            std::process::exit(code);
        }
        return;
    }

    println!("kron terminal UI (type 'help' for commands, 'exit' to quit)");
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    let is_tty = stdin.is_terminal();

    loop {
        let prompt = format!("kron:{}> ", shell.cwd);
        let outcome = if is_tty {
            read_interactive_line(&stdin, &mut stdout, &prompt, &shell.history)
        } else {
            read_fallback_line(&stdin, &mut stdout, &prompt)
        };

        match outcome {
            Ok(ReadLineOutcome::Line(line)) => {
                let trimmed = line.trim();
                if trimmed == "tui" {
                    shell.history.push("tui".to_string());
                    if let Err(err) = tui::run_tui(&mut shell) {
                        eprintln!("tui error: {err}");
                    }
                    continue;
                }
                let (cont, _) = shell.execute_line(&line);
                if !cont {
                    break;
                }
            }
            Ok(ReadLineOutcome::Interrupted) => continue,
            Ok(ReadLineOutcome::Eof) | Err(_) => break,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tty::{KeyEvent, LineBuffer, read_key_event};
    use std::io::Cursor;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn run(shell: &mut ShellState, line: &str) -> (bool, i32, String, String) {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let (cont, code) = shell.execute_line_with_io(line, &mut out, &mut err);
        (
            cont,
            code,
            String::from_utf8(out).expect("valid utf8 stdout"),
            String::from_utf8(err).expect("valid utf8 stderr"),
        )
    }

    fn unique_temp_dir(prefix: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("{prefix}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn path_resolution_handles_root_relative_dot_and_parent() {
        let mut shell = ShellState::new();
        assert_eq!(shell.resolve_path(None), "/");
        assert_eq!(shell.resolve_path(Some("run/kron")), "/run/kron");
        assert_eq!(
            shell.resolve_path(Some("/run/kron/./load_sample")),
            "/run/kron/load_sample"
        );
        assert_eq!(shell.resolve_path(Some("..")), "/");

        let (_, code, _, _) = run(&mut shell, "cd /run/kron");
        assert_eq!(code, 0);
        assert_eq!(shell.cwd, "/run/kron");
        assert_eq!(shell.resolve_path(Some("healthy")), "/run/kron/healthy");
        assert_eq!(
            shell.resolve_path(Some("../../var/log/kron/events/latest")),
            "/var/log/kron/events/latest"
        );
        assert_eq!(shell.resolve_path(Some("../../tmp/note")), "/tmp/note");
    }

    #[test]
    fn navigation_ls_cd_cat_stat_tree_find_and_errors() {
        let mut shell = ShellState::new();

        let (_, code, out, err) = run(&mut shell, "ls");
        assert_eq!(code, 0);
        assert!(err.is_empty());
        assert!(out.contains("etc/"));
        assert!(out.contains("run/"));
        assert!(out.contains("var/"));
        assert!(out.contains("proc/"));
        assert!(out.contains("tmp/"));

        let (_, code, _, err) = run(&mut shell, "ls /missing");
        assert_eq!(code, 1);
        assert!(err.contains("No such file or directory"));

        let (_, code, _, err) = run(&mut shell, "cd /nope");
        assert_eq!(code, 1);
        assert!(err.contains("no such directory"));
        assert_eq!(shell.cwd, "/");

        let (_, code, _, err) = run(&mut shell, "cd /run/kron/healthy");
        assert_eq!(code, 1);
        assert!(err.contains("not a directory"));

        let (_, code, _, _) = run(&mut shell, "cd /run/kron");
        assert_eq!(code, 0);
        let (_, code, out, _) = run(&mut shell, "cat healthy");
        assert_eq!(code, 0);
        assert_eq!(out.trim(), "true");

        let (_, code, out, _) = run(&mut shell, "stat /run/kron/load_sample");
        assert_eq!(code, 0);
        assert!(out.contains("layer=metabolic"));
        assert!(out.contains("rollback=flush"));

        let (_, code, out, _) = run(&mut shell, "tree /etc/kron");
        assert_eq!(code, 0);
        assert!(out.contains("├── node_id"));
        assert!(out.contains("└── autonomy"));

        let (_, code, out, _) = run(&mut shell, "find /var/lib/kron/generations");
        assert_eq!(code, 0);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(
            lines,
            vec![
                "/var/lib/kron/generations",
                "/var/lib/kron/generations/phase",
                "/var/lib/kron/generations/committed",
                "/var/lib/kron/generations/trial_mode",
            ]
        );
    }

    #[test]
    fn tmp_touch_write_cat_rm_and_reset_work_safely() {
        let mut shell = ShellState::new();

        let (_, code, _, _) = run(&mut shell, "touch /tmp/note");
        assert_eq!(code, 0);
        let (_, code, out, _) = run(&mut shell, "cat /tmp/note");
        assert_eq!(code, 0);
        assert_eq!(out.trim(), "");

        let (_, code, _, _) = run(&mut shell, "write /tmp/note hello kron world");
        assert_eq!(code, 0);
        let (_, code, out, _) = run(&mut shell, "cat /tmp/note");
        assert_eq!(code, 0);
        assert_eq!(out.trim(), "hello kron world");

        let (_, code, out, _) = run(&mut shell, "stat /tmp/note");
        assert_eq!(code, 0);
        assert!(out.contains("layer=scratch_tmp"));
        assert!(out.contains("bytes=16"));

        let (_, code, _, err) = run(&mut shell, "write /run/kron/monotonic_counter 999");
        assert_eq!(code, 1);
        assert!(err.contains("read-only"));

        let (_, code, _, err) = run(&mut shell, "rm /run/kron/healthy");
        assert_eq!(code, 1);
        assert!(err.contains("protected or read-only"));

        let (_, code, _, _) = run(&mut shell, "rm /tmp/note");
        assert_eq!(code, 0);
        let (_, code, _, err) = run(&mut shell, "cat /tmp/note");
        assert_eq!(code, 1);
        assert!(err.contains("No such entry"));

        let (_, code, _, _) = run(&mut shell, "write /run/kron/load_sample 88");
        assert_eq!(code, 0);
        let (_, code, _, _) = run(&mut shell, "write /tmp/a 1");
        assert_eq!(code, 0);

        let (_, code, _, _) = run(&mut shell, "reset load_sample");
        assert_eq!(code, 0);
        let (_, code, out, _) = run(&mut shell, "cat /run/kron/load_sample");
        assert_eq!(code, 0);
        assert_eq!(out.trim(), "none");
        assert_eq!(shell.tmp.get("a").map(String::as_str), Some("1"));

        let (_, code, _, _) = run(&mut shell, "reset /tmp");
        assert_eq!(code, 0);
        assert!(shell.tmp.is_empty());
    }

    #[test]
    fn node_generation_events_and_history_commands_match_spec() {
        let mut shell = ShellState::new();

        let (_, code, out, _) = run(&mut shell, "tick 2");
        assert_eq!(code, 0);
        assert!(out.contains("counter=2"));

        let (_, code, _, err) = run(&mut shell, "tick nope");
        assert_eq!(code, 2);
        assert!(err.contains("usage: tick"));

        let (_, code, _, _) = run(&mut shell, "trial low-latency");
        assert_eq!(code, 0);
        let (_, code, _, err) = run(&mut shell, "trial second");
        assert_eq!(code, 1);
        assert!(err.contains("trial error"));

        let (_, code, _, _) = run(&mut shell, "load 42");
        assert_eq!(code, 0);
        let (_, code, out, _) = run(&mut shell, "commit");
        assert_eq!(code, 0);
        assert!(out.contains("gen=1"));
        assert!(out.contains("profile=profile-low-latency"));

        let (_, code, out, _) = run(&mut shell, "cat /var/log/kron/events/count");
        assert_eq!(code, 0);
        assert_eq!(out.trim(), "5");

        let (_, code, out, _) = run(&mut shell, "events drain");
        assert_eq!(code, 0);
        assert!(out.contains("TrialCommitted"));
        let (_, code, out, _) = run(&mut shell, "cat /var/log/kron/events/count");
        assert_eq!(code, 0);
        assert_eq!(out.trim(), "0");

        let (_, code, out, _) = run(&mut shell, "history");
        assert_eq!(code, 0);
        assert!(!out.contains("history"));
        assert!(out.contains("1: tick 2"));

        let (cont, code, _, _) = run(&mut shell, "exit");
        assert!(!cont);
        assert_eq!(code, 0);
    }

    #[test]
    fn proc_sampling_parses_mock_loadavg_and_meminfo() {
        let dir = unique_temp_dir("kron-proc-test");
        std::fs::write(dir.join("loadavg"), "0.42 0.30 0.25 1/128 999\n").expect("write loadavg");
        std::fs::write(
            dir.join("meminfo"),
            "MemTotal:       1000 kB\nMemFree:         200 kB\nMemAvailable:    250 kB\n",
        )
        .expect("write meminfo");

        let mut shell = ShellState::with_proc_root(&dir);

        let (_, code, out, _) = run(&mut shell, "sample-load");
        assert_eq!(code, 0);
        assert!(out.contains("load_sample=42"));
        assert_eq!(shell.node.current_load(), Some(42));

        let (_, code, out, _) = run(&mut shell, "sample-mem");
        assert_eq!(code, 0);
        assert!(out.contains("load_sample=75%"));
        assert_eq!(shell.node.current_load(), Some(75));

        let (_, code, out, _) = run(&mut shell, "cat /proc/loadavg");
        assert_eq!(code, 0);
        assert!(out.starts_with("0.42 0.30"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn line_buffer_history_navigation_preserves_draft_and_bounds() {
        let history = vec![
            "pwd".to_string(),
            "cd /run/kron".to_string(),
            "ls".to_string(),
        ];
        let mut buf = LineBuffer::new();
        for ch in "st".chars() {
            buf.insert_char(ch);
        }

        assert!(buf.history_up(&history));
        assert_eq!(buf.as_string(), "ls");

        assert!(buf.history_up(&history));
        assert_eq!(buf.as_string(), "cd /run/kron");

        assert!(buf.history_up(&history));
        assert_eq!(buf.as_string(), "pwd");

        assert!(!buf.history_up(&history));
        assert_eq!(buf.as_string(), "pwd");

        assert!(buf.history_down(&history));
        assert_eq!(buf.as_string(), "cd /run/kron");

        assert!(buf.history_down(&history));
        assert_eq!(buf.as_string(), "ls");

        assert!(buf.history_down(&history));
        assert_eq!(buf.as_string(), "st");

        assert!(!buf.history_down(&history));
        assert_eq!(buf.as_string(), "st");
    }

    #[test]
    fn line_buffer_cursor_and_editing_operations() {
        let mut buf = LineBuffer::new();
        assert!(!buf.backspace());

        for ch in "abc".chars() {
            buf.insert_char(ch);
        }
        assert!(buf.move_left());
        buf.insert_char('X');
        assert_eq!(buf.as_string(), "abXc");
        assert_eq!(buf.cursor, 3);

        assert!(buf.backspace());
        assert_eq!(buf.as_string(), "abc");
        assert!(buf.move_home());
        assert!(buf.delete());
        assert_eq!(buf.as_string(), "bc");
        assert!(buf.move_end());
        assert!(!buf.move_right());
    }

    #[test]
    fn key_decoder_recognizes_arrows_controls_and_utf8() {
        let bytes = b"\x1B[A\x1B[B\x1B[C\x1B[D\x1BOB\x03\x04\x0C\x7F\r";
        let mut cursor = Cursor::new(&bytes[..]);
        let mut keys = Vec::new();
        while let Some(k) = read_key_event(&mut cursor).expect("decode key") {
            keys.push(k);
        }
        assert_eq!(
            keys,
            vec![
                KeyEvent::Up,
                KeyEvent::Down,
                KeyEvent::Right,
                KeyEvent::Left,
                KeyEvent::Down,
                KeyEvent::CtrlC,
                KeyEvent::CtrlD,
                KeyEvent::CtrlL,
                KeyEvent::Backspace,
                KeyEvent::Enter,
            ]
        );

        let utf8 = "あ".as_bytes();
        let mut cursor = Cursor::new(utf8);
        assert_eq!(
            read_key_event(&mut cursor).expect("decode utf8"),
            Some(KeyEvent::Char('あ'))
        );
    }

    #[test]
    fn events_command_supports_filters_limits_and_error_cases() {
        let mut shell = ShellState::new();
        run(&mut shell, "tick 2");
        run(&mut shell, "load 15");
        run(&mut shell, "health false");
        run(&mut shell, "load 35");
        run(&mut shell, "trial fast");
        run(&mut shell, "load 55");

        let (_, code, out, _) = run(&mut shell, "events 2");
        assert_eq!(code, 0);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("TrialStarted"));
        assert!(lines[1].contains("LoadRecorded { sample: 55 }"));

        let (_, code, out, _) = run(&mut shell, "events --kind load");
        assert_eq!(code, 0);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 3);
        assert!(lines.iter().all(|l| l.contains("LoadRecorded")));

        let (_, code, out, _) = run(&mut shell, "events -k load 2");
        assert_eq!(code, 0);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("sample: 35"));
        assert!(lines[1].contains("sample: 55"));

        let (_, code, out, _) = run(&mut shell, "events --kind=tick 1");
        assert_eq!(code, 0);
        assert_eq!(out.lines().count(), 1);
        assert!(out.contains("Tick"));

        let (_, code, out, _) = run(&mut shell, "events rollback");
        assert_eq!(code, 0);
        assert_eq!(out.trim(), "(no matching events)");

        let (_, code, out, _) = run(&mut shell, "ls /var/log/kron/events");
        assert_eq!(code, 0);
        assert!(out.contains("count=7"));
        assert!(out.contains("capacity=256"));
        assert!(out.contains("dropped=0"));

        let (_, code, out, _) = run(&mut shell, "stat /var/log/kron/events");
        assert_eq!(code, 0);
        assert!(out.contains("count=7"));
        assert!(out.contains("dropped=0"));

        for (cmd, needle) in [
            ("events --kind", "requires a kind value"),
            ("events --kind bogus", "unknown kind"),
            ("events drain --kind load", "cannot be combined"),
            ("events unknown_flag", "usage: events"),
        ] {
            let (_, code, _, err) = run(&mut shell, cmd);
            assert_eq!(code, 2);
            assert!(err.contains(needle));
        }
    }

    #[test]
    fn proc_sampling_handles_boundaries_and_invalid_inputs() {
        let dir = unique_temp_dir("kron-proc-edge");
        let mut shell = ShellState::with_proc_root(&dir);

        let (_, code, _, err) = run(&mut shell, "sample-load");
        assert_eq!(code, 1);
        assert!(err.contains("sample-load error"));

        let (_, code, _, err) = run(&mut shell, "sample-mem");
        assert_eq!(code, 1);
        assert!(err.contains("sample-mem error"));

        std::fs::write(
            dir.join("meminfo"),
            "MemTotal: 1000 kB\nMemAvailable: 1000 kB\n",
        )
        .expect("write meminfo 0%");
        let (_, code, out, _) = run(&mut shell, "sample-mem");
        assert_eq!(code, 0);
        assert!(out.contains("load_sample=0%"));
        assert_eq!(shell.node.current_load(), Some(0));

        std::fs::write(
            dir.join("meminfo"),
            "MemTotal: 1000 kB\nMemAvailable: 0 kB\n",
        )
        .expect("write meminfo 100%");
        let (_, code, out, _) = run(&mut shell, "sample-mem");
        assert_eq!(code, 0);
        assert!(out.contains("load_sample=100%"));
        assert_eq!(shell.node.current_load(), Some(100));

        std::fs::write(
            dir.join("meminfo"),
            "MemTotal: 1000 kB\nMemAvailable: 1500 kB\n",
        )
        .expect("write meminfo clamped");
        let (_, code, out, _) = run(&mut shell, "sample-mem");
        assert_eq!(code, 0);
        assert!(out.contains("load_sample=0%"));

        std::fs::write(dir.join("meminfo"), "MemTotal: 0 kB\nMemAvailable: 0 kB\n")
            .expect("write zero MemTotal");
        let (_, code, _, err) = run(&mut shell, "sample-mem");
        assert_eq!(code, 1);
        assert!(err.contains("MemTotal is zero"));

        std::fs::write(dir.join("meminfo"), "MemTotal:\nMemAvailable: 10 kB\n")
            .expect("write missing value");
        let (_, code, _, err) = run(&mut shell, "sample-mem");
        assert_eq!(code, 1);
        assert!(err.contains("missing value for MemTotal"));

        std::fs::write(dir.join("meminfo"), "MemTotal: 1000 kB\n")
            .expect("write missing MemAvailable");
        let (_, code, _, err) = run(&mut shell, "sample-mem");
        assert_eq!(code, 1);
        assert!(err.contains("MemAvailable not found"));

        std::fs::write(dir.join("loadavg"), "0.00 0.00 0.00 1/1 1\n").expect("write zero load");
        let (_, code, out, _) = run(&mut shell, "sample-load");
        assert_eq!(code, 0);
        assert!(out.contains("load_sample=0"));

        std::fs::write(dir.join("loadavg"), "99999999999.0 0.00 0.00 1/1 1\n")
            .expect("write huge load");
        let (_, code, _, _) = run(&mut shell, "sample-load");
        assert_eq!(code, 0);
        assert_eq!(shell.node.current_load(), Some(u32::MAX));

        for bad in ["-0.5 0.0 0.0", "NaN 0.0 0.0", "", "abc 0.0 0.0"] {
            std::fs::write(dir.join("loadavg"), bad).expect("write bad load");
            let (_, code, _, err) = run(&mut shell, "sample-load");
            assert_eq!(code, 1, "expected error for '{bad}'");
            assert!(err.contains("sample-load error"));
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn peers_vfs_and_autonomy_commands_work_end_to_end() {
        let mut shell = ShellState::new();

        let (_, code, out, _) = run(&mut shell, "peers");
        assert_eq!(code, 0);
        assert_eq!(out.trim(), "(no peers registered)");

        let (_, code, out, _) = run(&mut shell, "peer-update peer-a true 1 20");
        assert_eq!(code, 0);
        assert!(out.contains("peer-a healthy=true gen=1 load=20"));

        let (_, code, out, _) = run(&mut shell, "ls /var/lib/kron/peers");
        assert_eq!(code, 0);
        assert!(out.contains("peer-a"));

        let (_, code, _, _) = run(&mut shell, "cd /var/lib/kron/peers");
        assert_eq!(code, 0);
        let (_, code, out, _) = run(&mut shell, "cat peer-a");
        assert_eq!(code, 0);
        assert!(out.contains("committed_generation=1"));
        assert!(out.contains("load_sample=20"));

        let (_, code, out, _) = run(&mut shell, "stat /var/lib/kron/peers/peer-a");
        assert_eq!(code, 0);
        assert!(out.contains("layer=peer_observation"));

        let (_, code, out, _) = run(&mut shell, "cat /run/kron/autonomy");
        assert_eq!(code, 0);
        assert!(out.contains("action=Maintain"));

        run(&mut shell, "load 92");
        let (_, code, out, _) = run(&mut shell, "autonomy");
        assert_eq!(code, 0);
        assert!(out.contains("action=BeginTrial(offload-peer-a)"));

        let (_, code, out, _) = run(&mut shell, "autonomy step");
        assert_eq!(code, 0);
        assert!(out.contains("phase=Trial"));
        assert!(out.contains("profile=profile-offload-peer-a"));

        run(&mut shell, "load 25");
        let (_, code, out, _) = run(&mut shell, "autonomy step");
        assert_eq!(code, 0);
        assert!(out.contains("action=CommitTrial"));
        assert!(out.contains("phase=Stable gen=1"));

        run(&mut shell, "tick 2");
        let (_, code, out, _) = run(&mut shell, "peers stale 0");
        assert_eq!(code, 0);
        assert!(out.contains("peer-a"));
        assert!(out.contains("stale=true"));

        let (_, code, out, _) = run(&mut shell, "events --kind autonomy");
        assert_eq!(code, 0);
        assert_eq!(out.lines().count(), 2);

        let (_, code, out, _) = run(&mut shell, "peer-remove peer-a");
        assert_eq!(code, 0);
        assert!(out.contains("removed peer peer-a"));

        for (cmd, expected_code) in [
            ("peer-update", 2),
            ("peer-update peer-a maybe", 2),
            ("peer-update peer-a true bad_gen", 2),
            ("peer-update peer-a true 1 bad_load", 2),
            ("peer-update kron-node true", 1),
            ("peer-remove missing", 1),
            ("peers stale nope", 2),
            ("autonomy bogus", 2),
            ("autonomy --overload bad", 2),
        ] {
            let (_, code, _, err) = run(&mut shell, cmd);
            assert_eq!(
                code, expected_code,
                "unexpected exit code for '{cmd}': {err}"
            );
            assert!(!err.is_empty());
        }
    }

    #[test]
    fn multi_peer_continuous_scenario_with_rollback_retry_and_events() {
        let mut shell = ShellState::new();

        run(&mut shell, "peer-update peer-a true 0 35");
        run(&mut shell, "peer-update peer-b true 0 10");
        run(&mut shell, "peer-update peer-c false 0 5");

        let (_, code, out, _) = run(&mut shell, "peers");
        assert_eq!(code, 0);
        assert!(out.contains(
            "summary: total=3 active=3 healthy=2 unhealthy=1 stale=0 lowest_load_healthy=peer-b"
        ));

        run(&mut shell, "load 90");
        let (_, code, out, _) = run(&mut shell, "autonomy eval");
        assert_eq!(code, 0);
        assert!(out.contains("action=BeginTrial(offload-peer-b)"));
        assert!(out.contains("spare=peer-b"));

        let (_, code, out, _) = run(&mut shell, "autonomy step");
        assert_eq!(code, 0);
        assert!(out.contains("phase=Trial"));

        run(&mut shell, "load 96");
        let (_, code, out, _) = run(&mut shell, "autonomy step");
        assert_eq!(code, 0);
        assert!(out.contains("action=RollbackTrial"));
        assert!(out.contains("phase=Stable gen=0 profile=profile-default"));
        let (_, code, out, _) = run(&mut shell, "cat /run/kron/load_sample");
        assert_eq!(code, 0);
        assert_eq!(out.trim(), "none");

        run(&mut shell, "tick 6");
        run(&mut shell, "peer-update peer-a true 0 25");

        let (_, code, out, _) = run(&mut shell, "peers stale");
        assert_eq!(code, 0);
        assert!(out.contains("peer-b"));
        assert!(out.contains("peer-c"));
        assert!(!out.contains("peer-a"));

        run(&mut shell, "load 88");
        let (_, code, out, _) = run(&mut shell, "autonomy step");
        assert_eq!(code, 0);
        assert!(out.contains("action=BeginTrial(offload-peer-a)"));

        run(&mut shell, "load 18");
        let (_, code, out, _) = run(&mut shell, "autonomy step");
        assert_eq!(code, 0);
        assert!(out.contains("action=CommitTrial"));
        assert!(out.contains("phase=Stable gen=1 profile=profile-offload-peer-a"));

        run(&mut shell, "tick 6");
        run(&mut shell, "load 91");
        let (_, code, out, _) = run(&mut shell, "autonomy eval");
        assert_eq!(code, 0);
        assert!(out.contains("action=BeginTrial(overload-brake)"));
        assert!(out.contains("spare=none"));

        let (_, code, out, _) = run(&mut shell, "events --kind rollback");
        assert_eq!(code, 0);
        assert_eq!(out.lines().count(), 1);

        let (_, code, out, _) = run(&mut shell, "events --kind commit");
        assert_eq!(code, 0);
        assert_eq!(out.lines().count(), 1);

        let (_, code, out, _) = run(&mut shell, "events --kind peer");
        assert_eq!(code, 0);
        assert_eq!(out.lines().count(), 4);

        let (_, code, out, _) = run(&mut shell, "events --kind autonomy");
        assert_eq!(code, 0);
        assert_eq!(out.lines().count(), 4);

        let (_, code, out, _) = run(&mut shell, "cat /run/kron/autonomy");
        assert_eq!(code, 0);
        assert!(out.contains("BeginTrial"));
    }
}
