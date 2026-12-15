use std::collections::VecDeque;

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
}

impl Default for NodeCore {
    fn default() -> Self {
        Self::new("kron-node")
    }
}

impl NodeCore {
    pub fn new(node_id: impl Into<String>) -> Self {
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
            events: VecDeque::with_capacity(DEFAULT_EVENT_CAPACITY),
            event_capacity: DEFAULT_EVENT_CAPACITY,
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
        let seq = self.monotonic_counter.value();
        if self.events.len() == self.event_capacity {
            self.events.pop_front();
        }
        self.events.push_back(EventRecord { seq, kind });
    }

    pub fn events(&self) -> Vec<EventRecord> {
        self.events.iter().cloned().collect()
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
}
