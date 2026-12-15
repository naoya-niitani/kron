use std::collections::{BTreeMap, VecDeque};

const DEFAULT_EVENT_CAPACITY: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GenerationPhase {
    #[default]
    Stable,
    Trial,
    Rollback,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeStatus {
    pub node_id: String,
    pub healthy: bool,
    pub monotonic_counter: u64,
    pub phase: GenerationPhase,
    pub committed_generation: u64,
    pub trial_mode: Option<String>,
    pub profile: String,
    pub secret_fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreEventKind {
    Tick {
        generation: u64,
    },
    HealthChanged {
        healthy: bool,
    },
    LoadRecorded {
        sample: u32,
    },
    TrialStarted {
        mode: String,
    },
    TrialCommitted {
        committed_generation: u64,
        profile: String,
    },
    TrialRolledBack {
        committed_generation: u64,
        profile: String,
    },
    PeerObserved {
        peer_id: String,
        healthy: bool,
        committed_generation: u64,
        load_sample: Option<u32>,
    },
    PeerRemoved {
        peer_id: String,
    },
    AutonomyEvaluated {
        action: String,
        reason: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKindFilter {
    Tick,
    HealthChanged,
    LoadRecorded,
    TrialStarted,
    TrialCommitted,
    TrialRolledBack,
    PeerObserved,
    PeerRemoved,
    AutonomyEvaluated,
}

impl EventKindFilter {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "tick" => Some(Self::Tick),
            "health" | "healthchanged" | "health_changed" | "health-changed" => {
                Some(Self::HealthChanged)
            }
            "load" | "loadrecorded" | "load_recorded" | "load-recorded" => Some(Self::LoadRecorded),
            "trial" | "trialstarted" | "trial_started" | "trial-started" => {
                Some(Self::TrialStarted)
            }
            "commit" | "trialcommitted" | "trial_committed" | "trial-committed" => {
                Some(Self::TrialCommitted)
            }
            "rollback" | "trialrolledback" | "trial_rolled_back" | "trial-rolled-back" => {
                Some(Self::TrialRolledBack)
            }
            "peer" | "peers" | "peerobserved" | "peer_observed" | "peer-observed" => {
                Some(Self::PeerObserved)
            }
            "peer_removed" | "peer-removed" | "peerremoved" => Some(Self::PeerRemoved),
            "autonomy" | "autonomyevaluated" | "autonomy_evaluated" | "autonomy-evaluated" => {
                Some(Self::AutonomyEvaluated)
            }
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Tick => "tick",
            Self::HealthChanged => "health_changed",
            Self::LoadRecorded => "load_recorded",
            Self::TrialStarted => "trial_started",
            Self::TrialCommitted => "trial_committed",
            Self::TrialRolledBack => "trial_rolled_back",
            Self::PeerObserved => "peer_observed",
            Self::PeerRemoved => "peer_removed",
            Self::AutonomyEvaluated => "autonomy_evaluated",
        }
    }
}

impl CoreEventKind {
    pub fn filter_tag(&self) -> EventKindFilter {
        match self {
            Self::Tick { .. } => EventKindFilter::Tick,
            Self::HealthChanged { .. } => EventKindFilter::HealthChanged,
            Self::LoadRecorded { .. } => EventKindFilter::LoadRecorded,
            Self::TrialStarted { .. } => EventKindFilter::TrialStarted,
            Self::TrialCommitted { .. } => EventKindFilter::TrialCommitted,
            Self::TrialRolledBack { .. } => EventKindFilter::TrialRolledBack,
            Self::PeerObserved { .. } => EventKindFilter::PeerObserved,
            Self::PeerRemoved { .. } => EventKindFilter::PeerRemoved,
            Self::AutonomyEvaluated { .. } => EventKindFilter::AutonomyEvaluated,
        }
    }

    pub fn kind_name(&self) -> &'static str {
        self.filter_tag().as_str()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerState {
    pub peer_id: String,
    pub healthy: bool,
    pub committed_generation: u64,
    pub load_sample: Option<u32>,
    pub last_seen_seq: u64,
}

impl PeerState {
    pub fn staleness(&self, current_seq: u64) -> u64 {
        current_seq.saturating_sub(self.last_seen_seq)
    }

    pub fn is_stale(&self, current_seq: u64, max_staleness: u64) -> bool {
        self.staleness(current_seq) > max_staleness
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutonomyPolicy {
    pub overload_threshold: u32,
    pub peer_stale_window: u64,
    pub offload_load_threshold: u32,
}

impl Default for AutonomyPolicy {
    fn default() -> Self {
        Self {
            overload_threshold: 85,
            peer_stale_window: 5,
            offload_load_threshold: 40,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutonomyAction {
    Maintain,
    BeginTrial { mode: String },
    CommitTrial,
    RollbackTrial,
    AttentionRequired { reason: String },
}

impl AutonomyAction {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Maintain => "maintain",
            Self::BeginTrial { .. } => "begin_trial",
            Self::CommitTrial => "commit_trial",
            Self::RollbackTrial => "rollback_trial",
            Self::AttentionRequired { .. } => "attention_required",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerClusterSummary {
    pub total: usize,
    pub active: usize,
    pub healthy_active: usize,
    pub unhealthy_active: usize,
    pub stale: usize,
    pub lowest_load_healthy_peer: Option<PeerState>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutonomyDecision {
    pub seq: u64,
    pub phase: GenerationPhase,
    pub healthy: bool,
    pub local_load: Option<u32>,
    pub peer_count: usize,
    pub healthy_peer_count: usize,
    pub stale_peer_count: usize,
    pub action: AutonomyAction,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventRecord {
    pub seq: u64,
    pub kind: CoreEventKind,
}

#[derive(Debug)]
pub struct NodeCore {
    node_id: String,
    healthy: bool,
    phase: GenerationPhase,
    committed_generation: u64,
    committed_mode: Option<String>,
    trial_mode: Option<String>,
    // 1. 世代連動データ境界
    profile: GenerationBound<String>,
    // 2. 代謝データ境界
    load_sample: Metabolic<u32>,
    // 3. 秘匿・不可逆データ境界
    monotonic_counter: IrreversibleCounter,
    secret: IrreversibleSecret,
    // イベント列を保持
    events: VecDeque<EventRecord>,
    event_capacity: usize,
    dropped_events: u64,
    // 分散ピア観測状態
    peers: BTreeMap<String, PeerState>,
}

impl Default for NodeCore {
    fn default() -> Self {
        Self::new("kron-node")
    }
}

impl NodeCore {
    pub fn new(node_id: impl Into<String>) -> Self {
        Self::with_event_capacity(node_id, DEFAULT_EVENT_CAPACITY)
    }

    pub fn with_event_capacity(node_id: impl Into<String>, event_capacity: usize) -> Self {
        let id = node_id.into();
        let fingerprint = format!("fp-{id}");
        Self {
            node_id: id,
            healthy: true,
            phase: GenerationPhase::Stable,
            committed_generation: 0,
            committed_mode: None,
            trial_mode: None,
            profile: GenerationBound::new("profile-default".to_string()),
            load_sample: Metabolic::empty(),
            monotonic_counter: IrreversibleCounter::new(0),
            secret: IrreversibleSecret::new(fingerprint),
            events: VecDeque::with_capacity(event_capacity),
            event_capacity,
            dropped_events: 0,
            peers: BTreeMap::new(),
        }
    }

    pub fn advance(&mut self) -> u64 {
        let next = self.monotonic_counter.advance();
        self.record_event(CoreEventKind::Tick {
            generation: self.committed_generation,
        });
        next
    }

    pub fn set_healthy(&mut self, healthy: bool) {
        self.healthy = healthy;
        self.record_event(CoreEventKind::HealthChanged { healthy });
    }

    pub fn record_load(&mut self, sample: u32) {
        self.load_sample.observe(sample);
        self.record_event(CoreEventKind::LoadRecorded { sample });
    }

    pub fn current_load(&self) -> Option<u32> {
        self.load_sample.current().copied()
    }

    pub fn flush_load(&mut self) -> Option<u32> {
        self.load_sample.flush()
    }

    pub fn begin_trial(&mut self, mode: impl Into<String>) -> Result<u64, &'static str> {
        if self.phase == GenerationPhase::Trial {
            return Err("trial is already active");
        }
        let mode_str = mode.into();
        self.phase = GenerationPhase::Trial;
        self.trial_mode = Some(mode_str.clone());
        self.profile.stage_trial(format!("profile-{mode_str}"));
        let counter = self.monotonic_counter.advance();
        self.record_event(CoreEventKind::TrialStarted { mode: mode_str });
        Ok(counter)
    }

    pub fn commit_trial(&mut self) -> Result<u64, &'static str> {
        if self.phase != GenerationPhase::Trial {
            return Err("no active trial to commit");
        }
        self.committed_generation = self.committed_generation.saturating_add(1);
        self.committed_mode = self.trial_mode.take();
        self.profile.commit();
        self.phase = GenerationPhase::Stable;
        let _ = self.monotonic_counter.advance();
        self.record_event(CoreEventKind::TrialCommitted {
            committed_generation: self.committed_generation,
            profile: self.profile.active().clone(),
        });
        Ok(self.committed_generation)
    }

    pub fn rollback_trial(&mut self) -> Result<u64, &'static str> {
        if self.phase != GenerationPhase::Trial {
            return Err("no active trial to rollback");
        }
        self.trial_mode = None;
        // 1. 世代連動データを直前の確定値へ戻す
        self.profile.rollback();
        // 2. 代謝データはロールバック時に破棄する
        let _ = self.load_sample.flush();

        self.phase = GenerationPhase::Rollback;
        // 3. 不可逆カウンタは巻き戻さず前進させる
        let counter_after_rollback = self.monotonic_counter.advance();
        self.phase = GenerationPhase::Stable;
        self.record_event(CoreEventKind::TrialRolledBack {
            committed_generation: self.committed_generation,
            profile: self.profile.active().clone(),
        });
        Ok(counter_after_rollback)
    }

    pub fn status(&self) -> NodeStatus {
        let active_mode = match self.phase {
            GenerationPhase::Trial => self.trial_mode.clone(),
            GenerationPhase::Stable | GenerationPhase::Rollback => self.committed_mode.clone(),
        };

        NodeStatus {
            node_id: self.node_id.clone(),
            healthy: self.healthy,
            monotonic_counter: self.monotonic_counter.value(),
            phase: self.phase,
            committed_generation: self.committed_generation,
            trial_mode: active_mode,
            profile: self.profile.active().clone(),
            secret_fingerprint: self.secret.fingerprint().to_string(),
        }
    }

    fn record_event(&mut self, kind: CoreEventKind) {
        if self.event_capacity == 0 {
            self.dropped_events = self.dropped_events.saturating_add(1);
            return;
        }
        let seq = self.monotonic_counter.value();
        if self.events.len() == self.event_capacity {
            self.events.pop_front();
            self.dropped_events = self.dropped_events.saturating_add(1);
        }
        self.events.push_back(EventRecord { seq, kind });
    }

    pub fn events(&self) -> Vec<EventRecord> {
        self.events.iter().cloned().collect()
    }

    pub fn recent_events(&self, limit: usize) -> Vec<EventRecord> {
        self.query_events(None, Some(limit))
    }

    pub fn events_by_kind(&self, kind: EventKindFilter) -> Vec<EventRecord> {
        self.query_events(Some(kind), None)
    }

    pub fn query_events(
        &self,
        kind: Option<EventKindFilter>,
        limit: Option<usize>,
    ) -> Vec<EventRecord> {
        if matches!(limit, Some(0)) {
            return Vec::new();
        }
        let mut matched: Vec<EventRecord> = self
            .events
            .iter()
            .filter(|ev| kind.is_none_or(|f| ev.kind.filter_tag() == f))
            .cloned()
            .collect();
        if let Some(n) = limit
            && matched.len() > n
        {
            let drain_len = matched.len() - n;
            matched.drain(..drain_len);
        }
        matched
    }

    pub fn drain_events(&mut self) -> Vec<EventRecord> {
        self.events.drain(..).collect()
    }

    pub fn latest_event(&self) -> Option<&EventRecord> {
        self.events.back()
    }

    pub fn event_count(&self) -> usize {
        self.events.len()
    }

    pub fn event_capacity(&self) -> usize {
        self.event_capacity
    }

    pub fn dropped_events(&self) -> u64 {
        self.dropped_events
    }

    pub fn observe_peer(
        &mut self,
        peer_id: impl Into<String>,
        healthy: bool,
        committed_generation: u64,
        load_sample: Option<u32>,
    ) -> Result<PeerState, &'static str> {
        let id = peer_id.into();
        if id.trim().is_empty() || id.contains('/') || id.chars().any(char::is_whitespace) {
            return Err("invalid peer_id");
        }
        if id == self.node_id {
            return Err("cannot register self as peer");
        }
        let state = PeerState {
            peer_id: id.clone(),
            healthy,
            committed_generation,
            load_sample,
            last_seen_seq: self.monotonic_counter.value(),
        };
        self.peers.insert(id.clone(), state.clone());
        self.record_event(CoreEventKind::PeerObserved {
            peer_id: id,
            healthy,
            committed_generation,
            load_sample,
        });
        Ok(state)
    }

    pub fn remove_peer(&mut self, peer_id: &str) -> Option<PeerState> {
        let removed = self.peers.remove(peer_id)?;
        self.record_event(CoreEventKind::PeerRemoved {
            peer_id: removed.peer_id.clone(),
        });
        Some(removed)
    }

    pub fn peer(&self, peer_id: &str) -> Option<&PeerState> {
        self.peers.get(peer_id)
    }

    pub fn peers(&self) -> Vec<PeerState> {
        self.peers.values().cloned().collect()
    }

    pub fn peer_count(&self) -> usize {
        self.peers.len()
    }

    pub fn is_peer_stale(&self, peer_id: &str, max_staleness: u64) -> Option<bool> {
        let seq = self.monotonic_counter.value();
        self.peers
            .get(peer_id)
            .map(|peer| peer.is_stale(seq, max_staleness))
    }

    pub fn stale_peers(&self, max_staleness: u64) -> Vec<PeerState> {
        let seq = self.monotonic_counter.value();
        self.peers
            .values()
            .filter(|peer| peer.is_stale(seq, max_staleness))
            .cloned()
            .collect()
    }

    pub fn summarize_peers(&self, max_staleness: u64) -> PeerClusterSummary {
        let seq = self.monotonic_counter.value();
        let mut active = 0usize;
        let mut healthy_active = 0usize;
        let mut unhealthy_active = 0usize;
        let mut stale = 0usize;
        let mut best_peer: Option<&PeerState> = None;

        for peer in self.peers.values() {
            if peer.is_stale(seq, max_staleness) {
                stale += 1;
                continue;
            }
            active += 1;
            if peer.healthy {
                healthy_active += 1;
                if let Some(load) = peer.load_sample {
                    let is_better = best_peer
                        .and_then(|b| b.load_sample)
                        .is_none_or(|best_load| load < best_load);
                    if is_better {
                        best_peer = Some(peer);
                    }
                }
            } else {
                unhealthy_active += 1;
            }
        }

        PeerClusterSummary {
            total: self.peers.len(),
            active,
            healthy_active,
            unhealthy_active,
            stale,
            lowest_load_healthy_peer: best_peer.cloned(),
        }
    }

    pub fn lowest_load_healthy_peer(&self, max_staleness: u64, max_load: u32) -> Option<PeerState> {
        self.summarize_peers(max_staleness)
            .lowest_load_healthy_peer
            .filter(|peer| peer.load_sample.is_some_and(|load| load <= max_load))
    }

    pub fn evaluate_autonomy(&self, policy: AutonomyPolicy) -> AutonomyDecision {
        let seq = self.monotonic_counter.value();
        let local_load = self.current_load();
        let summary = self.summarize_peers(policy.peer_stale_window);
        let spare_peer = summary.lowest_load_healthy_peer.as_ref().filter(|peer| {
            peer.load_sample
                .is_some_and(|load| load <= policy.offload_load_threshold)
        });

        let (action, reason) = match self.phase {
            GenerationPhase::Trial => {
                if !self.healthy {
                    (
                        AutonomyAction::RollbackTrial,
                        "node unhealthy during active trial".to_string(),
                    )
                } else if local_load.is_some_and(|load| load >= policy.overload_threshold) {
                    (
                        AutonomyAction::RollbackTrial,
                        "local load exceeds overload threshold during trial".to_string(),
                    )
                } else if summary.active > 0 && summary.unhealthy_active == summary.active {
                    (
                        AutonomyAction::RollbackTrial,
                        "all active peers unhealthy during trial".to_string(),
                    )
                } else if local_load.is_some() {
                    (
                        AutonomyAction::CommitTrial,
                        "trial healthy and within load threshold".to_string(),
                    )
                } else {
                    (
                        AutonomyAction::Maintain,
                        "awaiting load observation during active trial".to_string(),
                    )
                }
            }
            GenerationPhase::Stable | GenerationPhase::Rollback => {
                if !self.healthy {
                    (
                        AutonomyAction::AttentionRequired {
                            reason: "local node is unhealthy".to_string(),
                        },
                        "local node is unhealthy".to_string(),
                    )
                } else if local_load.is_some_and(|load| load >= policy.overload_threshold) {
                    if let Some(peer) = spare_peer {
                        (
                            AutonomyAction::BeginTrial {
                                mode: format!("offload-{}", peer.peer_id),
                            },
                            format!(
                                "local overload with healthy spare peer '{}' (load={}) available",
                                peer.peer_id,
                                peer.load_sample.unwrap_or(0)
                            ),
                        )
                    } else {
                        (
                            AutonomyAction::BeginTrial {
                                mode: "overload-brake".to_string(),
                            },
                            "local load exceeds overload threshold; entering protective trial"
                                .to_string(),
                        )
                    }
                } else if summary.unhealthy_active > 0 || summary.stale > 0 {
                    let msg = format!(
                        "{} unhealthy and {} stale peer(s)",
                        summary.unhealthy_active, summary.stale
                    );
                    (
                        AutonomyAction::AttentionRequired {
                            reason: msg.clone(),
                        },
                        msg,
                    )
                } else {
                    (
                        AutonomyAction::Maintain,
                        "node and peers nominal".to_string(),
                    )
                }
            }
        };

        AutonomyDecision {
            seq,
            phase: self.phase,
            healthy: self.healthy,
            local_load,
            peer_count: summary.total,
            healthy_peer_count: summary.healthy_active,
            stale_peer_count: summary.stale,
            action,
            reason,
        }
    }

    pub fn step_autonomy(
        &mut self,
        policy: AutonomyPolicy,
    ) -> Result<AutonomyDecision, &'static str> {
        let decision = self.evaluate_autonomy(policy);
        self.record_event(CoreEventKind::AutonomyEvaluated {
            action: decision.action.label().to_string(),
            reason: decision.reason.clone(),
        });

        match &decision.action {
            AutonomyAction::Maintain | AutonomyAction::AttentionRequired { .. } => {}
            AutonomyAction::BeginTrial { mode } => {
                let _ = self.begin_trial(mode.clone())?;
            }
            AutonomyAction::CommitTrial => {
                let _ = self.commit_trial()?;
            }
            AutonomyAction::RollbackTrial => {
                let _ = self.rollback_trial()?;
            }
        }

        Ok(decision)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenerationBound<T: Clone> {
    committed: T,
    trial: Option<T>,
}

impl<T: Clone> GenerationBound<T> {
    pub fn new(initial: T) -> Self {
        Self {
            committed: initial,
            trial: None,
        }
    }

    pub fn stage_trial(&mut self, next: T) {
        self.trial = Some(next);
    }

    pub fn commit(&mut self) {
        if let Some(next) = self.trial.take() {
            self.committed = next;
        }
    }

    pub fn rollback(&mut self) {
        self.trial = None;
    }

    pub fn active(&self) -> &T {
        self.trial.as_ref().unwrap_or(&self.committed)
    }

    pub fn committed(&self) -> &T {
        &self.committed
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Metabolic<T> {
    value: Option<T>,
}

impl<T> Metabolic<T> {
    pub fn empty() -> Self {
        Self { value: None }
    }

    pub fn observe(&mut self, sample: T) {
        self.value = Some(sample);
    }

    pub fn flush(&mut self) -> Option<T> {
        self.value.take()
    }

    pub fn current(&self) -> Option<&T> {
        self.value.as_ref()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IrreversibleCounter {
    value: u64,
}

impl IrreversibleCounter {
    pub fn new(initial: u64) -> Self {
        Self { value: initial }
    }

    pub fn advance(&mut self) -> u64 {
        self.value = self.value.saturating_add(1);
        self.value
    }

    pub fn value(&self) -> u64 {
        self.value
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IrreversibleSecret {
    fingerprint: String,
}

impl IrreversibleSecret {
    pub fn new(fingerprint: impl Into<String>) -> Self {
        Self {
            fingerprint: fingerprint.into(),
        }
    }

    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_state_is_healthy_with_zero_counter() {
        let core = NodeCore::new("kron-node");
        let status = core.status();

        assert_eq!(status.node_id, "kron-node");
        assert!(status.healthy);
        assert_eq!(status.monotonic_counter, 0);
        assert_eq!(status.phase, GenerationPhase::Stable);
        assert_eq!(status.committed_generation, 0);
        assert_eq!(status.trial_mode, None);
        assert_eq!(status.profile, "profile-default");
        assert_eq!(status.secret_fingerprint, "fp-kron-node");
        assert!(core.events().is_empty());
    }

    #[test]
    fn counter_increases_monotonically_even_when_health_changes() {
        let mut core = NodeCore::new("kron-node");

        assert_eq!(core.advance(), 1);
        assert_eq!(core.advance(), 2);

        core.set_healthy(false);
        assert_eq!(core.advance(), 3);
        assert!(!core.status().healthy);
        assert_eq!(core.status().monotonic_counter, 3);
    }

    #[test]
    fn trial_commit_advances_generation_and_monotonic_counter() {
        let mut core = NodeCore::new("kron-node");

        assert_eq!(core.begin_trial("low-latency"), Ok(1));
        assert_eq!(core.status().phase, GenerationPhase::Trial);
        assert_eq!(core.status().trial_mode.as_deref(), Some("low-latency"));
        assert_eq!(core.status().profile, "profile-low-latency");

        assert_eq!(core.commit_trial(), Ok(1));
        let status = core.status();
        assert_eq!(status.phase, GenerationPhase::Stable);
        assert_eq!(status.committed_generation, 1);
        assert_eq!(status.trial_mode.as_deref(), Some("low-latency"));
        assert_eq!(status.profile, "profile-low-latency");
        assert_eq!(status.monotonic_counter, 2);
    }

    #[test]
    fn trial_rollback_reverts_mode_without_rewinding_monotonic_counter() {
        let mut core = NodeCore::new("kron-node");

        assert_eq!(core.begin_trial("experimental-ai"), Ok(1));
        assert_eq!(core.commit_trial(), Ok(1));
        assert_eq!(core.status().monotonic_counter, 2);

        assert_eq!(core.begin_trial("risky-change"), Ok(3));
        assert_eq!(core.status().trial_mode.as_deref(), Some("risky-change"));

        let counter_after_rollback = core.rollback_trial().expect("rollback should succeed");
        assert_eq!(counter_after_rollback, 4);

        let status = core.status();
        assert_eq!(status.phase, GenerationPhase::Stable);
        assert_eq!(status.committed_generation, 1);
        assert_eq!(status.trial_mode.as_deref(), Some("experimental-ai"));
        assert_eq!(status.profile, "profile-experimental-ai");
        assert_eq!(status.monotonic_counter, 4);
    }

    #[test]
    fn duplicate_trial_or_invalid_transition_returns_err() {
        let mut core = NodeCore::new("kron-node");

        assert!(core.commit_trial().is_err());
        assert!(core.rollback_trial().is_err());

        assert!(core.begin_trial("mode-a").is_ok());
        assert!(core.begin_trial("mode-b").is_err());
    }

    #[test]
    fn rollback_handles_each_data_boundary_layer_as_specified() {
        let mut core = NodeCore::new("kron-node");
        let initial_secret = core.status().secret_fingerprint;

        // 確定世代 1 を作る
        assert_eq!(core.begin_trial("stable-edge"), Ok(1));
        assert_eq!(core.commit_trial(), Ok(1));
        assert_eq!(core.status().profile, "profile-stable-edge");
        assert_eq!(core.status().monotonic_counter, 2);

        // 失敗する試行を開始し、代謝データ（負荷サンプル）を記録
        assert_eq!(core.begin_trial("unstable-burst"), Ok(3));
        core.record_load(96);
        assert_eq!(core.status().profile, "profile-unstable-burst");
        assert_eq!(core.current_load(), Some(96));

        // ロールバック実行
        let after_rollback = core.rollback_trial().expect("rollback should succeed");
        assert_eq!(after_rollback, 4);

        let status = core.status();
        // 1. 世代連動：直前の確定プロファイルへ戻る
        assert_eq!(status.profile, "profile-stable-edge");
        assert_eq!(status.committed_generation, 1);
        // 2. 代謝：ロールバックで破棄される
        assert_eq!(core.current_load(), None);
        // 3. 秘匿・不可逆：カウンタは前進し、秘密指紋は不変
        assert_eq!(status.monotonic_counter, 4);
        assert_eq!(status.secret_fingerprint, initial_secret);
    }

    #[test]
    fn events_are_recorded_and_can_be_drained() {
        let mut core = NodeCore::new("kron-node");

        core.set_healthy(false);
        assert_eq!(core.begin_trial("edge-tune"), Ok(1));
        core.record_load(54);
        assert_eq!(core.commit_trial(), Ok(1));
        assert_eq!(core.advance(), 3);

        let events = core.events();
        assert_eq!(events.len(), 5);
        assert_eq!(
            events[0],
            EventRecord {
                seq: 0,
                kind: CoreEventKind::HealthChanged { healthy: false },
            }
        );
        assert_eq!(
            events[1],
            EventRecord {
                seq: 1,
                kind: CoreEventKind::TrialStarted {
                    mode: "edge-tune".to_string(),
                },
            }
        );
        assert_eq!(
            events[2],
            EventRecord {
                seq: 1,
                kind: CoreEventKind::LoadRecorded { sample: 54 },
            }
        );
        assert_eq!(
            events[3],
            EventRecord {
                seq: 2,
                kind: CoreEventKind::TrialCommitted {
                    committed_generation: 1,
                    profile: "profile-edge-tune".to_string(),
                },
            }
        );
        assert_eq!(
            events[4],
            EventRecord {
                seq: 3,
                kind: CoreEventKind::Tick { generation: 1 },
            }
        );
        assert_eq!(core.latest_event(), events.last());

        let drained = core.drain_events();
        assert_eq!(drained, events);
        assert!(core.events().is_empty());
        assert_eq!(core.event_count(), 0);
        assert_eq!(core.latest_event(), None);
    }

    #[test]
    fn flush_load_clears_metabolic_sample_without_affecting_irreversible_state() {
        let mut core = NodeCore::new("kron-node");
        core.record_load(77);
        assert_eq!(core.current_load(), Some(77));
        assert_eq!(core.event_count(), 1);

        let before = core.status();
        assert_eq!(core.flush_load(), Some(77));
        assert_eq!(core.current_load(), None);
        assert_eq!(core.flush_load(), None);

        let after = core.status();
        assert_eq!(after.monotonic_counter, before.monotonic_counter);
        assert_eq!(after.secret_fingerprint, before.secret_fingerprint);
        assert_eq!(after.committed_generation, before.committed_generation);
    }

    #[test]
    fn event_ring_buffer_evicts_oldest_when_capacity_exceeded() {
        let mut core = NodeCore::with_event_capacity("kron-node", 3);
        assert_eq!(core.event_capacity(), 3);
        assert_eq!(core.dropped_events(), 0);

        for i in 1..=5 {
            assert_eq!(core.advance(), i);
        }

        assert_eq!(core.event_count(), 3);
        assert_eq!(core.dropped_events(), 2);
        let seqs: Vec<u64> = core.events().iter().map(|e| e.seq).collect();
        assert_eq!(seqs, vec![3, 4, 5]);

        let drained = core.drain_events();
        assert_eq!(drained.len(), 3);
        assert_eq!(core.event_count(), 0);
        // dropped_events remains cumulative even after drain
        assert_eq!(core.dropped_events(), 2);
    }

    #[test]
    fn zero_capacity_event_buffer_drops_safely_without_panic() {
        let mut core = NodeCore::with_event_capacity("kron-node", 0);
        assert_eq!(core.event_capacity(), 0);
        core.advance();
        core.record_load(10);
        assert_eq!(core.event_count(), 0);
        assert_eq!(core.dropped_events(), 2);
        assert_eq!(core.latest_event(), None);
        assert!(core.recent_events(5).is_empty());
    }

    #[test]
    fn query_events_filters_by_kind_and_recent_limit_preserving_order() {
        let mut core = NodeCore::new("kron-node");
        core.advance(); // seq 1, Tick
        core.record_load(10); // seq 1, LoadRecorded
        core.set_healthy(false); // seq 1, HealthChanged
        core.advance(); // seq 2, Tick
        core.record_load(25); // seq 2, LoadRecorded
        assert_eq!(core.begin_trial("canary"), Ok(3)); // seq 3, TrialStarted
        core.record_load(40); // seq 3, LoadRecorded
        assert_eq!(core.commit_trial(), Ok(1)); // seq 4, TrialCommitted

        let all = core.events();
        assert!(all.windows(2).all(|w| w[0].seq <= w[1].seq));

        let loads = core.events_by_kind(EventKindFilter::LoadRecorded);
        assert_eq!(loads.len(), 3);
        assert_eq!(
            loads.iter().map(|e| &e.kind).collect::<Vec<_>>(),
            vec![
                &CoreEventKind::LoadRecorded { sample: 10 },
                &CoreEventKind::LoadRecorded { sample: 25 },
                &CoreEventKind::LoadRecorded { sample: 40 },
            ]
        );

        let last_two_loads = core.query_events(Some(EventKindFilter::LoadRecorded), Some(2));
        assert_eq!(last_two_loads.len(), 2);
        assert_eq!(
            last_two_loads[0].kind,
            CoreEventKind::LoadRecorded { sample: 25 }
        );
        assert_eq!(
            last_two_loads[1].kind,
            CoreEventKind::LoadRecorded { sample: 40 }
        );

        let recent_two = core.recent_events(2);
        assert_eq!(recent_two.len(), 2);
        assert_eq!(
            recent_two[0].kind,
            CoreEventKind::LoadRecorded { sample: 40 }
        );
        assert_eq!(
            recent_two[1].kind,
            CoreEventKind::TrialCommitted {
                committed_generation: 1,
                profile: "profile-canary".to_string()
            }
        );

        assert!(core.recent_events(0).is_empty());
    }

    #[test]
    fn metabolic_load_overwrites_and_persists_across_commit_until_rollback_or_flush() {
        let mut core = NodeCore::new("kron-node");
        core.record_load(15);
        core.record_load(82);
        assert_eq!(core.current_load(), Some(82));

        assert_eq!(core.begin_trial("balanced"), Ok(1));
        core.record_load(64);
        assert_eq!(core.commit_trial(), Ok(1));
        // Commit retains current metabolic sample
        assert_eq!(core.current_load(), Some(64));

        // Explicit flush clears metabolic sample without rollback
        assert_eq!(core.flush_load(), Some(64));
        assert_eq!(core.current_load(), None);

        core.record_load(99);
        assert_eq!(core.begin_trial("unstable"), Ok(3));
        assert_eq!(core.rollback_trial(), Ok(4));
        // Rollback flushes metabolic sample
        assert_eq!(core.current_load(), None);

        // Verify filter parsing aliases
        assert_eq!(EventKindFilter::parse("tick"), Some(EventKindFilter::Tick));
        assert_eq!(
            EventKindFilter::parse("HEALTH_CHANGED"),
            Some(EventKindFilter::HealthChanged)
        );
        assert_eq!(
            EventKindFilter::parse("commit"),
            Some(EventKindFilter::TrialCommitted)
        );
        assert_eq!(EventKindFilter::parse("unknown"), None);
    }

    #[test]
    fn peer_registration_update_removal_and_staleness_detection() {
        let mut core = NodeCore::new("kron-node");
        assert!(core.observe_peer("", true, 0, None).is_err());
        assert!(core.observe_peer("kron-node", true, 0, None).is_err());
        assert!(core.observe_peer("bad/id", true, 0, None).is_err());

        let p1 = core
            .observe_peer("peer-alpha", true, 2, Some(20))
            .expect("peer-alpha should register");
        assert_eq!(p1.last_seen_seq, 0);
        assert_eq!(core.peer_count(), 1);
        assert_eq!(core.is_peer_stale("peer-alpha", 2), Some(false));
        assert_eq!(core.is_peer_stale("missing", 2), None);

        // Advance counter past stale window (window = 2 -> stale at seq 3)
        core.advance();
        core.advance();
        assert_eq!(core.is_peer_stale("peer-alpha", 2), Some(false));
        core.advance();
        assert_eq!(core.is_peer_stale("peer-alpha", 2), Some(true));
        assert_eq!(core.stale_peers(2).len(), 1);

        // Re-observing refreshes last_seen_seq
        let refreshed = core
            .observe_peer("peer-alpha", true, 3, Some(15))
            .expect("peer-alpha update");
        assert_eq!(refreshed.last_seen_seq, 3);
        assert_eq!(core.is_peer_stale("peer-alpha", 2), Some(false));

        let removed = core.remove_peer("peer-alpha");
        assert!(removed.is_some());
        assert_eq!(core.peer_count(), 0);
        assert!(
            core.events_by_kind(EventKindFilter::PeerObserved).len() == 2
                && core.events_by_kind(EventKindFilter::PeerRemoved).len() == 1
        );
    }

    #[test]
    fn autonomy_evaluates_and_steps_across_overload_trial_commit_and_rollback() {
        let policy = AutonomyPolicy {
            overload_threshold: 80,
            peer_stale_window: 3,
            offload_load_threshold: 35,
        };
        let mut core = NodeCore::new("kron-node");

        // Nominal -> Maintain
        let d0 = core.evaluate_autonomy(policy);
        assert_eq!(d0.action, AutonomyAction::Maintain);

        // Healthy spare peer + local overload -> BeginTrial(offload-peer-b)
        core.observe_peer("peer-b", true, 1, Some(20))
            .expect("register peer-b");
        core.record_load(90);
        let d1 = core.step_autonomy(policy).expect("step begin trial");
        assert_eq!(
            d1.action,
            AutonomyAction::BeginTrial {
                mode: "offload-peer-b".to_string()
            }
        );
        assert_eq!(core.status().phase, GenerationPhase::Trial);
        assert_eq!(core.status().profile, "profile-offload-peer-b");

        // Load drops below overload threshold during trial -> CommitTrial
        core.record_load(30);
        let d2 = core.step_autonomy(policy).expect("step commit trial");
        assert_eq!(d2.action, AutonomyAction::CommitTrial);
        assert_eq!(core.status().phase, GenerationPhase::Stable);
        assert_eq!(core.status().committed_generation, 1);

        // Overload without spare peer -> BeginTrial(overload-brake), then sustained overload -> RollbackTrial
        core.observe_peer("peer-b", true, 1, Some(70))
            .expect("peer-b busy");
        core.record_load(92);
        let d3 = core.step_autonomy(policy).expect("step brake trial");
        assert_eq!(
            d3.action,
            AutonomyAction::BeginTrial {
                mode: "overload-brake".to_string()
            }
        );
        assert_eq!(core.status().phase, GenerationPhase::Trial);

        let before_counter = core.status().monotonic_counter;
        let d4 = core.step_autonomy(policy).expect("step rollback trial");
        assert_eq!(d4.action, AutonomyAction::RollbackTrial);
        let st = core.status();
        assert_eq!(st.phase, GenerationPhase::Stable);
        assert_eq!(st.committed_generation, 1);
        assert_eq!(st.profile, "profile-offload-peer-b");
        assert_eq!(core.current_load(), None);
        assert!(st.monotonic_counter > before_counter);

        // Events seq remain monotonically non-decreasing
        let evs = core.events();
        assert!(evs.windows(2).all(|w| w[0].seq <= w[1].seq));
        assert!(
            core.events_by_kind(EventKindFilter::AutonomyEvaluated)
                .len()
                == 4
        );
    }

    #[test]
    fn autonomy_flags_attention_on_unhealthy_node_or_stale_unhealthy_peers() {
        let policy = AutonomyPolicy {
            overload_threshold: 80,
            peer_stale_window: 2,
            offload_load_threshold: 35,
        };
        let mut core = NodeCore::new("kron-node");

        core.observe_peer("peer-x", false, 0, Some(50))
            .expect("unhealthy peer");
        let d_peer = core.evaluate_autonomy(policy);
        assert!(matches!(
            d_peer.action,
            AutonomyAction::AttentionRequired { .. }
        ));

        core.observe_peer("peer-x", true, 0, Some(20))
            .expect("recovered peer");
        assert_eq!(
            core.evaluate_autonomy(policy).action,
            AutonomyAction::Maintain
        );

        // Stale peer triggers attention
        core.advance();
        core.advance();
        core.advance();
        let d_stale = core.evaluate_autonomy(policy);
        assert_eq!(d_stale.stale_peer_count, 1);
        assert!(matches!(
            d_stale.action,
            AutonomyAction::AttentionRequired { .. }
        ));

        // Unhealthy local node triggers attention in Stable and rollback in Trial
        core.set_healthy(false);
        let d_unhealthy = core.evaluate_autonomy(policy);
        assert!(matches!(
            d_unhealthy.action,
            AutonomyAction::AttentionRequired { .. }
        ));
    }

    #[test]
    fn multi_peer_summary_picks_lowest_load_healthy_peer_and_handles_mixed_cluster() {
        let policy = AutonomyPolicy {
            overload_threshold: 80,
            peer_stale_window: 3,
            offload_load_threshold: 40,
        };
        let mut core = NodeCore::new("kron-node");

        // peer-a: healthy, load 35; peer-b: unhealthy, load 5; peer-c: healthy, load 12
        core.observe_peer("peer-a", true, 1, Some(35)).expect("a");
        core.observe_peer("peer-b", false, 1, Some(5)).expect("b");
        core.observe_peer("peer-c", true, 1, Some(12)).expect("c");
        core.observe_peer("peer-d", true, 1, None).expect("d");

        let summary = core.summarize_peers(policy.peer_stale_window);
        assert_eq!(summary.total, 4);
        assert_eq!(summary.active, 4);
        assert_eq!(summary.healthy_active, 3);
        assert_eq!(summary.unhealthy_active, 1);
        assert_eq!(summary.stale, 0);
        assert_eq!(
            summary
                .lowest_load_healthy_peer
                .as_ref()
                .map(|p| p.peer_id.as_str()),
            Some("peer-c")
        );

        // Local overload picks lowest-load healthy peer-c
        core.record_load(90);
        let decision = core.evaluate_autonomy(policy);
        assert_eq!(
            decision.action,
            AutonomyAction::BeginTrial {
                mode: "offload-peer-c".to_string()
            }
        );

        // Advance ticks so peer-c becomes stale while peer-a is refreshed
        core.advance();
        core.advance();
        core.advance();
        core.advance();
        core.observe_peer("peer-a", true, 1, Some(30))
            .expect("refresh a");

        let summary2 = core.summarize_peers(policy.peer_stale_window);
        assert_eq!(summary2.stale, 3);
        assert_eq!(summary2.active, 1);
        assert_eq!(
            core.lowest_load_healthy_peer(policy.peer_stale_window, policy.offload_load_threshold)
                .map(|p| p.peer_id),
            Some("peer-a".to_string())
        );
        assert_eq!(
            core.evaluate_autonomy(policy).action,
            AutonomyAction::BeginTrial {
                mode: "offload-peer-a".to_string()
            }
        );
    }

    #[test]
    fn continuous_trial_rollback_retry_commit_scenario_preserves_all_invariants() {
        let policy = AutonomyPolicy {
            overload_threshold: 80,
            peer_stale_window: 5,
            offload_load_threshold: 40,
        };
        let mut core = NodeCore::with_event_capacity("kron-node", 8);
        let initial_secret = core.status().secret_fingerprint;

        core.observe_peer("peer-1", true, 0, Some(15))
            .expect("peer-1");
        core.observe_peer("peer-2", true, 0, Some(28))
            .expect("peer-2");

        // 1. Overload -> BeginTrial(offload-peer-1)
        core.record_load(88);
        let d1 = core.step_autonomy(policy).expect("begin trial 1");
        assert_eq!(
            d1.action,
            AutonomyAction::BeginTrial {
                mode: "offload-peer-1".to_string()
            }
        );
        assert_eq!(core.status().phase, GenerationPhase::Trial);

        // 2. Sustained spike -> RollbackTrial (flushes load, preserves profile-default, advances counter)
        core.record_load(95);
        let d2 = core.step_autonomy(policy).expect("rollback trial 1");
        assert_eq!(d2.action, AutonomyAction::RollbackTrial);
        let st_after_rb = core.status();
        assert_eq!(st_after_rb.phase, GenerationPhase::Stable);
        assert_eq!(st_after_rb.committed_generation, 0);
        assert_eq!(st_after_rb.profile, "profile-default");
        assert_eq!(core.current_load(), None);
        assert_eq!(st_after_rb.secret_fingerprint, initial_secret);

        // 3. Re-overload with peer-1 degraded -> BeginTrial(offload-peer-2) -> stabilize -> CommitTrial
        core.observe_peer("peer-1", false, 0, Some(90))
            .expect("peer-1 unhealthy");
        core.record_load(85);
        let d3 = core.step_autonomy(policy).expect("begin trial 2");
        assert_eq!(
            d3.action,
            AutonomyAction::BeginTrial {
                mode: "offload-peer-2".to_string()
            }
        );
        assert_eq!(core.status().phase, GenerationPhase::Trial);

        core.record_load(22);
        let d4 = core.step_autonomy(policy).expect("commit trial 2");
        assert_eq!(d4.action, AutonomyAction::CommitTrial);

        let final_st = core.status();
        assert_eq!(final_st.phase, GenerationPhase::Stable);
        assert_eq!(final_st.committed_generation, 1);
        assert_eq!(final_st.profile, "profile-offload-peer-2");
        assert_eq!(final_st.secret_fingerprint, initial_secret);
        assert!(final_st.monotonic_counter > st_after_rb.monotonic_counter);

        // Ring buffer capacity=8 dropped older events, remaining seqs are monotonic
        assert_eq!(core.event_count(), 8);
        assert!(core.dropped_events() > 0);
        let events = core.events();
        assert!(events.windows(2).all(|w| w[0].seq <= w[1].seq));
    }
}
