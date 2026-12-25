//! Short notices that outlive the view they came from.

/// A notice, and where it leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice<L> {
    /// What it says.
    pub text: String,
    /// Where following it goes.
    pub to: L,
}

/// Notices by key, in the order their keys were first set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notices<K, L> {
    held: Vec<(K, Notice<L>)>,
}

impl<K, L> Default for Notices<K, L> {
    fn default() -> Self {
        Self { held: Vec::new() }
    }
}

impl<K: PartialEq, L: PartialEq> Notices<K, L> {
    /// Sets the notice under `key`, in the place of one already there. Returns whether the key is new, which
    /// is when a notice is announced.
    pub fn set(&mut self, key: K, notice: Notice<L>) -> bool {
        match self.held.iter_mut().find(|(held, _)| *held == key) {
            Some((_, held)) => {
                *held = notice;
                false
            }
            None => {
                self.held.push((key, notice));
                true
            }
        }
    }

    /// Takes away the notice under `key`, if there is one.
    pub fn clear(&mut self, key: &K) {
        self.held.retain(|(held, _)| held != key);
    }

    /// The notice under `key`.
    pub fn get(&self, key: &K) -> Option<&Notice<L>> {
        let found = self.held.iter().find(|(held, _)| held == key);
        found.map(|(_, notice)| notice)
    }

    /// Every notice with its key.
    pub fn iter(&self) -> impl Iterator<Item = (&K, &Notice<L>)> {
        self.held.iter().map(|(key, notice)| (key, notice))
    }

    /// How many there are.
    pub fn len(&self) -> usize {
        self.held.len()
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.held.is_empty()
    }
}
