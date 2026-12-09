use std::collections::{HashSet, VecDeque};

/// Bounded "seen signatures" set. First line of duplicate defence (WebSocket
/// reconnect overlap, demo re-deliveries); the DB unique constraints are the
/// second, so evicted entries can never cause a double insert.
pub struct SignatureDedup {
    seen: HashSet<String>,
    order: VecDeque<String>,
    capacity: usize,
}

impl SignatureDedup {
    pub fn new(capacity: usize) -> Self {
        Self { seen: HashSet::with_capacity(capacity), order: VecDeque::with_capacity(capacity), capacity: capacity.max(1) }
    }

    /// Returns `true` if the signature is new (and records it).
    pub fn insert(&mut self, sig: &str) -> bool {
        if self.seen.contains(sig) {
            return false;
        }
        if self.order.len() == self.capacity {
            if let Some(old) = self.order.pop_front() {
                self.seen.remove(&old);
            }
        }
        self.seen.insert(sig.to_owned());
        self.order.push_back(sig.to_owned());
        true
    }

    pub fn len(&self) -> usize {
        self.order.len()
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_duplicates() {
        let mut d = SignatureDedup::new(10);
        assert!(d.insert("a"));
        assert!(!d.insert("a"));
        assert!(d.insert("b"));
    }

    #[test]
    fn evicts_oldest_when_full() {
        let mut d = SignatureDedup::new(2);
        assert!(d.insert("a"));
        assert!(d.insert("b"));
        assert!(d.insert("c")); // evicts a
        assert_eq!(d.len(), 2);
        assert!(!d.insert("c"));
        assert!(d.insert("a"), "evicted entry is treated as new (DB constraint catches it)");
    }
}
