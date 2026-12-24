//! What was looked at last, up to a bound: a review of hundreds of files doesn't keep them all.

use std::collections::VecDeque;

/// Files kept ready to show again.
const KEPT: usize = 16;

pub(super) struct Recent<K, V>(VecDeque<(K, V)>);

impl<K, V> Default for Recent<K, V> {
    fn default() -> Self {
        Self(VecDeque::new())
    }
}

impl<K: PartialEq, V> Recent<K, V> {
    pub(super) fn get(&self, key: &K) -> Option<&V> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    pub(super) fn put(&mut self, key: K, value: V) {
        self.forget(&key);
        if self.0.len() == KEPT {
            self.0.pop_front();
        }
        self.0.push_back((key, value));
    }

    pub(super) fn forget(&mut self, key: &K) {
        self.0.retain(|(k, _)| k != key);
    }

    pub(super) fn retain(&mut self, keep: impl Fn(&V) -> bool) {
        self.0.retain(|(_, value)| keep(value));
    }

    pub(super) fn clear(&mut self) {
        self.0.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_ones_are_kept() {
        let mut recent = Recent::default();
        for i in 0..KEPT + 3 {
            recent.put(i, i);
        }
        recent.put(5, 50);
        assert_eq!(recent.0.len(), KEPT);
        assert_eq!((recent.get(&2), recent.get(&5)), (None, Some(&50)));
        recent.retain(|value| *value != 7);
        assert_eq!((recent.get(&7), recent.get(&8)), (None, Some(&8)));
        recent.forget(&5);
        assert_eq!(recent.get(&5), None);
    }
}
