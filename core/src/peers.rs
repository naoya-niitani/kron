use crate::{CoreEventKind, NodeCore};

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerClusterSummary {
    pub total: usize,
    pub active: usize,
    pub healthy_active: usize,
    pub unhealthy_active: usize,
    pub stale: usize,
    pub lowest_load_healthy_peer: Option<PeerState>,
}

impl NodeCore {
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
}
