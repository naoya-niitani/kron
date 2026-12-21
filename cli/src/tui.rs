use crate::ShellState;
use crate::tty::{KeyEvent, ReadLineOutcome, read_fallback_line, read_key_event};
use kron_core::{AutonomyAction, AutonomyPolicy};
use std::io::{self, IsTerminal, Write};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TuiMode {
    Nav,
    Repl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TermSize {
    pub(crate) cols: u16,
    pub(crate) rows: u16,
}

impl Default for TermSize {
    fn default() -> Self {
        Self { cols: 80, rows: 24 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TuiSnapshot {
    pub(crate) node_id: String,
    pub(crate) healthy: bool,
    pub(crate) phase: String,
    pub(crate) committed_generation: u64,
    pub(crate) monotonic_counter: u64,
    pub(crate) profile: String,
    pub(crate) load_display: String,
    pub(crate) cwd: String,
    pub(crate) autonomy_action: String,
    pub(crate) autonomy_reason: String,
    pub(crate) peer_total: usize,
    pub(crate) peer_healthy: usize,
    pub(crate) peer_stale: usize,
    pub(crate) peer_spare: String,
    pub(crate) recent_events: Vec<String>,
}

impl TuiSnapshot {
    pub(crate) fn capture(shell: &ShellState, event_limit: usize) -> Self {
        let policy = AutonomyPolicy::default();
        let st = shell.node.status();
        let decision = shell.node.evaluate_autonomy(policy);
        let summary = shell.node.summarize_peers(policy.peer_stale_window);
        let spare = shell
            .node
            .lowest_load_healthy_peer(policy.peer_stale_window, policy.offload_load_threshold)
            .map(|p| p.peer_id)
            .unwrap_or_else(|| "none".to_string());

        let action = match &decision.action {
            AutonomyAction::BeginTrial { mode } => format!("BeginTrial({mode})"),
            other => format!("{other:?}"),
        };

        let recent_events = shell
            .node
            .recent_events(event_limit)
            .into_iter()
            .map(|ev| format!("seq={} {:?}", ev.seq, ev.kind))
            .collect();

        Self {
            node_id: st.node_id,
            healthy: st.healthy,
            phase: format!("{:?}", st.phase),
            committed_generation: st.committed_generation,
            monotonic_counter: st.monotonic_counter,
            profile: st.profile,
            load_display: shell.load_display(),
            cwd: shell.cwd.clone(),
            autonomy_action: action,
            autonomy_reason: decision.reason,
            peer_total: summary.total,
            peer_healthy: summary.healthy_active,
            peer_stale: summary.stale,
            peer_spare: spare,
            recent_events,
        }
    }
}

fn char_width(ch: char) -> usize {
    if ch.is_ascii() { 1 } else { 2 }
}

fn display_width(s: &str) -> usize {
    s.chars().map(char_width).sum()
}

fn fit_to_width(s: &str, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    let mut out = String::new();
    let mut used = 0usize;
    let mut truncated = false;

    for ch in s.chars() {
        let w = char_width(ch);
        if used + w > width {
            truncated = true;
            break;
        }
        out.push(ch);
        used += w;
    }

    if truncated && width >= 1 {
        while !out.is_empty() && display_width(&out) >= width {
            out.pop();
        }
        if display_width(&out) + 1 <= width {
            out.push('…');
        }
    }

    let current = display_width(&out);
    if current < width {
        out.push_str(&" ".repeat(width - current));
    }
    out
}

fn box_line(inner: &str, width: usize) -> String {
    let inner_w = width.saturating_sub(2);
    format!("│{}│", fit_to_width(inner, inner_w))
}

fn split_box_line(left: &str, left_w: usize, right: &str, right_w: usize) -> String {
    format!(
        "│{}│{}│",
        fit_to_width(left, left_w),
        fit_to_width(right, right_w)
    )
}

pub(crate) fn render_dashboard(
    snap: &TuiSnapshot,
    mode: TuiMode,
    size: TermSize,
    status_line: &str,
) -> String {
    let width = (size.cols as usize).max(80);
    let mode_label = match mode {
        TuiMode::Nav => "NAV",
        TuiMode::Repl => "REPL",
    };

    let header = format!(
        " kron │ node: {} │ mode: {} │ gen: {} │ cnt: {} │ healthy: {}",
        snap.node_id, mode_label, snap.committed_generation, snap.monotonic_counter, snap.healthy
    );

    let left_rows = [
        " Node & Autonomy".to_string(),
        format!(" phase   : {}", snap.phase),
        format!(" profile : {}", snap.profile),
        format!(" load    : {}", snap.load_display),
        format!(
            " action  : {} ({})",
            snap.autonomy_action, snap.autonomy_reason
        ),
    ];

    let right_rows = [
        " Peers & VFS".to_string(),
        format!(
            " total   : {} (ok={} stale={})",
            snap.peer_total, snap.peer_healthy, snap.peer_stale
        ),
        format!(" spare   : {}", snap.peer_spare),
        format!(" cwd     : {}", snap.cwd),
        " boot    : Ready  ui=tui".to_string(),
    ];

    let mut lines = Vec::new();
    lines.push(format!("┌{}┐", "─".repeat(width - 2)));
    lines.push(box_line(&header, width));

    if width >= 96 {
        let left_w = (width - 3) * 56 / 100;
        let right_w = (width - 3).saturating_sub(left_w);
        lines.push(format!("├{}┬{}┤", "─".repeat(left_w), "─".repeat(right_w)));
        let row_count = left_rows.len().max(right_rows.len());
        for i in 0..row_count {
            let l = left_rows.get(i).map(String::as_str).unwrap_or("");
            let r = right_rows.get(i).map(String::as_str).unwrap_or("");
            lines.push(split_box_line(l, left_w, r, right_w));
        }
        lines.push(format!("├{}┴{}┤", "─".repeat(left_w), "─".repeat(right_w)));
    } else {
        lines.push(format!("├{}┤", "─".repeat(width - 2)));
        for l in &left_rows {
            lines.push(box_line(l, width));
        }
        lines.push(format!("├{}┤", "─".repeat(width - 2)));
        for r in &right_rows {
            lines.push(box_line(r, width));
        }
        lines.push(format!("├{}┤", "─".repeat(width - 2)));
    }

    lines.push(box_line(" Events (recent)", width));
    if snap.recent_events.is_empty() {
        lines.push(box_line("  (no events yet)", width));
    } else {
        for ev in &snap.recent_events {
            lines.push(box_line(&format!("  {ev}"), width));
        }
    }

    let guide = match mode {
        TuiMode::Nav => "[t]rial [c]ommit [r]ollback [a]utonomy-step [:]cmd [q]uit",
        TuiMode::Repl => "Enter: run  exit/quit: NAV",
    };
    lines.push(format!("├{}┤", "─".repeat(width - 2)));
    lines.push(box_line(&format!(" {guide} │ {status_line}"), width));
    lines.push(format!("└{}┘", "─".repeat(width - 2)));

    lines.join("\n")
}

pub(crate) fn run_tui(shell: &mut ShellState) -> io::Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::stdout();

    if !stdin.is_terminal() {
        let snap = TuiSnapshot::capture(shell, 5);
        let rendered = render_dashboard(&snap, TuiMode::Nav, TermSize::default(), "non-tty");
        writeln!(stdout, "{rendered}")?;
        return Ok(());
    }

    let mut mode = TuiMode::Nav;
    let mut status_line = String::from("ready");
    let size = TermSize::default();
    let mut needs_redraw = true;

    write!(stdout, "\x1B[?1049h")?;
    stdout.flush()?;

    loop {
        if needs_redraw {
            let snap = TuiSnapshot::capture(shell, 5);
            let rendered = render_dashboard(&snap, mode, size, &status_line);
            write!(stdout, "\x1B[H\x1B[2J{rendered}\r\n")?;
            stdout.flush()?;
            needs_redraw = false;
        }

        match mode {
            TuiMode::Nav => {
                let mut lock = stdin.lock();
                let Some(key) = read_key_event(&mut lock)? else {
                    break;
                };
                match key {
                    KeyEvent::Char('q') | KeyEvent::CtrlC => break,
                    KeyEvent::Char(':') => {
                        mode = TuiMode::Repl;
                        status_line = String::from("enter command");
                        needs_redraw = true;
                    }
                    KeyEvent::Char('t') => {
                        status_line = exec_quiet(shell, "trial tui-trial");
                        needs_redraw = true;
                    }
                    KeyEvent::Char('c') => {
                        status_line = exec_quiet(shell, "commit");
                        needs_redraw = true;
                    }
                    KeyEvent::Char('r') => {
                        status_line = exec_quiet(shell, "rollback");
                        needs_redraw = true;
                    }
                    KeyEvent::Char('a') => {
                        status_line = exec_quiet(shell, "autonomy step");
                        needs_redraw = true;
                    }
                    KeyEvent::CtrlL => {
                        needs_redraw = true;
                    }
                    _ => {}
                }
            }
            TuiMode::Repl => match read_fallback_line(&stdin, &mut stdout, "kron:tui> ")? {
                ReadLineOutcome::Line(line) => {
                    let trimmed = line.trim();
                    if trimmed == "exit" || trimmed == "quit" {
                        mode = TuiMode::Nav;
                        status_line = String::from("returned to NAV");
                    } else if !trimmed.is_empty() {
                        status_line = exec_quiet(shell, trimmed);
                        mode = TuiMode::Nav;
                    } else {
                        mode = TuiMode::Nav;
                    }
                    needs_redraw = true;
                }
                ReadLineOutcome::Interrupted => {
                    mode = TuiMode::Nav;
                    status_line = String::from("cancelled");
                    needs_redraw = true;
                }
                ReadLineOutcome::Eof => break,
            },
        }
    }

    write!(stdout, "\x1B[?1049l")?;
    stdout.flush()?;
    Ok(())
}

fn exec_quiet(shell: &mut ShellState, cmd: &str) -> String {
    let mut out = Vec::new();
    let mut err = Vec::new();
    let (_, code) = shell.execute_line_with_io(cmd, &mut out, &mut err);
    let text = if code == 0 {
        String::from_utf8_lossy(&out).trim().to_string()
    } else {
        String::from_utf8_lossy(&err).trim().to_string()
    };
    if text.is_empty() {
        format!("exit={code}")
    } else {
        text.lines().next().unwrap_or("").to_string()
    }
}
