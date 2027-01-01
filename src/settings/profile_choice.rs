//! Which of the profiles is in use, and adding to them. The profiles themselves, and what they
//! set for git, belong to `profiles`.

use super::{Settings, UserProfile};

impl Settings {
    /// There is a profile, and the active one is among them.
    pub fn ensure_profile(&mut self) {
        if self.user_profiles.is_empty() {
            self.user_profiles.push(UserProfile::default());
        }
        if !self
            .user_profiles
            .iter()
            .any(|p| p.id == self.active_profile)
        {
            self.active_profile = self.user_profiles.first().map_or(1, |p| p.id);
        }
    }

    /// The profile in use.
    pub fn profile(&self) -> UserProfile {
        self.profile_in_use().cloned().unwrap_or_default()
    }

    /// [`Self::profile`], `None` while there is none at all.
    pub(crate) fn profile_in_use(&self) -> Option<&UserProfile> {
        self.user_profiles
            .iter()
            .find(|p| p.id == self.active_profile)
            .or(self.user_profiles.first())
    }

    /// The profile in use, to change.
    pub fn profile_mut(&mut self) -> &mut UserProfile {
        self.ensure_profile();
        let active = self.active_profile;
        let i = self
            .user_profiles
            .iter()
            .position(|p| p.id == active)
            .unwrap_or(0);
        &mut self.user_profiles[i]
    }

    /// Adds a profile called `name`, a copy of the one in use when `copy`, and returns its id.
    /// It is not switched to: that is the app's, which swaps the tabs.
    pub fn add_profile(&mut self, name: &str, copy: bool) -> u64 {
        let id = self.user_profiles.iter().map(|p| p.id).max().unwrap_or(0) + 1;
        let mut profile = if copy {
            self.profile()
        } else {
            UserProfile::default()
        };
        profile.id = id;
        profile.name = name.to_owned();
        self.user_profiles.push(profile);
        id
    }

    /// `base`, or `base 2`, `base 3`… whichever no profile is called yet.
    pub fn new_profile_name(&self, base: &str) -> String {
        let taken = |name: &str| self.user_profiles.iter().any(|p| p.name == name);
        if !taken(base) {
            return base.to_owned();
        }
        (2..)
            .map(|n| format!("{base} {n}"))
            .find(|name| !taken(name))
            .unwrap_or_else(|| base.to_owned())
    }
}
