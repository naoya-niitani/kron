use crate::{CoreEventKind, GenerationPhase, NodeCore};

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

impl NodeCore {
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
