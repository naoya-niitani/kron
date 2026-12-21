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
