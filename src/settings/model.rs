//! What the settings hold, as they are saved, and what they start as. Every field has a default,
//! so a file of an older version, missing what came later, still loads.

use serde::{Deserialize, Serialize};

use super::columns::DEFAULT_REFS_WIDTH;
use super::{ContextMenus, HistoryMap, UserProfile, WorktreeArchives};

/// A name and email to commit with, applied per repository from its commit box.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedIdentity {
    pub label: String,
    pub name: String,
    pub email: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Empty follows OS language preferences; unknown stored tags fall back to English.
    pub language: String,
    /// Interface zoom (1.0 = 100 %).
    pub ui_scale: f32,
    /// Stable action IDs mapped to zero (unbound) or up to four key strokes.
    pub(crate) key_bindings: crate::keymap::Overrides,
    pub terminal_font: f32,
    /// Program of the default shell; empty = the platform's default.
    pub shell: String,
    /// Width of the branch/tag column of the graph.
    pub refs_width: f32,
    pub history_filter: crate::repo::history_filter::Rules,
    /// Fit Branch / Tag to visible pills; dragging its border switches to a fixed width.
    pub auto_refs_width: bool,
    /// Shortened branch and tag pills keep their end rather than their beginning.
    pub branch_names_keep_end: bool,
    /// Width of the graph column; 0 = fit the lanes of the repository.
    pub graph_width: f32,
    /// The graph's lanes closer together, for a narrower graph column.
    pub compact_graph: bool,
    pub graph_motion: bool,
    pub graph_lane_walk: bool,
    pub graph_sounds: bool,
    pub celebration_motion: bool,
    pub celebration_sound: bool,
    /// Widths of the author, when, date and hash columns (dragged in the graph header).
    pub author_width: f32,
    pub when_width: f32,
    pub date_width: f32,
    pub hash_width: f32,
    /// Legacy drag metadata, retained for saved-settings compatibility; sizing ignores it.
    pub last_resized: Option<crate::repo::columns::Bar>,
    /// Legacy cascading-resize offset; new divider drags clear it.
    pub column_push: f32,
    /// Description space and sibling compression retained by the most recent column gesture.
    pub description_space: crate::repo::columns::DescriptionSpace,
    pub show_author: bool,
    /// How long ago each commit was made ("3 hours ago").
    pub show_when: bool,
    /// An absolute date column.
    pub show_date: bool,
    pub show_hash: bool,
    /// The test lane: a pass / fail dot by each commit for the repository's test command.
    pub show_test_lane: bool,
    /// Pills on the commits each environment last deployed, as the forge recorded them.
    pub show_deploy_markers: bool,
    /// The branches panel on the left of a repository tab.
    pub show_branches: bool,
    /// The commit detail / changes panel on the right of a repository tab.
    pub show_detail: bool,
    /// A worktree opens in the tab it was opened from, which then shows its branch.
    pub worktrees_in_same_tab: bool,
    /// Windows, macOS and Linux: the tab strip stands in for the system's title bar.
    pub tabs_in_title_bar: bool,
    /// How large the history map beside the graph is, or whether it shows at all.
    pub history_map: HistoryMap,
    /// Where the settings, command palette, theme and manual buttons sit, and in what order.
    pub button_layout: crate::app_buttons::ButtonLayout,
    /// Changed files in a tree of their folders rather than a flat list.
    pub files_as_tree: bool,
    /// Show commit files as a tree, independently of working changes.
    pub commit_files_as_tree: bool,
    /// Diffs side by side rather than unified.
    pub diff_split: bool,
    pub diff_wrap: bool,
    /// Diffs show the whole file, not just the lines around the changes.
    pub diff_whole_file: bool,
    /// Diffs mark each changed line covered, uncovered or unknown, as the repository's test
    /// coverage report says (when it is of the revision shown).
    pub diff_coverage: bool,
    /// Diffs mark the changed lines that have SonarQube findings of the checked-out commit's
    /// analysis (only when it is of a commit the diff compares).
    pub diff_findings: bool,
    /// Diffs of commits show what the repository's own analyzers say, and offer to run them.
    pub diff_annotations: bool,
    /// Diffs of commits and of the working tree show below the graph, not in its place.
    pub diff_beside_graph: bool,
    /// The diff algorithm chosen for each file type (see [`crate::git::file_type`]); a type
    /// not listed uses git's own default.
    pub diff_algorithms: std::collections::BTreeMap<String, crate::git::DiffAlgorithm>,
    /// Generated files, lockfiles and minified files start folded in file lists and diffs.
    pub fold_generated: bool,
    /// More files to fold: glob patterns separated by commas, spaces or new lines.
    pub fold_patterns: String,
    /// Background fetch interval in minutes; 0 turns it off.
    pub auto_fetch_minutes: u32,
    /// Offline mode: nothing goes on the network by itself, and fetch, pull, push and the like
    /// are refused with why (see `network`).
    pub offline: bool,
    /// On a metered connection (as the system reports it), the background work pauses.
    pub pause_on_metered: bool,
    /// What the toolbar's Pull does.
    pub pull_mode: crate::repo::pull::PullMode,
    /// Load avatars: GitHub / Forgejo / Gitea / GitLab accounts on repositories hosted there,
    /// Gravatar otherwise.
    pub avatars: bool,
    /// Command that opens a folder or file in the user's editor.
    pub editor: String,
    /// Desktop notifications when a long operation ends while the window is in the background.
    pub notifications: bool,
    /// Opt-in resident coordinator; native objects and hidden state are never persisted.
    pub keep_running_in_tray: bool,
    /// Ask GitHub on every start whether a newer release exists.
    pub check_updates: bool,
    /// Which releases: the main ones, or also a build of every change to dev.
    pub update_channel: crate::update::Channel,
    /// Download a newer release in the background, ready to go in place with a restart.
    pub download_updates: bool,
    /// Colour code in diffs and blame with VS Code's current theme, when it has one.
    pub vscode_colors: bool,
    /// What is changed about whichever theme is in use: accent, corners, lane colours.
    pub theme_tweaks: crate::theme::Tweaks,
    /// Offer Mergiraf in the conflict editor, when it is installed.
    pub mergiraf: bool,
    /// The diff tool _Open in diff tool_ starts (git's `diff.tool` unless a preset is chosen).
    pub diff_tool: crate::git::external_tool::ToolChoice,
    /// The merge tool _Resolve in merge tool_ starts (git's `merge.tool` unless a preset is
    /// chosen).
    pub merge_tool: crate::git::external_tool::ToolChoice,
    /// After a checkout, pull, merge or rebase, update the submodules to the commits it records.
    pub keep_submodules: bool,
    /// Running portable: keep sign-ins in this computer's credential store all the same.
    pub portable_credential_store: bool,
    /// A local branch with no commit for this many days is marked stale; 0 marks none.
    pub stale_branch_days: u32,
    /// Where cleaned-up worktrees' untracked files are archived, and how much they may take.
    pub worktree_archives: WorktreeArchives,
    /// Saved as `profiles` by the versions before profiles were what they are now.
    #[serde(rename = "profiles")]
    pub identities: Vec<SavedIdentity>,
    /// The profiles to switch between; there is always at least one.
    pub user_profiles: Vec<UserProfile>,
    /// The id of the profile in use.
    pub active_profile: u64,
    /// The AI tool that writes commit messages and reviews branches (Settings → AI).
    pub ai: crate::ai::AiSettings,
    /// Commands added to the menus and the palette (Settings → Custom commands).
    pub custom_commands: Vec<crate::custom_commands::CustomCommand>,
    /// The repositories' command files the user trusted, as they were then.
    pub trusted_command_files: Vec<crate::custom_commands::TrustedFile>,
    /// The repositories' generators the user allowed to run, as they were then.
    pub allowed_generators: Vec<crate::git::AllowedGenerators>,
    /// Agents connected over `gitcraft mcp` may change repositories (through the window, as
    /// steps of the undo list); otherwise they only read.
    pub agent_writes: bool,
    /// Show the optional task section; independent of MCP write permission.
    pub show_agents: bool,
    /// Optional commands in branch and commit context menus.
    pub context_menus: ContextMenus,
    /// The "Did you know" line and the first-time hints of a repository tab.
    pub tips: bool,
    /// The first-time hints shown already (by their ids), each shown only once.
    pub seen_hints: std::collections::BTreeSet<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            ui_scale: 1.0,
            language: String::new(),
            key_bindings: Default::default(),
            terminal_font: 12.5,
            shell: String::new(),
            refs_width: DEFAULT_REFS_WIDTH,
            history_filter: Default::default(),
            auto_refs_width: true,
            branch_names_keep_end: true,
            graph_width: 0.0,
            compact_graph: false,
            graph_motion: true,
            graph_lane_walk: false,
            graph_sounds: false,
            celebration_motion: false,
            celebration_sound: false,
            author_width: 150.0,
            when_width: 100.0,
            date_width: 118.0,
            hash_width: 70.0,
            last_resized: None,
            column_push: 0.0,
            description_space: Default::default(),
            show_author: true,
            show_when: true,
            show_date: false,
            show_hash: false,
            show_test_lane: false,
            show_deploy_markers: false,
            show_branches: true,
            show_detail: true,
            worktrees_in_same_tab: true,
            tabs_in_title_bar: true,
            history_map: Default::default(),
            button_layout: Default::default(),
            files_as_tree: true,
            commit_files_as_tree: true,
            diff_split: false,
            diff_wrap: false,
            diff_whole_file: false,
            diff_coverage: false,
            diff_findings: false,
            diff_annotations: false,
            diff_beside_graph: false,
            diff_algorithms: Default::default(),
            fold_generated: true,
            fold_patterns: String::new(),
            auto_fetch_minutes: 10,
            offline: false,
            pause_on_metered: true,
            pull_mode: Default::default(),
            avatars: true,
            editor: "code".to_owned(),
            notifications: true,
            keep_running_in_tray: false,
            check_updates: true,
            update_channel: Default::default(),
            download_updates: true,
            vscode_colors: true,
            theme_tweaks: Default::default(),
            mergiraf: true,
            diff_tool: Default::default(),
            merge_tool: Default::default(),
            keep_submodules: false,
            portable_credential_store: false,
            stale_branch_days: 90,
            worktree_archives: Default::default(),
            identities: Vec::new(),
            user_profiles: vec![UserProfile::default()],
            active_profile: UserProfile::default().id,
            ai: Default::default(),
            custom_commands: Vec::new(),
            trusted_command_files: Vec::new(),
            allowed_generators: Vec::new(),
            agent_writes: true,
            show_agents: false,
            context_menus: Default::default(),
            tips: true,
            seen_hints: Default::default(),
        }
    }
}
