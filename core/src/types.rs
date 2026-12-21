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
pub struct EventRecord {
    pub seq: u64,
    pub kind: CoreEventKind,
}
