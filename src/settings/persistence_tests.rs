//! Pins what the settings file holds: the names it saves fields under, and every field
//! surviving a save and a load.
use super::tests::Memory;
use super::*;
use crate::app_buttons::{AppButton, ButtonLayout};
use crate::repo::columns::{Bar, DescriptionSpace};
use std::collections::{BTreeMap, BTreeSet};

/// Asserts that `$changed` differs from `$fresh` in every field. The destructuring names every
/// field, so a new one fails to compile until it is listed here (and given a value below).
macro_rules! assert_every_field_differs {
    ($changed:expr, $fresh:expr; $($f:ident),* $(,)?) => {{
        let Settings { $($f),* } = $changed;
        let fresh = $fresh;
        let differs = [$((stringify!($f), $f != fresh.$f)),*];
        let unchanged: Vec<&str> = differs
            .iter()
            .filter(|(_, differs)| !differs)
            .map(|(name, _)| *name)
            .collect();
        assert!(unchanged.is_empty(), "left at their defaults: {unchanged:?}");
    }};
}

/// Settings with every field changed from its default.
fn every_field_changed() -> Settings {
    let stroke = crate::keymap::Stroke {
        key: "F".to_owned(),
        command: true,
        ctrl: false,
        alt: false,
        shift: true,
    };
    let work = UserProfile {
        id: 2,
        name: "Work".to_owned(),
        author_name: "Ann".to_owned(),
        author_email: "ann@corp".to_owned(),
        ..UserProfile::default()
    };
    Settings {
        language: "de".to_owned(),
        ui_scale: 1.25,
        key_bindings: BTreeMap::from([
            ("repo.fetch".to_owned(), vec![stroke]),
            ("repo.push".to_owned(), Vec::new()),
        ]),
        terminal_font: 14.0,
        shell: "pwsh".to_owned(),
        refs_width: 300.0,
        history_filter: crate::repo::history_filter::Rules {
            names: "bot".to_owned(),
            ..crate::repo::history_filter::Rules::empty()
        },
        auto_refs_width: false,
        branch_names_keep_end: false,
        graph_width: 120.0,
        compact_graph: true,
        graph_motion: false,
        graph_lane_walk: true,
        graph_sounds: true,
        celebration_motion: true,
        celebration_sound: true,
        author_width: 160.0,
        when_width: 90.0,
        date_width: 120.0,
        hash_width: 80.0,
        last_resized: Some(Bar::Date),
        column_push: 12.5,
        description_space: DescriptionSpace {
            viewport: 1000.0,
            width: 200.0,
            compression: Some([1.0, 2.0, 3.0, 4.0, 5.0, 6.0]),
        },
        show_author: false,
        show_when: false,
        show_date: true,
        show_hash: true,
        show_test_lane: true,
        show_deploy_markers: true,
        show_branches: false,
        show_detail: false,
        worktrees_in_same_tab: false,
        tabs_in_title_bar: false,
        history_map: HistoryMap::Small,
        button_layout: ButtonLayout {
            title_bar: Vec::new(),
            bottom_left: AppButton::ALL.to_vec(),
            bottom_right: Vec::new(),
        },
        files_as_tree: false,
        commit_files_as_tree: false,
        diff_split: true,
        diff_wrap: true,
        diff_whole_file: true,
        diff_coverage: true,
        diff_findings: true,
        diff_annotations: true,
        diff_beside_graph: true,
        diff_algorithms: BTreeMap::from([(
            "rust".to_owned(),
            crate::git::DiffAlgorithm::Histogram,
        )]),
        fold_generated: false,
        fold_patterns: "*.snap, dist/**".to_owned(),
        auto_fetch_minutes: 0,
        offline: true,
        pause_on_metered: false,
        pull_mode: crate::repo::pull::PullMode::Rebase,
        avatars: false,
        editor: "subl".to_owned(),
        notifications: false,
        keep_running_in_tray: true,
        check_updates: false,
        update_channel: match crate::update::Channel::default() {
            crate::update::Channel::Main => crate::update::Channel::Dev,
            crate::update::Channel::Dev => crate::update::Channel::Main,
        },
        download_updates: false,
        vscode_colors: false,
        theme_tweaks: crate::theme::Tweaks {
            accent: Some([200, 40, 120]),
            roundness: 0.5,
            lanes: crate::theme::LaneColors::Classic,
        },
        mergiraf: false,
        diff_tool: crate::git::external_tool::ToolChoice {
            preset: Some(crate::git::external_tool::Preset::Meld),
            program: String::new(),
        },
        merge_tool: crate::git::external_tool::ToolChoice {
            preset: None,
            program: "/opt/merge".to_owned(),
        },
        keep_submodules: true,
        portable_credential_store: true,
        stale_branch_days: 30,
        worktree_archives: WorktreeArchives {
            location: "/srv/archives".to_owned(),
            limit_mib: 512,
            auto_restore: true,
        },
        identities: vec![SavedIdentity {
            label: "Work".to_owned(),
            name: "Ann".to_owned(),
            email: "ann@corp".to_owned(),
        }],
        user_profiles: vec![UserProfile::default(), work],
        active_profile: 2,
        ai: crate::ai::AiSettings {
            tool: crate::ai::AiTool::Custom,
            custom_command: "llm -m local".to_owned(),
            commit_prompt: "commit".to_owned(),
            review_prompt: "review".to_owned(),
            max_diff_kb: 128,
        },
        custom_commands: vec![crate::custom_commands::CustomCommand {
            name: "Say hi".to_owned(),
            command: "echo hi".to_owned(),
            ..Default::default()
        }],
        trusted_command_files: vec![crate::custom_commands::TrustedFile {
            repo: "/src/app".to_owned(),
            digest: "00ff".to_owned(),
        }],
        allowed_generators: vec![crate::git::AllowedGenerators {
            repo: "/src/app".to_owned(),
            digest: "11ee".to_owned(),
        }],
        agent_writes: false,
        show_agents: true,
        context_menus: ContextMenus {
            diagnostics: true,
            surgery: true,
            rehearsal: true,
            release: true,
        },
        tips: false,
        seen_hints: BTreeSet::from(["intro".to_owned()]),
    }
}

#[test]
fn the_fixture_changes_every_field() {
    assert_every_field_differs!(every_field_changed(), Settings::default();
        language, ui_scale, key_bindings, terminal_font, shell, refs_width, history_filter,
        auto_refs_width, branch_names_keep_end, graph_width, compact_graph, graph_motion,
        graph_lane_walk, graph_sounds, celebration_motion, celebration_sound, author_width,
        when_width, date_width, hash_width, last_resized, column_push, description_space,
        show_author, show_when, show_date, show_hash, show_test_lane, show_deploy_markers,
        show_branches, show_detail, worktrees_in_same_tab, tabs_in_title_bar, history_map,
        button_layout, files_as_tree, commit_files_as_tree, diff_split, diff_wrap, diff_whole_file,
        diff_coverage, diff_findings, diff_annotations, diff_beside_graph, diff_algorithms,
        fold_generated, fold_patterns,
        auto_fetch_minutes, offline, pause_on_metered, pull_mode, avatars, editor, notifications,
        keep_running_in_tray, check_updates, update_channel, download_updates, vscode_colors,
        theme_tweaks, mergiraf, diff_tool, merge_tool, keep_submodules, portable_credential_store,
        stale_branch_days, worktree_archives, identities, user_profiles, active_profile, ai,
        custom_commands, trusted_command_files, allowed_generators, agent_writes, show_agents,
        context_menus, tips, seen_hints,
    );
}

#[test]
fn every_field_survives_a_save_and_a_load() {
    let changed = every_field_changed();
    let mut storage = Memory::default();
    eframe::set_value(&mut storage, "settings", &changed);
    let back: Option<Settings> = eframe::get_value(&storage, "settings");
    assert_eq!(back, Some(changed));
}

/// The names of the saved fields, as a file holds them.
const SAVED_NAMES: &str = "\
    language ui_scale key_bindings terminal_font shell refs_width history_filter auto_refs_width \
    branch_names_keep_end graph_width compact_graph graph_motion graph_lane_walk graph_sounds \
    celebration_motion celebration_sound author_width when_width date_width hash_width \
    last_resized column_push description_space show_author show_when show_date show_hash \
    show_test_lane show_deploy_markers show_branches show_detail worktrees_in_same_tab \
    tabs_in_title_bar history_map button_layout files_as_tree commit_files_as_tree diff_split \
    diff_wrap diff_whole_file diff_coverage diff_findings diff_annotations \
    diff_beside_graph diff_algorithms fold_generated \
    fold_patterns auto_fetch_minutes offline pause_on_metered pull_mode avatars editor \
    notifications keep_running_in_tray check_updates update_channel download_updates vscode_colors \
    theme_tweaks mergiraf diff_tool merge_tool keep_submodules portable_credential_store \
    stale_branch_days worktree_archives profiles user_profiles active_profile ai custom_commands \
    trusted_command_files allowed_generators agent_writes show_agents context_menus tips \
    seen_hints";

/// The names fields are saved under; a rename would lose what older files hold. (`identities`
/// is saved as `profiles`, as it was before profiles were what they are now.)
#[test]
fn fields_are_saved_under_their_names() -> Result<(), Box<dyn std::error::Error>> {
    let saved = ron::ser::to_string(&every_field_changed())?;
    let ron::Value::Map(map) = ron::from_str::<ron::Value>(&saved)? else {
        return Err("settings are not saved as a struct".into());
    };
    let names: Vec<String> = map
        .keys()
        .map(|k| match k {
            ron::Value::String(s) => s.clone(),
            other => format!("{other:?}"),
        })
        .collect();
    let mut expected: Vec<&str> = SAVED_NAMES.split_whitespace().collect();
    expected.sort_unstable();
    assert_eq!(names, expected);
    Ok(())
}
