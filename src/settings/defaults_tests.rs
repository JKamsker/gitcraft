//! Pins the settings' defaults, and files of older versions loading as they did.
use super::tests::Memory;
use super::*;
use crate::app_buttons::ButtonLayout;
use crate::repo::columns::{Bar, DescriptionSpace};
use eframe::Storage as _;
use std::collections::{BTreeMap, BTreeSet};

/// Asserts each field's value; it names every field.
macro_rules! assert_fields {
    ($value:expr; $($f:ident: $expected:expr),* $(,)?) => {{
        let Settings { $($f),* } = $value;
        let checked = [$((stringify!($f), $f == $expected, format!("{:?}", $f))),*];
        let changed: Vec<(&str, &String)> = checked
            .iter()
            .filter(|(_, same, _)| !same)
            .map(|(name, _, value)| (*name, value))
            .collect();
        assert!(changed.is_empty(), "defaults changed: {changed:?}");
    }};
}

#[test]
fn the_defaults_stay_what_they_are() {
    use crate::repo::history_filter::Rules;
    assert_fields!(Settings::default();
        language: "",
        ui_scale: 1.0,
        key_bindings: crate::keymap::Overrides::new(),
        terminal_font: 12.5,
        shell: "",
        refs_width: 280.0,
        history_filter: Rules::default(),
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
        description_space: DescriptionSpace::default(),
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
        history_map: HistoryMap::Large,
        button_layout: ButtonLayout::default(),
        files_as_tree: true,
        commit_files_as_tree: true,
        diff_split: false,
        diff_wrap: false,
        diff_whole_file: false,
        diff_coverage: false,
        diff_findings: false,
        diff_annotations: false,
        diff_beside_graph: false,
        diff_algorithms: BTreeMap::new(),
        fold_generated: true,
        fold_patterns: "",
        auto_fetch_minutes: 10,
        offline: false,
        pause_on_metered: true,
        pull_mode: crate::repo::pull::PullMode::FastForwardOnly,
        avatars: true,
        editor: "code",
        notifications: true,
        keep_running_in_tray: false,
        check_updates: true,
        update_channel: crate::update::Channel::default(),
        download_updates: true,
        vscode_colors: true,
        theme_tweaks: crate::theme::Tweaks::default(),
        mergiraf: true,
        diff_tool: crate::git::external_tool::ToolChoice::default(),
        merge_tool: crate::git::external_tool::ToolChoice::default(),
        keep_submodules: false,
        portable_credential_store: false,
        stale_branch_days: 90,
        worktree_archives: WorktreeArchives::default(),
        identities: Vec::<SavedIdentity>::new(),
        user_profiles: vec![UserProfile::default()],
        active_profile: 1,
        ai: crate::ai::AiSettings::default(),
        custom_commands: Vec::<crate::custom_commands::CustomCommand>::new(),
        trusted_command_files: Vec::<crate::custom_commands::TrustedFile>::new(),
        allowed_generators: Vec::<crate::git::AllowedGenerators>::new(),
        agent_writes: true,
        show_agents: false,
        context_menus: ContextMenus::default(),
        tips: true,
        seen_hints: BTreeSet::<String>::new(),
    );
    assert_eq!(UserProfile::default().id, 1);
    assert!(Settings::default().fit_visible_refs());
}

/// An empty file, or one of a version that saved fewer fields, takes the defaults for the rest.
#[test]
fn missing_fields_take_their_defaults() -> Result<(), ron::error::SpannedError> {
    assert_eq!(ron::from_str::<Settings>("()")?, Settings::default());
    let back: Settings = ron::from_str("(editor: \"vim\")")?;
    assert_eq!(
        back,
        Settings {
            editor: "vim".to_owned(),
            ..Settings::default()
        }
    );
    Ok(())
}

/// A file as an older version wrote it: identities under `profiles`, no profiles of today's
/// kind, legacy column-drag fields, a custom refs width, and a field since removed.
#[test]
fn a_file_of_an_older_version_loads_as_it_did() -> Result<(), String> {
    let mut storage = Memory::default();
    storage.set_string(
        "app",
        "(ui_scale: 1.1, refs_width: 260.0, auto_refs_width: true, last_resized: Some(Author), \
         column_push: 30.0, profiles: [(label: \"Home\", name: \"Bo\", email: \"bo@home\")], \
         a_setting_since_removed: true, diff_algorithms: {\"rust\": Patience})"
            .to_owned(),
    );
    let back: Option<Settings> = eframe::get_value(&storage, "app");
    let mut back = back.ok_or("an older settings file no longer loads")?;
    back.ensure_profile();
    let expected = Settings {
        ui_scale: 1.1,
        refs_width: 260.0,
        last_resized: Some(Bar::Author),
        column_push: 30.0,
        identities: vec![SavedIdentity {
            label: "Home".to_owned(),
            name: "Bo".to_owned(),
            email: "bo@home".to_owned(),
        }],
        diff_algorithms: BTreeMap::from([("rust".to_owned(), crate::git::DiffAlgorithm::Patience)]),
        ..Settings::default()
    };
    assert_eq!(back, expected);
    // The custom width is kept rather than fitted to the visible refs.
    assert!(!back.fit_visible_refs());
    assert_eq!(back.profile(), UserProfile::default());
    Ok(())
}
