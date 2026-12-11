//! User settings: stored with the app state, readable from anywhere through the egui context.

mod agents;
mod ai_page;
mod appearance_page;
mod branch_names;
mod columns;
mod connection_page;
mod context_menus;
mod custom_commands;
mod diffs;
mod external_tools;
mod file_menus;
mod form;
mod general_page;
mod git_page;
mod graph_page;
mod identities_page;
mod labels;
mod language;
mod layout;
mod model;
pub(crate) mod network_page;
mod page;
mod page_kind;
mod portable_page;
mod preview;
mod profile_choice;
mod profile_page;
pub mod profiles;
mod render;
mod signing;
mod store;
mod terminal_page;
mod themes;
mod tips_row;
mod view_preferences;
mod worktree_archives;

pub(crate) use branch_names::fit as fit_branch_name;
pub(crate) use columns::DEFAULT_REFS_WIDTH;
pub use columns::compact_tip;
pub use context_menus::ContextMenus;
pub use general_page::UpdateCheck;
pub use graph_page::HistoryMap;
#[cfg(test)]
use layout::Filter;
pub use model::{SavedIdentity, Settings};
pub(crate) use page::show as show_page;
pub(crate) use page_kind::Page;
pub use profile_page::{ProfileRequest, SettingsView, paint_badge};
pub use profiles::UserProfile;
pub use themes::{ThemePick, theme_menu};
pub use worktree_archives::WorktreeArchives;

#[cfg(test)]
mod defaults_tests;
#[cfg(test)]
mod persistence_tests;
#[cfg(test)]
mod tests;
