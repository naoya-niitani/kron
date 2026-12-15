use kron_core::{AutonomyAction, AutonomyPolicy, EventKindFilter, NodeCore, PeerState};
use std::collections::BTreeMap;
use std::env;
use std::io::{self, BufRead, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};

const TOP_LEVEL_DIRS: [&str; 7] = [
    "state",
    "generations",
    "layers",
    "events",
    "proc",
    "peers",
    "tmp",
];

#[derive(Debug, Clone, PartialEq, Eq)]
struct CommandError {
    code: i32,
    message: String,
}

impl CommandError {
    fn new(code: i32, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

enum CommandAction {
    Continue,
    Exit,
}

struct ShellState {
    node: NodeCore,
    cwd: String,
    history: Vec<String>,
    tmp: BTreeMap<String, String>,
    proc_root: PathBuf,
}

impl ShellState {
    fn new() -> Self {
        Self::with_proc_root("/proc")
    }

    fn with_proc_root(proc_root: impl Into<PathBuf>) -> Self {
        Self {
            node: NodeCore::new("kron-node"),
            cwd: "/".to_string(),
            history: Vec::new(),
            tmp: BTreeMap::new(),
            proc_root: proc_root.into(),
        }
    }

    fn resolve_path(&self, target: Option<&str>) -> String {
        let raw = match target {
            None | Some("") | Some(".") => return self.cwd.clone(),
            Some("/") => return "/".to_string(),
            Some(p) => p,
        };

        let mut parts: Vec<&str> = if raw.starts_with('/') {
            Vec::new()
        } else {
            self.cwd.split('/').filter(|s| !s.is_empty()).collect()
        };

        for seg in raw.split('/') {
            match seg {
                "" | "." => {}
                ".." => {
                    parts.pop();
                }
                name => parts.push(name),
            }
        }

        if parts.is_empty() {
            "/".to_string()
        } else {
            format!("/{}", parts.join("/"))
        }
    }

    fn normalize_entry_alias(path: &str) -> &str {
        match path {
            "/layers/generation_bound.profile" => "/layers/profile",
            "/layers/metabolic.load_sample" => "/layers/load_sample",
            "/layers/irreversible.secret_fingerprint" => "/layers/secret_fingerprint",
            other => other,
        }
    }

    fn is_dir(&self, path: &str) -> bool {
        matches!(
            path,
            "/" | "/state" | "/generations" | "/layers" | "/events" | "/proc" | "/peers" | "/tmp"
        )
    }

    fn tmp_entry_name(path: &str) -> Option<&str> {
        let rest = path.strip_prefix("/tmp/")?;
        if rest.is_empty() || rest.contains('/') {
            None
        } else {
            Some(rest)
        }
    }

    fn peer_entry_name(path: &str) -> Option<&str> {
        let rest = path.strip_prefix("/peers/")?;
        if rest.is_empty() || rest.contains('/') {
            None
        } else {
            Some(rest)
        }
    }

    fn entry_exists(&self, path: &str) -> bool {
        let normalized = Self::normalize_entry_alias(path);
        if matches!(
            normalized,
            "/state/node_id"
                | "/state/healthy"
                | "/state/autonomy"
                | "/state/monotonic_counter"
                | "/generations/phase"
                | "/generations/committed_generation"
                | "/generations/trial_mode"
                | "/layers/profile"
                | "/layers/load_sample"
                | "/layers/secret_fingerprint"
                | "/events/latest"
                | "/events/count"
                | "/events/list"
                | "/proc/loadavg"
                | "/proc/meminfo"
        ) {
            return true;
        }
        Self::tmp_entry_name(normalized).is_some_and(|name| self.tmp.contains_key(name))
            || Self::peer_entry_name(normalized).is_some_and(|id| self.node.peer(id).is_some())
    }

    fn path_exists(&self, path: &str) -> bool {
        self.is_dir(path) || self.entry_exists(path)
    }

    fn dir_children(&self, dir: &str) -> Option<Vec<(String, bool)>> {
        let list: Vec<(String, bool)> = match dir {
            "/" => TOP_LEVEL_DIRS
                .iter()
                .map(|d| ((*d).to_string(), true))
                .collect(),
            "/state" => vec![
                ("node_id".to_string(), false),
                ("healthy".to_string(), false),
                ("autonomy".to_string(), false),
                ("monotonic_counter".to_string(), false),
            ],
            "/generations" => vec![
                ("phase".to_string(), false),
                ("committed_generation".to_string(), false),
                ("trial_mode".to_string(), false),
            ],
            "/layers" => vec![
                ("profile".to_string(), false),
                ("load_sample".to_string(), false),
                ("secret_fingerprint".to_string(), false),
            ],
            "/events" => vec![
                ("latest".to_string(), false),
                ("count".to_string(), false),
                ("list".to_string(), false),
            ],
            "/proc" => vec![
                ("loadavg".to_string(), false),
                ("meminfo".to_string(), false),
            ],
            "/peers" => self
                .node
                .peers()
                .into_iter()
                .map(|p| (p.peer_id, false))
                .collect(),
            "/tmp" => self.tmp.keys().map(|k| (k.clone(), false)).collect(),
            _ => return None,
        };
        Some(list)
    }

    fn child_path(parent: &str, name: &str) -> String {
        if parent == "/" {
            format!("/{name}")
        } else {
            format!("{parent}/{name}")
        }
    }

    fn load_display(&self) -> String {
        self.node
            .current_load()
            .map(|v| v.to_string())
            .unwrap_or_else(|| "none".to_string())
    }

    fn trial_mode_display(mode: Option<&str>) -> String {
        mode.unwrap_or("none").to_string()
    }

    fn format_latest_event(&self) -> String {
        self.node
            .latest_event()
            .map(|ev| format!("seq={}: {:?}", ev.seq, ev.kind))
            .unwrap_or_else(|| "(none)".to_string())
    }

    fn format_peer_summary(peer: &PeerState, current_seq: u64, stale_window: u64) -> String {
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

    fn cmd_ls(&self, target: Option<&str>) -> Result<String, CommandError> {
        let path = self.resolve_path(target);
        let st = self.node.status();
        let load = self.load_display();
        let policy = AutonomyPolicy::default();

        match path.as_str() {
            "/" => Ok("state/  generations/  layers/  events/  proc/  peers/  tmp/".to_string()),
            "/state" => {
                let decision = self.node.evaluate_autonomy(policy);
                Ok(format!(
                    "node_id={}\nhealthy={}\nautonomy={}\nmonotonic_counter={}",
                    st.node_id,
                    st.healthy,
                    decision.action.label(),
                    st.monotonic_counter
                ))
            }
            "/generations" => Ok(format!(
                "phase={:?}\ncommitted_generation={}\ntrial_mode={}",
                st.phase,
                st.committed_generation,
                Self::trial_mode_display(st.trial_mode.as_deref())
            )),
            "/layers" => Ok(format!(
                "profile={}\nload_sample={}\nsecret_fingerprint={}",
                st.profile, load, st.secret_fingerprint
            )),
            "/events" => Ok(format!(
                "latest={}\ncount={}\ncapacity={}\ndropped={}\nlist={} entries",
                self.format_latest_event(),
                self.node.event_count(),
                self.node.event_capacity(),
                self.node.dropped_events(),
                self.node.event_count()
            )),
            "/proc" => Ok("loadavg\nmeminfo".to_string()),
            "/peers" => {
                let peers = self.node.peers();
                if peers.is_empty() {
                    Ok("(no peers registered)".to_string())
                } else {
                    Ok(peers
                        .iter()
                        .map(|p| {
                            Self::format_peer_summary(
                                p,
                                st.monotonic_counter,
                                policy.peer_stale_window,
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\n"))
                }
            }
            "/tmp" => {
                if self.tmp.is_empty() {
                    Ok("(empty)".to_string())
                } else {
                    Ok(self.tmp.keys().cloned().collect::<Vec<_>>().join("\n"))
                }
            }
            _ if self.entry_exists(&path) => Ok(Self::normalize_entry_alias(&path).to_string()),
            _ => Err(CommandError::new(
                1,
                format!("ls: cannot access '{path}': No such file or directory in kron"),
            )),
        }
    }

    fn cmd_cat(&self, target: Option<&str>) -> Result<String, CommandError> {
        let Some(raw) = target else {
            return Err(CommandError::new(2, "cat: missing operand"));
        };

        let resolved = self.resolve_path(Some(raw));
        if self.is_dir(&resolved) {
            return Err(CommandError::new(
                1,
                format!("cat: {resolved}: Is a directory"),
            ));
        }

        let key = Self::normalize_entry_alias(&resolved);
        let st = self.node.status();

        match key {
            "/state/node_id" => Ok(st.node_id),
            "/state/healthy" => Ok(st.healthy.to_string()),
            "/state/autonomy" => {
                let d = self.node.evaluate_autonomy(AutonomyPolicy::default());
                Ok(format!("action={:?}\nreason={}", d.action, d.reason))
            }
            "/state/monotonic_counter" => Ok(st.monotonic_counter.to_string()),
            "/generations/phase" => Ok(format!("{:?}", st.phase)),
            "/generations/committed_generation" => Ok(st.committed_generation.to_string()),
            "/generations/trial_mode" => Ok(Self::trial_mode_display(st.trial_mode.as_deref())),
            "/layers/profile" => Ok(st.profile),
            "/layers/load_sample" => Ok(self.load_display()),
            "/layers/secret_fingerprint" => Ok(st.secret_fingerprint),
            "/events/latest" => Ok(self.format_latest_event()),
            "/events/count" => Ok(self.node.event_count().to_string()),
            "/events/list" => {
                let events = self.node.events();
                if events.is_empty() {
                    Ok("(no events yet)".to_string())
                } else {
                    Ok(events
                        .iter()
                        .map(|ev| format!("seq={}: {:?}", ev.seq, ev.kind))
                        .collect::<Vec<_>>()
                        .join("\n"))
                }
            }
            "/proc/loadavg" => read_proc_text(&self.proc_root.join("loadavg")),
            "/proc/meminfo" => read_proc_text(&self.proc_root.join("meminfo")),
            _ => {
                if let Some(name) = Self::tmp_entry_name(key)
                    && let Some(content) = self.tmp.get(name)
                {
                    return Ok(content.clone());
                }
                if let Some(id) = Self::peer_entry_name(key)
                    && let Some(peer) = self.node.peer(id)
                {
                    let load = peer
                        .load_sample
                        .map(|v| v.to_string())
                        .unwrap_or_else(|| "none".to_string());
                    let staleness = peer.staleness(st.monotonic_counter);
                    return Ok(format!(
                        "peer_id={}\nhealthy={}\ncommitted_generation={}\nload_sample={}\nlast_seen_seq={}\nstaleness={}",
                        peer.peer_id,
                        peer.healthy,
                        peer.committed_generation,
                        load,
                        peer.last_seen_seq,
                        staleness
                    ));
                }
                Err(CommandError::new(
                    1,
                    format!("cat: {raw}: No such entry in kron"),
                ))
            }
        }
    }

    fn cmd_stat(&self, target: Option<&str>) -> Result<String, CommandError> {
        let resolved = self.resolve_path(target);
        let path = Self::normalize_entry_alias(&resolved);

        let info = match path {
            "/" => "path=/ kind=directory domain=root rollback=n/a".to_string(),
            "/state" => {
                "path=/state kind=directory domain=node_state rollback=monotonic_preserved"
                    .to_string()
            }
            "/state/node_id" => {
                "path=/state/node_id kind=entry dir=/state layer=immutable writable=false rollback=preserved"
                    .to_string()
            }
            "/state/healthy" => {
                "path=/state/healthy kind=entry dir=/state layer=node_state writable=true rollback=preserved"
                    .to_string()
            }
            "/state/autonomy" => {
                "path=/state/autonomy kind=entry dir=/state layer=autonomy writable=false rollback=evaluated_on_demand"
                    .to_string()
            }
            "/state/monotonic_counter" => {
                "path=/state/monotonic_counter kind=entry dir=/state layer=irreversible writable=false rollback=advance_only"
                    .to_string()
            }
            "/generations" => {
                "path=/generations kind=directory domain=generation_lifecycle rollback=revert_trial"
                    .to_string()
            }
            "/generations/phase" => {
                "path=/generations/phase kind=entry dir=/generations layer=generation_lifecycle writable=false rollback=revert_to_stable"
                    .to_string()
            }
            "/generations/committed_generation" => {
                "path=/generations/committed_generation kind=entry dir=/generations layer=generation_lifecycle writable=false rollback=preserved"
                    .to_string()
            }
            "/generations/trial_mode" => {
                "path=/generations/trial_mode kind=entry dir=/generations layer=generation_bound writable=false rollback=revert_to_committed"
                    .to_string()
            }
            "/layers" => {
                "path=/layers kind=directory domain=three_layer_boundary generation=revert metabolic=flush irreversible=immutable"
                    .to_string()
            }
            "/layers/profile" => {
                "path=/layers/profile kind=entry dir=/layers layer=generation_bound writable=false rollback=revert_to_committed"
                    .to_string()
            }
            "/layers/load_sample" => {
                "path=/layers/load_sample kind=entry dir=/layers layer=metabolic writable=true rollback=flush"
                    .to_string()
            }
            "/layers/secret_fingerprint" => {
                "path=/layers/secret_fingerprint kind=entry dir=/layers layer=irreversible writable=false rollback=immutable"
                    .to_string()
            }
            "/events" => format!(
                "path=/events kind=directory domain=event_log count={} capacity={} dropped={} writable=false rollback=monotonic_append",
                self.node.event_count(),
                self.node.event_capacity(),
                self.node.dropped_events()
            ),
            "/events/latest" | "/events/count" | "/events/list" => format!(
                "path={path} kind=entry dir=/events layer=event_log writable=false rollback=monotonic_append"
            ),
            "/proc" => {
                "path=/proc kind=directory domain=linux_proc writable=false rollback=external_source"
                    .to_string()
            }
            "/proc/loadavg" | "/proc/meminfo" => format!(
                "path={path} kind=entry dir=/proc layer=linux_proc writable=false rollback=external_source"
            ),
            "/peers" => {
                let policy = AutonomyPolicy::default();
                let stale = self.node.stale_peers(policy.peer_stale_window).len();
                format!(
                    "path=/peers kind=directory domain=peer_cluster count={} stale={} writable=false rollback=external_observation",
                    self.node.peer_count(),
                    stale
                )
            }
            "/tmp" => format!(
                "path=/tmp kind=directory domain=scratch_tmp entries={} writable=true rollback=session_volatile",
                self.tmp.len()
            ),
            _ => {
                if let Some(name) = Self::tmp_entry_name(path)
                    && let Some(content) = self.tmp.get(name)
                {
                    format!(
                        "path={path} kind=entry dir=/tmp layer=scratch_tmp writable=true removable=true bytes={} rollback=session_volatile",
                        content.len()
                    )
                } else if let Some(id) = Self::peer_entry_name(path)
                    && let Some(peer) = self.node.peer(id)
                {
                    let policy = AutonomyPolicy::default();
                    let seq = self.node.status().monotonic_counter;
                    format!(
                        "path={path} kind=entry dir=/peers layer=peer_observation writable=false last_seen_seq={} stale={} rollback=external_observation",
                        peer.last_seen_seq,
                        peer.is_stale(seq, policy.peer_stale_window)
                    )
                } else {
                    return Err(CommandError::new(
                        1,
                        format!("stat: cannot stat '{resolved}': No such path in kron"),
                    ));
                }
            }
        };

        Ok(info)
    }

    fn cmd_tree(&self, target: Option<&str>) -> Result<String, CommandError> {
        let resolved = self.resolve_path(target);
        let path = Self::normalize_entry_alias(&resolved);

        if !self.path_exists(path) {
            return Err(CommandError::new(
                1,
                format!("tree: '{resolved}': No such file or directory in kron"),
            ));
        }

        let mut lines = Vec::new();
        lines.push(path.to_string());
        if self.is_dir(path) {
            self.render_tree_children(path, "", &mut lines);
        }
        Ok(lines.join("\n"))
    }

    fn render_tree_children(&self, dir: &str, prefix: &str, lines: &mut Vec<String>) {
        let Some(children) = self.dir_children(dir) else {
            return;
        };
        let len = children.len();
        for (idx, (name, is_subdir)) in children.into_iter().enumerate() {
            let is_last = idx + 1 == len;
            let branch = if is_last { "└── " } else { "├── " };
            let label = if is_subdir {
                format!("{name}/")
            } else {
                name.clone()
            };
            lines.push(format!("{prefix}{branch}{label}"));

            if is_subdir {
                let next_prefix = if is_last {
                    format!("{prefix}    ")
                } else {
                    format!("{prefix}│   ")
                };
                let child_abs = Self::child_path(dir, &name);
                self.render_tree_children(&child_abs, &next_prefix, lines);
            }
        }
    }

    fn cmd_find(&self, target: Option<&str>) -> Result<String, CommandError> {
        let resolved = self.resolve_path(target);
        let path = Self::normalize_entry_alias(&resolved);

        if !self.path_exists(path) {
            return Err(CommandError::new(
                1,
                format!("find: '{resolved}': No such file or directory in kron"),
            ));
        }

        let mut out = Vec::new();
        self.collect_find_paths(path, &mut out);
        Ok(out.join("\n"))
    }

    fn collect_find_paths(&self, path: &str, out: &mut Vec<String>) {
        out.push(path.to_string());
        if let Some(children) = self.dir_children(path) {
            for (name, _) in children {
                let child = Self::child_path(path, &name);
                self.collect_find_paths(&child, out);
            }
        }
    }

    fn cmd_touch(&mut self, target: Option<&str>) -> Result<String, CommandError> {
        let Some(raw) = target else {
            return Err(CommandError::new(2, "usage: touch <target>"));
        };
        let path = self.resolve_path(Some(raw));
        if self.is_dir(&path) {
            return Err(CommandError::new(
                1,
                format!("touch: cannot touch '{path}': Is a directory"),
            ));
        }
        let Some(name) = Self::tmp_entry_name(&path) else {
            return Err(CommandError::new(
                1,
                format!(
                    "touch: cannot touch '{path}': only entries directly under /tmp can be created"
                ),
            ));
        };
        let created = !self.tmp.contains_key(name);
        self.tmp.entry(name.to_string()).or_default();
        if created {
            Ok(format!("created {path}"))
        } else {
            Ok(format!("updated {path}"))
        }
    }

    fn cmd_write(&mut self, args: &[&str]) -> Result<String, CommandError> {
        if args.len() < 2 {
            return Err(CommandError::new(2, "usage: write <target> <value...>"));
        }
        let raw_target = args[0];
        let value = args[1..].join(" ");
        let resolved = self.resolve_path(Some(raw_target));

        if self.is_dir(&resolved) {
            return Err(CommandError::new(
                1,
                format!("write: '{resolved}': Is a directory"),
            ));
        }

        let path = Self::normalize_entry_alias(&resolved).to_string();
        match path.as_str() {
            "/state/healthy" => match value.as_str() {
                "true" => {
                    self.node.set_healthy(true);
                    Ok("healthy=true".to_string())
                }
                "false" => {
                    self.node.set_healthy(false);
                    Ok("healthy=false".to_string())
                }
                _ => Err(CommandError::new(
                    2,
                    format!("write: /state/healthy expects 'true' or 'false' (got '{value}')"),
                )),
            },
            "/layers/load_sample" => {
                let sample = value.parse::<u32>().map_err(|_| {
                    CommandError::new(
                        2,
                        format!("write: /layers/load_sample expects u32 (got '{value}')"),
                    )
                })?;
                self.node.record_load(sample);
                Ok(format!("load_sample={sample}"))
            }
            _ => {
                if let Some(name) = Self::tmp_entry_name(&path) {
                    let bytes = value.len();
                    self.tmp.insert(name.to_string(), value);
                    Ok(format!("wrote {path} ({bytes} bytes)"))
                } else if self.entry_exists(&path) {
                    Err(CommandError::new(
                        1,
                        format!("write: '{path}' is read-only"),
                    ))
                } else {
                    Err(CommandError::new(
                        1,
                        format!("write: cannot write '{path}': No such writable entry in kron"),
                    ))
                }
            }
        }
    }

    fn cmd_rm(&mut self, target: Option<&str>) -> Result<String, CommandError> {
        let Some(raw) = target else {
            return Err(CommandError::new(2, "usage: rm <target>"));
        };
        let path = self.resolve_path(Some(raw));
        if self.is_dir(&path) {
            return Err(CommandError::new(
                1,
                format!("rm: cannot remove '{path}': Is a directory"),
            ));
        }
        let Some(name) = Self::tmp_entry_name(&path) else {
            return Err(CommandError::new(
                1,
                format!("rm: cannot remove '{path}': protected or read-only path"),
            ));
        };
        if self.tmp.remove(name).is_some() {
            Ok(format!("removed {path}"))
        } else {
            Err(CommandError::new(
                1,
                format!("rm: cannot remove '{path}': No such entry in /tmp"),
            ))
        }
    }

    fn cmd_reset(&mut self, target: Option<&str>) -> Result<String, CommandError> {
        let Some(raw) = target else {
            let prev_load = self.node.flush_load();
            let cleared_tmp = self.tmp.len();
            self.tmp.clear();
            return Ok(format!(
                "reset load_sample (was {:?}) and /tmp ({cleared_tmp} entries)",
                prev_load
            ));
        };

        let resolved = self.resolve_path(Some(raw));
        let normalized = Self::normalize_entry_alias(&resolved);

        match (raw, normalized) {
            ("all", _) | ("/", "/") => {
                let prev_load = self.node.flush_load();
                let cleared_tmp = self.tmp.len();
                self.tmp.clear();
                Ok(format!(
                    "reset load_sample (was {:?}) and /tmp ({cleared_tmp} entries)",
                    prev_load
                ))
            }
            ("load_sample", _) | ("metabolic", _) | (_, "/layers/load_sample") => {
                let prev = self.node.flush_load();
                Ok(format!("reset /layers/load_sample (was {prev:?})"))
            }
            ("tmp", _) | (_, "/tmp") => {
                let count = self.tmp.len();
                self.tmp.clear();
                Ok(format!("reset /tmp (cleared {count} entries)"))
            }
            _ => {
                if let Some(name) = Self::tmp_entry_name(normalized) {
                    if let Some(entry) = self.tmp.get_mut(name) {
                        entry.clear();
                        Ok(format!("reset {normalized} (emptied)"))
                    } else {
                        Err(CommandError::new(
                            1,
                            format!("reset: '{normalized}': No such entry in /tmp"),
                        ))
                    }
                } else {
                    Err(CommandError::new(
                        1,
                        format!(
                            "reset: cannot reset '{raw}' (supported: [all|load_sample|/tmp|/tmp/<name>])"
                        ),
                    ))
                }
            }
        }
    }

    fn write_history(&self, out: &mut dyn Write) -> io::Result<()> {
        if self.history.is_empty() {
            return writeln!(out, "(no history yet)");
        }
        for (idx, entry) in self.history.iter().enumerate() {
            writeln!(out, "{}: {}", idx + 1, entry)?;
        }
        Ok(())
    }

    fn write_status(&self, out: &mut dyn Write) -> io::Result<()> {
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

    fn write_events(&mut self, query: EventsQuery, out: &mut dyn Write) -> io::Result<()> {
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

    fn execute_line_with_io(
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
            Err(err) => {
                let _ = writeln!(err_out, "{}", err.message);
                (true, err.code)
            }
        }
    }

    fn dispatch(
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct EventsQuery {
    drain: bool,
    kind: Option<EventKindFilter>,
    limit: Option<usize>,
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

fn parse_events_args(args: &[&str]) -> Result<EventsQuery, CommandError> {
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

fn help_text() -> &'static str {
    concat!(
        "navigation: pwd, ls [path], cd [path], cat <target>, stat [path], tree [path], find [path]\n",
        "files/util: touch <target>, write <target> <value...>, rm <target>, reset [target], echo <text...>, clear, history, help, exit|quit\n",
        "node/gen  : status, tick [n], health [true|false], load <u32>, sample-load, sample-mem, trial [mode], commit, rollback, events [drain | [n] [--kind <kind>]]\n",
        "cluster   : peers [stale [window]], peer-update <id> <true|false> [gen] [load|none], peer-remove <id>, autonomy [eval|step] [--overload <u32>] [--stale-window <u64>] [--offload <u32>]\n",
        "keys (TTY): Up/Down history, Left/Right/Home/End/Backspace/Delete edit, Ctrl+C cancel, Ctrl+D eof, Ctrl+L clear"
    )
}

fn read_proc_text(path: &Path) -> Result<String, CommandError> {
    let raw = std::fs::read_to_string(path)
        .map_err(|err| CommandError::new(1, format!("failed to read {}: {err}", path.display())))?;
    Ok(raw.trim_end().to_string())
}

struct LoadSampleInfo {
    raw_1m: f64,
    sample: u32,
}

fn read_linux_load_sample(path: &Path) -> Result<LoadSampleInfo, String> {
    let raw = std::fs::read_to_string(path)
        .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
    let first = raw
        .split_whitespace()
        .next()
        .ok_or_else(|| format!("empty {}", path.display()))?;
    let load_1m: f64 = first
        .parse()
        .map_err(|err| format!("invalid loadavg value '{first}': {err}"))?;

    if !load_1m.is_finite() || load_1m < 0.0 {
        return Err(format!("unexpected loadavg value: {load_1m}"));
    }

    let scaled = (load_1m * 100.0).round();
    let sample = if scaled >= u32::MAX as f64 {
        u32::MAX
    } else {
        scaled as u32
    };
    Ok(LoadSampleInfo {
        raw_1m: load_1m,
        sample,
    })
}

struct MemSampleInfo {
    total_kib: u64,
    used_kib: u64,
    pct: u32,
}

fn read_linux_mem_usage_pct(path: &Path) -> Result<MemSampleInfo, String> {
    let raw = std::fs::read_to_string(path)
        .map_err(|err| format!("failed to read {}: {err}", path.display()))?;

    let mut mem_total_kib: Option<u64> = None;
    let mut mem_available_kib: Option<u64> = None;

    for line in raw.lines() {
        let mut parts = line.split_whitespace();
        let Some(key) = parts.next() else {
            continue;
        };

        match key {
            "MemTotal:" => {
                let val_str = parts
                    .next()
                    .ok_or_else(|| "missing value for MemTotal in /proc/meminfo".to_string())?;
                mem_total_kib = Some(
                    val_str
                        .parse::<u64>()
                        .map_err(|err| format!("invalid MemTotal '{val_str}': {err}"))?,
                );
            }
            "MemAvailable:" => {
                let val_str = parts
                    .next()
                    .ok_or_else(|| "missing value for MemAvailable in /proc/meminfo".to_string())?;
                mem_available_kib = Some(
                    val_str
                        .parse::<u64>()
                        .map_err(|err| format!("invalid MemAvailable '{val_str}': {err}"))?,
                );
            }
            _ => {}
        }

        if mem_total_kib.is_some() && mem_available_kib.is_some() {
            break;
        }
    }

    let total = mem_total_kib.ok_or_else(|| "MemTotal not found in /proc/meminfo".to_string())?;
    let available =
        mem_available_kib.ok_or_else(|| "MemAvailable not found in /proc/meminfo".to_string())?;

    if total == 0 {
        return Err("MemTotal is zero in /proc/meminfo".to_string());
    }

    let used = total.saturating_sub(available);
    let pct = (((used as u128 * 100) + (total as u128 / 2)) / (total as u128)).min(100) as u32;
    Ok(MemSampleInfo {
        total_kib: total,
        used_kib: used,
        pct,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum KeyEvent {
    Char(char),
    Enter,
    Backspace,
    Delete,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    CtrlC,
    CtrlD,
    CtrlL,
    Unknown,
}

#[derive(Debug, Default)]
struct LineBuffer {
    chars: Vec<char>,
    cursor: usize,
    history_idx: Option<usize>,
    draft: Vec<char>,
}

impl LineBuffer {
    fn new() -> Self {
        Self::default()
    }

    fn is_empty(&self) -> bool {
        self.chars.is_empty()
    }

    fn as_string(&self) -> String {
        self.chars.iter().collect()
    }

    fn before_cursor_string(&self) -> String {
        self.chars[..self.cursor].iter().collect()
    }

    fn insert_char(&mut self, ch: char) {
        self.chars.insert(self.cursor, ch);
        self.cursor += 1;
    }

    fn backspace(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        self.cursor -= 1;
        self.chars.remove(self.cursor);
        true
    }

    fn delete(&mut self) -> bool {
        if self.cursor >= self.chars.len() {
            return false;
        }
        self.chars.remove(self.cursor);
        true
    }

    fn move_left(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        self.cursor -= 1;
        true
    }

    fn move_right(&mut self) -> bool {
        if self.cursor >= self.chars.len() {
            return false;
        }
        self.cursor += 1;
        true
    }

    fn move_home(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        self.cursor = 0;
        true
    }

    fn move_end(&mut self) -> bool {
        if self.cursor == self.chars.len() {
            return false;
        }
        self.cursor = self.chars.len();
        true
    }

    fn history_up(&mut self, history: &[String]) -> bool {
        if history.is_empty() {
            return false;
        }
        let next_idx = match self.history_idx {
            None => {
                self.draft = self.chars.clone();
                history.len() - 1
            }
            Some(0) => return false,
            Some(idx) => idx - 1,
        };
        self.history_idx = Some(next_idx);
        self.chars = history[next_idx].chars().collect();
        self.cursor = self.chars.len();
        true
    }

    fn history_down(&mut self, history: &[String]) -> bool {
        let Some(curr) = self.history_idx else {
            return false;
        };
        if curr + 1 < history.len() {
            let next_idx = curr + 1;
            self.history_idx = Some(next_idx);
            self.chars = history[next_idx].chars().collect();
        } else {
            self.history_idx = None;
            self.chars = std::mem::take(&mut self.draft);
        }
        self.cursor = self.chars.len();
        true
    }
}

enum ReadLineOutcome {
    Line(String),
    Interrupted,
    Eof,
}

fn decode_csi_sequence(params: &[u8], final_byte: u8) -> KeyEvent {
    match final_byte {
        b'A' => KeyEvent::Up,
        b'B' => KeyEvent::Down,
        b'C' => KeyEvent::Right,
        b'D' => KeyEvent::Left,
        b'H' => KeyEvent::Home,
        b'F' => KeyEvent::End,
        b'~' => match params {
            b"1" | b"7" => KeyEvent::Home,
            b"3" => KeyEvent::Delete,
            b"4" | b"8" => KeyEvent::End,
            _ => KeyEvent::Unknown,
        },
        _ => KeyEvent::Unknown,
    }
}

fn read_single_byte(reader: &mut impl Read) -> io::Result<Option<u8>> {
    let mut byte = [0u8; 1];
    loop {
        match reader.read(&mut byte) {
            Ok(0) => return Ok(None),
            Ok(_) => return Ok(Some(byte[0])),
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(err),
        }
    }
}

fn read_key_event(reader: &mut impl Read) -> io::Result<Option<KeyEvent>> {
    let Some(b) = read_single_byte(reader)? else {
        return Ok(None);
    };

    let ev = match b {
        0x01 => KeyEvent::Home,
        0x03 => KeyEvent::CtrlC,
        0x04 => KeyEvent::CtrlD,
        0x05 => KeyEvent::End,
        0x0C => KeyEvent::CtrlL,
        b'\r' | b'\n' => KeyEvent::Enter,
        0x7F | 0x08 => KeyEvent::Backspace,
        0x1B => {
            let Some(next) = read_single_byte(reader)? else {
                return Ok(None);
            };
            match next {
                b'[' => {
                    let mut params = Vec::new();
                    loop {
                        let Some(c) = read_single_byte(reader)? else {
                            return Ok(None);
                        };
                        if (0x30..=0x3F).contains(&c) {
                            if params.len() < 16 {
                                params.push(c);
                            }
                        } else if (0x20..=0x2F).contains(&c) {
                            // Intermediate CSI bytes; keep scanning for final byte.
                        } else {
                            break decode_csi_sequence(&params, c);
                        }
                    }
                }
                b'O' => {
                    let Some(c) = read_single_byte(reader)? else {
                        return Ok(None);
                    };
                    match c {
                        b'A' => KeyEvent::Up,
                        b'B' => KeyEvent::Down,
                        b'C' => KeyEvent::Right,
                        b'D' => KeyEvent::Left,
                        b'H' => KeyEvent::Home,
                        b'F' => KeyEvent::End,
                        _ => KeyEvent::Unknown,
                    }
                }
                _ => KeyEvent::Unknown,
            }
        }
        0x20..=0x7E => KeyEvent::Char(b as char),
        0x80..=0xFF => {
            let width = if (b & 0xE0) == 0xC0 {
                2
            } else if (b & 0xF0) == 0xE0 {
                3
            } else if (b & 0xF8) == 0xF0 {
                4
            } else {
                return Ok(Some(KeyEvent::Unknown));
            };
            let mut utf8 = [0u8; 4];
            utf8[0] = b;
            for slot in &mut utf8[1..width] {
                let Some(cont) = read_single_byte(reader)? else {
                    return Ok(None);
                };
                *slot = cont;
            }
            match std::str::from_utf8(&utf8[..width]) {
                Ok(s) => s
                    .chars()
                    .next()
                    .map(KeyEvent::Char)
                    .unwrap_or(KeyEvent::Unknown),
                Err(_) => KeyEvent::Unknown,
            }
        }
        _ => KeyEvent::Unknown,
    };

    Ok(Some(ev))
}

fn redraw_line(out: &mut impl Write, prompt: &str, buf: &LineBuffer) -> io::Result<()> {
    let full = buf.as_string();
    write!(out, "\r{prompt}{full}\x1B[K")?;
    if buf.cursor < buf.chars.len() {
        let prefix = buf.before_cursor_string();
        write!(out, "\r{prompt}{prefix}")?;
    }
    out.flush()
}

#[cfg(target_os = "linux")]
mod raw_term {
    use std::io;
    use std::os::fd::AsRawFd;

    const TCSANOW: i32 = 0;
    const ISIG: u32 = 0o000_001;
    const ICANON: u32 = 0o000_002;
    const ECHO: u32 = 0o000_010;
    const IEXTEN: u32 = 0o100_000;
    const ICRNL: u32 = 0o000_400;
    const IXON: u32 = 0o002_000;
    const VTIME: usize = 5;
    const VMIN: usize = 6;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Termios {
        c_iflag: u32,
        c_oflag: u32,
        c_cflag: u32,
        c_lflag: u32,
        c_line: u8,
        c_cc: [u8; 32],
        c_ispeed: u32,
        c_ospeed: u32,
    }

    impl Termios {
        fn zeroed() -> Self {
            Self {
                c_iflag: 0,
                c_oflag: 0,
                c_cflag: 0,
                c_lflag: 0,
                c_line: 0,
                c_cc: [0; 32],
                c_ispeed: 0,
                c_ospeed: 0,
            }
        }
    }

    unsafe extern "C" {
        fn tcgetattr(fd: i32, termios_p: *mut Termios) -> i32;
        fn tcsetattr(fd: i32, optional_actions: i32, termios_p: *const Termios) -> i32;
    }

    pub struct RawModeGuard {
        fd: i32,
        original: Termios,
    }

    impl RawModeGuard {
        pub fn enter(stdin: &io::Stdin) -> io::Result<Self> {
            let fd = stdin.as_raw_fd();
            let mut original = Termios::zeroed();
            // SAFETY: `original` points to valid initialized `Termios` memory matching Linux ABI.
            let rc = unsafe { tcgetattr(fd, &mut original) };
            if rc != 0 {
                return Err(io::Error::last_os_error());
            }

            let mut raw = original;
            raw.c_iflag &= !(ICRNL | IXON);
            raw.c_lflag &= !(ICANON | ECHO | ISIG | IEXTEN);
            raw.c_cc[VMIN] = 1;
            raw.c_cc[VTIME] = 0;

            // SAFETY: `raw` is a valid `Termios` derived from `tcgetattr`.
            let rc = unsafe { tcsetattr(fd, TCSANOW, &raw) };
            if rc != 0 {
                return Err(io::Error::last_os_error());
            }

            Ok(Self { fd, original })
        }
    }

    impl Drop for RawModeGuard {
        fn drop(&mut self) {
            // SAFETY: Restores the original `Termios` captured on `RawModeGuard::enter`.
            unsafe {
                tcsetattr(self.fd, TCSANOW, &self.original);
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn read_interactive_line(
    stdin: &io::Stdin,
    stdout: &mut io::Stdout,
    prompt: &str,
    history: &[String],
) -> io::Result<ReadLineOutcome> {
    let Ok(_guard) = raw_term::RawModeGuard::enter(stdin) else {
        return read_fallback_line(stdin, stdout, prompt);
    };

    let mut lock = stdin.lock();
    let mut out = stdout.lock();
    write!(out, "{prompt}")?;
    out.flush()?;

    let mut buf = LineBuffer::new();

    loop {
        let Some(key) = read_key_event(&mut lock)? else {
            writeln!(out)?;
            out.flush()?;
            return Ok(ReadLineOutcome::Eof);
        };

        match key {
            KeyEvent::Char(ch) => {
                buf.insert_char(ch);
                redraw_line(&mut out, prompt, &buf)?;
            }
            KeyEvent::Backspace => {
                if buf.backspace() {
                    redraw_line(&mut out, prompt, &buf)?;
                }
            }
            KeyEvent::Delete => {
                if buf.delete() {
                    redraw_line(&mut out, prompt, &buf)?;
                }
            }
            KeyEvent::Left => {
                if buf.move_left() {
                    redraw_line(&mut out, prompt, &buf)?;
                }
            }
            KeyEvent::Right => {
                if buf.move_right() {
                    redraw_line(&mut out, prompt, &buf)?;
                }
            }
            KeyEvent::Home => {
                if buf.move_home() {
                    redraw_line(&mut out, prompt, &buf)?;
                }
            }
            KeyEvent::End => {
                if buf.move_end() {
                    redraw_line(&mut out, prompt, &buf)?;
                }
            }
            KeyEvent::Up => {
                if buf.history_up(history) {
                    redraw_line(&mut out, prompt, &buf)?;
                }
            }
            KeyEvent::Down => {
                if buf.history_down(history) {
                    redraw_line(&mut out, prompt, &buf)?;
                }
            }
            KeyEvent::CtrlL => {
                write!(out, "\x1B[2J\x1B[H")?;
                redraw_line(&mut out, prompt, &buf)?;
            }
            KeyEvent::CtrlC => {
                writeln!(out, "^C")?;
                out.flush()?;
                return Ok(ReadLineOutcome::Interrupted);
            }
            KeyEvent::CtrlD => {
                if buf.is_empty() {
                    writeln!(out)?;
                    out.flush()?;
                    return Ok(ReadLineOutcome::Eof);
                }
            }
            KeyEvent::Enter => {
                writeln!(out)?;
                out.flush()?;
                return Ok(ReadLineOutcome::Line(buf.as_string()));
            }
            KeyEvent::Unknown => {}
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn read_interactive_line(
    stdin: &io::Stdin,
    stdout: &mut io::Stdout,
    prompt: &str,
    _history: &[String],
) -> io::Result<ReadLineOutcome> {
    read_fallback_line(stdin, stdout, prompt)
}

fn read_fallback_line(
    stdin: &io::Stdin,
    stdout: &mut io::Stdout,
    prompt: &str,
) -> io::Result<ReadLineOutcome> {
    {
        let mut out = stdout.lock();
        write!(out, "{prompt}")?;
        out.flush()?;
    }

    let mut line = String::new();
    match stdin.lock().read_line(&mut line)? {
        0 => Ok(ReadLineOutcome::Eof),
        _ => Ok(ReadLineOutcome::Line(line)),
    }
}

fn main() {
    let mut shell = ShellState::new();
    let args: Vec<String> = env::args().skip(1).collect();

    if !args.is_empty() {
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
        assert_eq!(shell.resolve_path(Some("state")), "/state");
        assert_eq!(
            shell.resolve_path(Some("/layers/./load_sample")),
            "/layers/load_sample"
        );
        assert_eq!(shell.resolve_path(Some("..")), "/");

        let (_, code, _, _) = run(&mut shell, "cd state");
        assert_eq!(code, 0);
        assert_eq!(shell.cwd, "/state");
        assert_eq!(shell.resolve_path(Some("healthy")), "/state/healthy");
        assert_eq!(
            shell.resolve_path(Some("../events/latest")),
            "/events/latest"
        );
        assert_eq!(shell.resolve_path(Some("../../tmp/note")), "/tmp/note");
    }

    #[test]
    fn navigation_ls_cd_cat_stat_tree_find_and_errors() {
        let mut shell = ShellState::new();

        let (_, code, out, err) = run(&mut shell, "ls");
        assert_eq!(code, 0);
        assert!(err.is_empty());
        assert!(out.contains("state/"));
        assert!(out.contains("generations/"));
        assert!(out.contains("layers/"));
        assert!(out.contains("events/"));
        assert!(out.contains("proc/"));
        assert!(out.contains("tmp/"));

        let (_, code, _, err) = run(&mut shell, "ls /missing");
        assert_eq!(code, 1);
        assert!(err.contains("No such file or directory"));

        let (_, code, _, err) = run(&mut shell, "cd /nope");
        assert_eq!(code, 1);
        assert!(err.contains("no such directory"));
        assert_eq!(shell.cwd, "/");

        let (_, code, _, err) = run(&mut shell, "cd /state/healthy");
        assert_eq!(code, 1);
        assert!(err.contains("not a directory"));

        let (_, code, _, _) = run(&mut shell, "cd /state");
        assert_eq!(code, 0);
        let (_, code, out, _) = run(&mut shell, "cat healthy");
        assert_eq!(code, 0);
        assert_eq!(out.trim(), "true");

        let (_, code, out, _) = run(&mut shell, "stat /layers/load_sample");
        assert_eq!(code, 0);
        assert!(out.contains("layer=metabolic"));
        assert!(out.contains("rollback=flush"));

        let (_, code, out, _) = run(&mut shell, "tree /state");
        assert_eq!(code, 0);
        assert!(out.contains("├── node_id"));
        assert!(out.contains("└── monotonic_counter"));

        let (_, code, out, _) = run(&mut shell, "find /generations");
        assert_eq!(code, 0);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(
            lines,
            vec![
                "/generations",
                "/generations/phase",
                "/generations/committed_generation",
                "/generations/trial_mode",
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

        let (_, code, _, err) = run(&mut shell, "write /state/monotonic_counter 999");
        assert_eq!(code, 1);
        assert!(err.contains("read-only"));

        let (_, code, _, err) = run(&mut shell, "rm /state/healthy");
        assert_eq!(code, 1);
        assert!(err.contains("protected or read-only"));

        let (_, code, _, _) = run(&mut shell, "rm /tmp/note");
        assert_eq!(code, 0);
        let (_, code, _, err) = run(&mut shell, "cat /tmp/note");
        assert_eq!(code, 1);
        assert!(err.contains("No such entry"));

        let (_, code, _, _) = run(&mut shell, "write /layers/load_sample 88");
        assert_eq!(code, 0);
        let (_, code, _, _) = run(&mut shell, "write /tmp/a 1");
        assert_eq!(code, 0);

        let (_, code, _, _) = run(&mut shell, "reset load_sample");
        assert_eq!(code, 0);
        let (_, code, out, _) = run(&mut shell, "cat /layers/load_sample");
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

        let (_, code, out, _) = run(&mut shell, "cat /events/count");
        assert_eq!(code, 0);
        assert_eq!(out.trim(), "5");

        let (_, code, out, _) = run(&mut shell, "events drain");
        assert_eq!(code, 0);
        assert!(out.contains("TrialCommitted"));
        let (_, code, out, _) = run(&mut shell, "cat /events/count");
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
        let history = vec!["pwd".to_string(), "cd /state".to_string(), "ls".to_string()];
        let mut buf = LineBuffer::new();
        for ch in "st".chars() {
            buf.insert_char(ch);
        }

        assert!(buf.history_up(&history));
        assert_eq!(buf.as_string(), "ls");

        assert!(buf.history_up(&history));
        assert_eq!(buf.as_string(), "cd /state");

        assert!(buf.history_up(&history));
        assert_eq!(buf.as_string(), "pwd");

        // At oldest entry: further Up does nothing
        assert!(!buf.history_up(&history));
        assert_eq!(buf.as_string(), "pwd");

        assert!(buf.history_down(&history));
        assert_eq!(buf.as_string(), "cd /state");

        assert!(buf.history_down(&history));
        assert_eq!(buf.as_string(), "ls");

        // Past newest entry: restores draft
        assert!(buf.history_down(&history));
        assert_eq!(buf.as_string(), "st");

        // Further Down does nothing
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

        let (_, code, out, _) = run(&mut shell, "ls /events");
        assert_eq!(code, 0);
        assert!(out.contains("count=7"));
        assert!(out.contains("capacity=256"));
        assert!(out.contains("dropped=0"));

        let (_, code, out, _) = run(&mut shell, "stat /events");
        assert_eq!(code, 0);
        assert!(out.contains("count=7"));
        assert!(out.contains("dropped=0"));

        // Error cases
        let (_, code, _, err) = run(&mut shell, "events --kind");
        assert_eq!(code, 2);
        assert!(err.contains("requires a kind value"));

        let (_, code, _, err) = run(&mut shell, "events --kind bogus");
        assert_eq!(code, 2);
        assert!(err.contains("unknown kind"));

        let (_, code, _, err) = run(&mut shell, "events drain --kind load");
        assert_eq!(code, 2);
        assert!(err.contains("cannot be combined"));

        let (_, code, _, err) = run(&mut shell, "events unknown_flag");
        assert_eq!(code, 2);
        assert!(err.contains("usage: events"));
    }

    #[test]
    fn proc_sampling_handles_boundaries_and_invalid_inputs() {
        let dir = unique_temp_dir("kron-proc-edge");
        let mut shell = ShellState::with_proc_root(&dir);

        // Missing files fail cleanly
        let (_, code, _, err) = run(&mut shell, "sample-load");
        assert_eq!(code, 1);
        assert!(err.contains("sample-load error"));

        let (_, code, _, err) = run(&mut shell, "sample-mem");
        assert_eq!(code, 1);
        assert!(err.contains("sample-mem error"));

        // Boundary 0% and 100% memory usage + clamping when MemAvailable > MemTotal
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

        // Zero MemTotal / missing value / missing field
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

        // Loadavg boundary: 0.00, huge value clamped to u32::MAX, negative, NaN, empty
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

        // Empty peers
        let (_, code, out, _) = run(&mut shell, "peers");
        assert_eq!(code, 0);
        assert_eq!(out.trim(), "(no peers registered)");

        // Register peers
        let (_, code, out, _) = run(&mut shell, "peer-update peer-a true 1 20");
        assert_eq!(code, 0);
        assert!(out.contains("peer-a healthy=true gen=1 load=20"));

        let (_, code, out, _) = run(&mut shell, "ls /peers");
        assert_eq!(code, 0);
        assert!(out.contains("peer-a"));

        let (_, code, _, _) = run(&mut shell, "cd /peers");
        assert_eq!(code, 0);
        let (_, code, out, _) = run(&mut shell, "cat peer-a");
        assert_eq!(code, 0);
        assert!(out.contains("committed_generation=1"));
        assert!(out.contains("load_sample=20"));

        let (_, code, out, _) = run(&mut shell, "stat /peers/peer-a");
        assert_eq!(code, 0);
        assert!(out.contains("layer=peer_observation"));

        let (_, code, out, _) = run(&mut shell, "cat /state/autonomy");
        assert_eq!(code, 0);
        assert!(out.contains("action=Maintain"));

        // Local overload -> autonomy eval recommends offload trial, step executes it
        run(&mut shell, "load 92");
        let (_, code, out, _) = run(&mut shell, "autonomy");
        assert_eq!(code, 0);
        assert!(out.contains("action=BeginTrial(offload-peer-a)"));

        let (_, code, out, _) = run(&mut shell, "autonomy step");
        assert_eq!(code, 0);
        assert!(out.contains("phase=Trial"));
        assert!(out.contains("profile=profile-offload-peer-a"));

        // Load stabilizes -> autonomy step commits trial
        run(&mut shell, "load 25");
        let (_, code, out, _) = run(&mut shell, "autonomy step");
        assert_eq!(code, 0);
        assert!(out.contains("action=CommitTrial"));
        assert!(out.contains("phase=Stable gen=1"));

        // Stale peer check using window 0 after tick
        run(&mut shell, "tick 2");
        let (_, code, out, _) = run(&mut shell, "peers stale 0");
        assert_eq!(code, 0);
        assert!(out.contains("peer-a"));
        assert!(out.contains("stale=true"));

        // Event filter for peer & autonomy events
        let (_, code, out, _) = run(&mut shell, "events --kind autonomy");
        assert_eq!(code, 0);
        assert_eq!(out.lines().count(), 2);

        // Remove peer
        let (_, code, out, _) = run(&mut shell, "peer-remove peer-a");
        assert_eq!(code, 0);
        assert!(out.contains("removed peer peer-a"));

        // Error cases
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

        // Register mixed peers: peer-a (healthy, 35), peer-b (healthy, 10), peer-c (unhealthy, 5)
        run(&mut shell, "peer-update peer-a true 0 35");
        run(&mut shell, "peer-update peer-b true 0 10");
        run(&mut shell, "peer-update peer-c false 0 5");

        let (_, code, out, _) = run(&mut shell, "peers");
        assert_eq!(code, 0);
        assert!(out.contains(
            "summary: total=3 active=3 healthy=2 unhealthy=1 stale=0 lowest_load_healthy=peer-b"
        ));

        // Overload selects lowest-load healthy peer-b
        run(&mut shell, "load 90");
        let (_, code, out, _) = run(&mut shell, "autonomy eval");
        assert_eq!(code, 0);
        assert!(out.contains("action=BeginTrial(offload-peer-b)"));
        assert!(out.contains("spare=peer-b"));

        let (_, code, out, _) = run(&mut shell, "autonomy step");
        assert_eq!(code, 0);
        assert!(out.contains("phase=Trial"));

        // Sustained load spike during trial -> RollbackTrial
        run(&mut shell, "load 96");
        let (_, code, out, _) = run(&mut shell, "autonomy step");
        assert_eq!(code, 0);
        assert!(out.contains("action=RollbackTrial"));
        assert!(out.contains("phase=Stable gen=0 profile=profile-default"));
        let (_, code, out, _) = run(&mut shell, "cat /layers/load_sample");
        assert_eq!(code, 0);
        assert_eq!(out.trim(), "none");

        // Advance ticks so peer-b and peer-c go stale, refresh peer-a
        run(&mut shell, "tick 6");
        run(&mut shell, "peer-update peer-a true 0 25");

        let (_, code, out, _) = run(&mut shell, "peers stale");
        assert_eq!(code, 0);
        assert!(out.contains("peer-b"));
        assert!(out.contains("peer-c"));
        assert!(!out.contains("peer-a"));

        // Re-overload now offloads to peer-a, then stabilizes and commits
        run(&mut shell, "load 88");
        let (_, code, out, _) = run(&mut shell, "autonomy step");
        assert_eq!(code, 0);
        assert!(out.contains("action=BeginTrial(offload-peer-a)"));

        run(&mut shell, "load 18");
        let (_, code, out, _) = run(&mut shell, "autonomy step");
        assert_eq!(code, 0);
        assert!(out.contains("action=CommitTrial"));
        assert!(out.contains("phase=Stable gen=1 profile=profile-offload-peer-a"));

        // If all peers become stale and local node overloads -> overload-brake fallback
        run(&mut shell, "tick 6");
        run(&mut shell, "load 91");
        let (_, code, out, _) = run(&mut shell, "autonomy eval");
        assert_eq!(code, 0);
        assert!(out.contains("action=BeginTrial(overload-brake)"));
        assert!(out.contains("spare=none"));

        // Verify filtered event history consistency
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

        let (_, code, out, _) = run(&mut shell, "cat /state/autonomy");
        assert_eq!(code, 0);
        assert!(out.contains("BeginTrial"));
    }
}
