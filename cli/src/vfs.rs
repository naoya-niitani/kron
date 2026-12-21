use crate::telemetry::read_proc_text;
use crate::{CommandError, ShellState};
use kron_core::AutonomyPolicy;

pub(crate) const ROOT_DIRS: [&str; 19] = [
    "bin", "boot", "dev", "etc", "home", "lib", "lib64", "media", "mnt", "opt", "proc", "root",
    "run", "sbin", "srv", "sys", "tmp", "usr", "var",
];

impl ShellState {
    pub(crate) fn resolve_path(&self, target: Option<&str>) -> String {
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

    pub(crate) fn normalize_entry_alias(path: &str) -> &str {
        match path {
            "/var/lib/kron/layers/generation_bound.profile" => "/var/lib/kron/layers/profile",
            "/run/kron/metabolic.load_sample" => "/run/kron/load_sample",
            "/var/lib/kron/layers/irreversible.secret_fingerprint" => {
                "/var/lib/kron/layers/secret_fingerprint"
            }
            other => other,
        }
    }

    pub(crate) fn is_dir(&self, path: &str) -> bool {
        matches!(
            path,
            "/" | "/bin"
                | "/boot"
                | "/dev"
                | "/etc"
                | "/etc/kron"
                | "/home"
                | "/lib"
                | "/lib64"
                | "/media"
                | "/mnt"
                | "/opt"
                | "/proc"
                | "/root"
                | "/run"
                | "/run/kron"
                | "/run/kron/services"
                | "/sbin"
                | "/srv"
                | "/sys"
                | "/tmp"
                | "/usr"
                | "/var"
                | "/var/lib"
                | "/var/lib/kron"
                | "/var/lib/kron/generations"
                | "/var/lib/kron/layers"
                | "/var/lib/kron/peers"
                | "/var/log"
                | "/var/log/kron"
                | "/var/log/kron/events"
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
        let rest = path.strip_prefix("/var/lib/kron/peers/")?;
        if rest.is_empty() || rest.contains('/') {
            None
        } else {
            Some(rest)
        }
    }

    pub(crate) fn entry_exists(&self, path: &str) -> bool {
        let normalized = Self::normalize_entry_alias(path);
        if matches!(
            normalized,
            "/etc/kron/node_id"
                | "/etc/kron/autonomy"
                | "/run/kron/healthy"
                | "/run/kron/monotonic_counter"
                | "/run/kron/load_sample"
                | "/run/kron/autonomy"
                | "/run/kron/boot"
                | "/run/kron/ui"
                | "/var/lib/kron/generations/phase"
                | "/var/lib/kron/generations/committed"
                | "/var/lib/kron/generations/trial_mode"
                | "/var/lib/kron/layers/profile"
                | "/var/lib/kron/layers/secret_fingerprint"
                | "/var/log/kron/events/latest"
                | "/var/log/kron/events/count"
                | "/var/log/kron/events/list"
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
            "/" => ROOT_DIRS.iter().map(|d| ((*d).to_string(), true)).collect(),
            "/etc" => vec![("kron".to_string(), true)],
            "/etc/kron" => vec![
                ("node_id".to_string(), false),
                ("autonomy".to_string(), false),
            ],
            "/run" => vec![("kron".to_string(), true)],
            "/run/kron" => vec![
                ("healthy".to_string(), false),
                ("monotonic_counter".to_string(), false),
                ("load_sample".to_string(), false),
                ("autonomy".to_string(), false),
                ("boot".to_string(), false),
                ("services".to_string(), true),
                ("ui".to_string(), false),
            ],
            "/run/kron/services" => vec![
                ("kron-core".to_string(), false),
                ("telemetry".to_string(), false),
                ("autonomy".to_string(), false),
                ("ui".to_string(), false),
            ],
            "/var" => vec![("lib".to_string(), true), ("log".to_string(), true)],
            "/var/lib" => vec![("kron".to_string(), true)],
            "/var/lib/kron" => vec![
                ("generations".to_string(), true),
                ("layers".to_string(), true),
                ("peers".to_string(), true),
            ],
            "/var/lib/kron/generations" => vec![
                ("phase".to_string(), false),
                ("committed".to_string(), false),
                ("trial_mode".to_string(), false),
            ],
            "/var/lib/kron/layers" => vec![
                ("profile".to_string(), false),
                ("secret_fingerprint".to_string(), false),
            ],
            "/var/lib/kron/peers" => self
                .node
                .peers()
                .into_iter()
                .map(|p| (p.peer_id, false))
                .collect(),
            "/var/log" => vec![("kron".to_string(), true)],
            "/var/log/kron" => vec![("events".to_string(), true)],
            "/var/log/kron/events" => vec![
                ("latest".to_string(), false),
                ("count".to_string(), false),
                ("list".to_string(), false),
            ],
            "/proc" => vec![
                ("loadavg".to_string(), false),
                ("meminfo".to_string(), false),
            ],
            "/tmp" => self.tmp.keys().map(|k| (k.clone(), false)).collect(),
            "/bin" | "/boot" | "/dev" | "/home" | "/lib" | "/lib64" | "/media" | "/mnt"
            | "/opt" | "/root" | "/sbin" | "/srv" | "/sys" | "/usr" => Vec::new(),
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

    pub(crate) fn cmd_ls(&self, target: Option<&str>) -> Result<String, CommandError> {
        let path = self.resolve_path(target);
        let st = self.node.status();
        let load = self.load_display();
        let policy = AutonomyPolicy::default();

        match path.as_str() {
            "/" => Ok(ROOT_DIRS
                .iter()
                .map(|d| format!("{d}/"))
                .collect::<Vec<_>>()
                .join("  ")),
            "/etc" => Ok("kron/".to_string()),
            "/etc/kron" => Ok(format!(
                "node_id={}\nautonomy=overload={},stale_window={},offload={}",
                st.node_id,
                policy.overload_threshold,
                policy.peer_stale_window,
                policy.offload_load_threshold
            )),
            "/run" => Ok("kron/".to_string()),
            "/run/kron" => {
                let decision = self.node.evaluate_autonomy(policy);
                Ok(format!(
                    "healthy={}\nmonotonic_counter={}\nload_sample={}\nautonomy={}\nboot=Ready\nservices/\nui=cli",
                    st.healthy,
                    st.monotonic_counter,
                    load,
                    decision.action.label()
                ))
            }
            "/run/kron/services" => Ok("kron-core\ntelemetry\nautonomy\nui".to_string()),
            "/var" => Ok("lib/  log/".to_string()),
            "/var/lib" => Ok("kron/".to_string()),
            "/var/lib/kron" => Ok("generations/  layers/  peers/".to_string()),
            "/var/lib/kron/generations" => Ok(format!(
                "phase={:?}\ncommitted={}\ntrial_mode={}",
                st.phase,
                st.committed_generation,
                Self::trial_mode_display(st.trial_mode.as_deref())
            )),
            "/var/lib/kron/layers" => Ok(format!(
                "profile={}\nsecret_fingerprint={}",
                st.profile, st.secret_fingerprint
            )),
            "/var/log" => Ok("kron/".to_string()),
            "/var/log/kron" => Ok("events/".to_string()),
            "/var/log/kron/events" => Ok(format!(
                "latest={}\ncount={}\ncapacity={}\ndropped={}\nlist={} entries",
                self.format_latest_event(),
                self.node.event_count(),
                self.node.event_capacity(),
                self.node.dropped_events(),
                self.node.event_count()
            )),
            "/proc" => Ok("loadavg\nmeminfo".to_string()),
            "/var/lib/kron/peers" => {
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
            _ if self.is_dir(&path) => Ok("(empty)".to_string()),
            _ if self.entry_exists(&path) => Ok(Self::normalize_entry_alias(&path).to_string()),
            _ => Err(CommandError::new(
                1,
                format!("ls: cannot access '{path}': No such file or directory in kron"),
            )),
        }
    }

    pub(crate) fn cmd_cat(&self, target: Option<&str>) -> Result<String, CommandError> {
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
        let policy = AutonomyPolicy::default();

        match key {
            "/etc/kron/node_id" => Ok(st.node_id),
            "/etc/kron/autonomy" => Ok(format!(
                "overload_threshold={}\npeer_stale_window={}\noffload_load_threshold={}",
                policy.overload_threshold, policy.peer_stale_window, policy.offload_load_threshold
            )),
            "/run/kron/healthy" => Ok(st.healthy.to_string()),
            "/run/kron/monotonic_counter" => Ok(st.monotonic_counter.to_string()),
            "/run/kron/load_sample" => Ok(self.load_display()),
            "/run/kron/autonomy" => {
                let d = self.node.evaluate_autonomy(policy);
                Ok(format!("action={:?}\nreason={}", d.action, d.reason))
            }
            "/run/kron/boot" => Ok("Ready".to_string()),
            "/run/kron/ui" => Ok("cli".to_string()),
            "/var/lib/kron/generations/phase" => Ok(format!("{:?}", st.phase)),
            "/var/lib/kron/generations/committed" => Ok(st.committed_generation.to_string()),
            "/var/lib/kron/generations/trial_mode" => {
                Ok(Self::trial_mode_display(st.trial_mode.as_deref()))
            }
            "/var/lib/kron/layers/profile" => Ok(st.profile),
            "/var/lib/kron/layers/secret_fingerprint" => Ok(st.secret_fingerprint),
            "/var/log/kron/events/latest" => Ok(self.format_latest_event()),
            "/var/log/kron/events/count" => Ok(self.node.event_count().to_string()),
            "/var/log/kron/events/list" => {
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

    pub(crate) fn cmd_stat(&self, target: Option<&str>) -> Result<String, CommandError> {
        let resolved = self.resolve_path(target);
        let path = Self::normalize_entry_alias(&resolved);

        let info = match path {
            "/" => "path=/ kind=directory domain=root rollback=n/a".to_string(),
            "/etc/kron" => "path=/etc/kron kind=directory domain=config writable=false".to_string(),
            "/etc/kron/node_id" => {
                "path=/etc/kron/node_id kind=entry dir=/etc/kron layer=immutable writable=false rollback=preserved"
                    .to_string()
            }
            "/etc/kron/autonomy" => {
                "path=/etc/kron/autonomy kind=entry dir=/etc/kron layer=policy writable=false rollback=preserved"
                    .to_string()
            }
            "/run/kron" => {
                "path=/run/kron kind=directory domain=runtime rollback=monotonic_preserved"
                    .to_string()
            }
            "/run/kron/healthy" => {
                "path=/run/kron/healthy kind=entry dir=/run/kron layer=node_state writable=true rollback=preserved"
                    .to_string()
            }
            "/run/kron/monotonic_counter" => {
                "path=/run/kron/monotonic_counter kind=entry dir=/run/kron layer=irreversible writable=false rollback=advance_only"
                    .to_string()
            }
            "/run/kron/load_sample" => {
                "path=/run/kron/load_sample kind=entry dir=/run/kron layer=metabolic writable=true rollback=flush"
                    .to_string()
            }
            "/run/kron/autonomy" => {
                "path=/run/kron/autonomy kind=entry dir=/run/kron layer=autonomy writable=false rollback=evaluated_on_demand"
                    .to_string()
            }
            "/run/kron/boot" | "/run/kron/ui" => format!(
                "path={path} kind=entry dir=/run/kron layer=runtime writable=false rollback=preserved"
            ),
            "/run/kron/services" => {
                "path=/run/kron/services kind=directory domain=services writable=false".to_string()
            }
            "/var/lib/kron/generations" => {
                "path=/var/lib/kron/generations kind=directory domain=generation_lifecycle rollback=revert_trial"
                    .to_string()
            }
            "/var/lib/kron/generations/phase" => {
                "path=/var/lib/kron/generations/phase kind=entry dir=/var/lib/kron/generations layer=generation_lifecycle writable=false rollback=revert_to_stable"
                    .to_string()
            }
            "/var/lib/kron/generations/committed" => {
                "path=/var/lib/kron/generations/committed kind=entry dir=/var/lib/kron/generations layer=generation_lifecycle writable=false rollback=preserved"
                    .to_string()
            }
            "/var/lib/kron/generations/trial_mode" => {
                "path=/var/lib/kron/generations/trial_mode kind=entry dir=/var/lib/kron/generations layer=generation_bound writable=false rollback=revert_to_committed"
                    .to_string()
            }
            "/var/lib/kron/layers" => {
                "path=/var/lib/kron/layers kind=directory domain=three_layer_boundary generation=revert metabolic=flush irreversible=immutable"
                    .to_string()
            }
            "/var/lib/kron/layers/profile" => {
                "path=/var/lib/kron/layers/profile kind=entry dir=/var/lib/kron/layers layer=generation_bound writable=false rollback=revert_to_committed"
                    .to_string()
            }
            "/var/lib/kron/layers/secret_fingerprint" => {
                "path=/var/lib/kron/layers/secret_fingerprint kind=entry dir=/var/lib/kron/layers layer=irreversible writable=false rollback=immutable"
                    .to_string()
            }
            "/var/log/kron/events" => format!(
                "path=/var/log/kron/events kind=directory domain=event_log count={} capacity={} dropped={} writable=false rollback=monotonic_append",
                self.node.event_count(),
                self.node.event_capacity(),
                self.node.dropped_events()
            ),
            "/var/log/kron/events/latest"
            | "/var/log/kron/events/count"
            | "/var/log/kron/events/list" => format!(
                "path={path} kind=entry dir=/var/log/kron/events layer=event_log writable=false rollback=monotonic_append"
            ),
            "/proc" => {
                "path=/proc kind=directory domain=linux_proc writable=false rollback=external_source"
                    .to_string()
            }
            "/proc/loadavg" | "/proc/meminfo" => format!(
                "path={path} kind=entry dir=/proc layer=linux_proc writable=false rollback=external_source"
            ),
            "/var/lib/kron/peers" => {
                let policy = AutonomyPolicy::default();
                let stale = self.node.stale_peers(policy.peer_stale_window).len();
                format!(
                    "path=/var/lib/kron/peers kind=directory domain=peer_cluster count={} stale={} writable=false rollback=external_observation",
                    self.node.peer_count(),
                    stale
                )
            }
            "/tmp" => format!(
                "path=/tmp kind=directory domain=scratch_tmp entries={} writable=true rollback=session_volatile",
                self.tmp.len()
            ),
            _ if self.is_dir(path) => format!("path={path} kind=directory domain=fhs_skeleton"),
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
                        "path={path} kind=entry dir=/var/lib/kron/peers layer=peer_observation writable=false last_seen_seq={} stale={} rollback=external_observation",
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

    pub(crate) fn cmd_tree(&self, target: Option<&str>) -> Result<String, CommandError> {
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

    pub(crate) fn cmd_find(&self, target: Option<&str>) -> Result<String, CommandError> {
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

    pub(crate) fn cmd_touch(&mut self, target: Option<&str>) -> Result<String, CommandError> {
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

    pub(crate) fn cmd_write(&mut self, args: &[&str]) -> Result<String, CommandError> {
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
            "/run/kron/healthy" => match value.as_str() {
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
                    format!("write: /run/kron/healthy expects 'true' or 'false' (got '{value}')"),
                )),
            },
            "/run/kron/load_sample" => {
                let sample = value.parse::<u32>().map_err(|_| {
                    CommandError::new(
                        2,
                        format!("write: /run/kron/load_sample expects u32 (got '{value}')"),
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

    pub(crate) fn cmd_rm(&mut self, target: Option<&str>) -> Result<String, CommandError> {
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

    pub(crate) fn cmd_reset(&mut self, target: Option<&str>) -> Result<String, CommandError> {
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
            ("load_sample", _) | ("metabolic", _) | (_, "/run/kron/load_sample") => {
                let prev = self.node.flush_load();
                Ok(format!("reset /run/kron/load_sample (was {prev:?})"))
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
}
