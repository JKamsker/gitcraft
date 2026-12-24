"""Small adversarial fixtures for the lexical survey; no third-party dependencies."""

import unittest
import subprocess
import sys
import tempfile
from pathlib import Path
from unittest.mock import patch

import json

from architecture import (block_end, changed_paths, deltas, first_parent_commits, history, locate, mask, named_fields,
                          report, results, source_metrics, sources_at)
from rust_modules import implied_place, module_tree, test_spans

TAB = "pub struct RepoTab {\n    path: String,\n}\n"
TAB_IMPL = ("impl RepoTab {\n    pub fn new_deferred() -> Self {\n        Self { path: String::new() }\n"
            "    }\n    pub(crate) fn apply(&mut self, action: Action) {}\n}\n")
ACTION = "pub(crate) enum Action {\n    Select(usize),\n    Reload,\n}\n"


class MetricsTests(unittest.TestCase):
    def test_locate_fails_on_missing_or_ambiguous_owners(self):
        with self.assertRaisesRegex(ValueError, "one repo_tab_fields declaration; found 0"):
            locate({"src/repo/mod.rs": mask(TAB_IMPL + ACTION)})
        with self.assertRaisesRegex(ValueError, "one repo_tab_fields declaration; found 2"):
            locate({"src/repo/mod.rs": mask(TAB + TAB_IMPL + ACTION), "src/repo/model.rs": mask(TAB)})
        with self.assertRaisesRegex(ValueError, "one dispatcher declaration; found 2"):
            locate({"src/repo/mod.rs": mask(TAB + TAB_IMPL + ACTION),
                    "src/repo/apply.rs": mask("impl super::RepoTab { fn apply(&mut self) {} }\n")})
        # Two Action enums equally near RepoTab cannot be told apart.
        with self.assertRaisesRegex(ValueError, "one Action enum nearest src/repo/mod.rs; found 2"):
            locate({"src/repo/mod.rs": mask(TAB + TAB_IMPL),
                    "src/repo/a.rs": mask(ACTION), "src/repo/b.rs": mask(ACTION)})

    def test_locate_follows_declarations_by_name_and_owner(self):
        central = locate({
            "src/repo/tab_owner/model.rs": mask(TAB),
            # Methods of other types and functions nested in RepoTab methods are not central.
            "src/repo/tab_owner/construction.rs": mask(
                "impl Other { fn apply(&self) {} fn new_deferred() {} }\n"
                "impl super::RepoTab {\n    fn helper() {\n        fn apply() {}\n    }\n"
                "    pub fn new_deferred() -> Self {\n        todo!()\n    }\n}\n"),
            "src/repo/apply.rs": mask("impl RepoTab {\n    // fn apply() {}\n"
                                      "    pub(crate) fn apply(&mut self) {\n    }\n}\n"),
            # Visible Action enums elsewhere (e.g. the tray's) are farther from RepoTab.
            "src/tray/mod.rs": mask(ACTION),
            "src/repo/actions.rs": mask("enum Earlier {\n    Decoy,\n}\n" + ACTION),
        })
        self.assertEqual({kind: (path, decl["line"]) for kind, (path, decl) in central.items()}, {
            "repo_tab_fields": ("src/repo/tab_owner/model.rs", 1),
            "constructor": ("src/repo/tab_owner/construction.rs", 6),
            "action": ("src/repo/actions.rs", 4),
            "dispatcher": ("src/repo/apply.rs", 3),
        })

    def test_literals_comments_lifetimes_and_nested_blocks(self):
        source = '''
// fn misleading() { if true {} }
/* nested /* fn bad() {} */ comment */
fn actual<'a>(s: &'a str) -> &'a str {
    let a = r##" } fn fake() { // "# still string "##;
    let b = "escaped \\" } fn fake() {}";
    let c = b'{';
    let d = '\\u{1f600}';
    if s.is_empty() { return "}"; }
    s
}
'''
        masked = mask(source)
        self.assertEqual(len(masked), len(source))
        self.assertEqual(masked.count("\n"), source.count("\n"))
        _, functions, _ = source_metrics("fixture.rs", source)
        self.assertEqual([f["name"] for f in functions], ["actual"])
        self.assertEqual(functions[0]["branch_tokens"], 1)
        self.assertEqual(functions[0]["lines"], 8)

    def test_a_quote_ending_a_comment_and_an_array_in_a_signature(self):
        source = 'fn a() {} // the "end"\nfn b(size: [u8; 4]) -> [u8; 2] {\n    0\n}\nfn c(); // "\nfn d() {}\n'
        metrics = source_metrics("src/x.rs", source)[1]
        self.assertEqual([(f["name"], f["lines"]) for f in metrics], [("a", 1), ("b", 3), ("d", 1)])

    def test_trait_methods_and_named_fields(self):
        source = '''
trait T { fn declaration(&self); fn implemented(&self) { if true {} } }
pub struct State<'a> {
    #[allow(dead_code)]
    field: Vec<(String, usize)>,
    pub(crate) callback: fn() -> bool,
    reference: &'a str,
}
'''
        _, functions, structs = source_metrics("fixture.rs", source)
        self.assertEqual([f["name"] for f in functions], ["implemented"])
        self.assertEqual(structs[0]["fields"], ["field", "callback", "reference"])

    def test_nested_field_types_are_not_struct_fields(self):
        self.assertEqual(named_fields('''
    value: Something<{
        nested: false
    }>,
    after: bool,
'''), ["value", "after"])


class GitMetricsTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.git("init", "-q")
        self.git("config", "user.name", "Architecture fixture")
        self.git("config", "user.email", "fixture@example.invalid")
        self.git("config", "commit.gpgsign", "false")

    def git(self, *args, input=None):
        return subprocess.check_output(["git", "-C", str(self.root), *args], input=input)

    def commit(self):
        self.git("add", ".")
        self.git("commit", "-qm", "fixture")

    def test_history_pins_rename_algorithm_and_path_quoting(self):
        path = self.root / "before ü.rs"
        path.write_text("\n".join(f"line {i}" for i in range(100)) + "\n")
        self.commit()
        path.rename(self.root / "after ü.rs")
        self.commit()
        with patch("architecture.git", side_effect=self.git):
            self.git("config", "diff.renames", "true")
            self.git("config", "diff.algorithm", "histogram")
            self.git("config", "core.quotePath", "false")
            before = history("HEAD", 1)
            self.git("config", "diff.renames", "false")
            self.git("config", "diff.algorithm", "patience")
            self.git("config", "core.quotePath", "true")
            after = history("HEAD", 1)
        self.assertEqual(before, after)
        self.assertEqual(len(after["files"]), 2)
        self.assertEqual(sum(f["added"] for f in after["files"].values()), 100)
        self.assertEqual(sum(f["deleted"] for f in after["files"].values()), 100)

    def test_a_history_cut_off_by_a_shallow_clone_is_refused(self):
        for n in range(3):
            (self.root / "a.rs").write_text(f"// {n}\n")
            self.commit()
        clone = self.root / "shallow"
        self.git("clone", "-q", "--depth", "2", self.root.as_uri(), str(clone))
        with patch("architecture.git", side_effect=lambda *args, **_: self.git("-C", str(clone), *args)):
            self.assertEqual(len(first_parent_commits("HEAD", 1)), 1)
            with self.assertRaises(SystemExit):
                first_parent_commits("HEAD", 2)

    def test_sources_are_raw_tracked_blobs_despite_export_attributes(self):
        src = self.root / "src"
        src.mkdir()
        (src / "hidden.rs").write_text("fn hidden() {}\n")
        (src / "subst.rs").write_text('// $Format:%H$\nfn raw() {}\n')
        (src / "spaces ü.rs").write_text("fn spaced() {}\n")
        (self.root / ".gitattributes").write_text("src/hidden.rs export-ignore\nsrc/subst.rs export-subst\n")
        self.commit()
        (src / "hidden.rs").write_text("uncommitted replacement")
        with patch("architecture.git", side_effect=self.git):
            result = sources_at("HEAD")
        self.assertEqual(result["src/hidden.rs"], "fn hidden() {}\n")
        self.assertIn("$Format:%H$", result["src/subst.rs"])
        self.assertEqual(result["src/spaces ü.rs"], "fn spaced() {}\n")

    def test_report_selects_action_by_name_after_another_enum(self):
        repo = self.root / "src/repo"
        repo.mkdir(parents=True)
        (repo / "mod.rs").write_text('''
pub struct RepoTab {
    path: String,
}
impl RepoTab {
    pub fn new_deferred() -> Self { Self { path: String::new() } }
}
''')
        (repo / "apply.rs").write_text("impl RepoTab { fn apply(&mut self) {} }\n")
        (repo / "actions.rs").write_text('''
enum Earlier {
    Decoy,
}
pub(crate) enum Action {
    Select(usize),
    Reload,
}
enum Later {
    AnotherDecoy,
}
''')
        self.commit()
        with patch("architecture.git", side_effect=self.git):
            result = report("HEAD", 1)
        self.assertEqual(result["root_action_variants"], ["Select", "Reload"])
        self.assertEqual(result["summary"]["root_action_variants"], 2)

        # PR #200 moved ownership out of mod.rs. Survey both layouts so old
        # baselines remain reproducible and current candidates don't crash.
        owner = repo / "tab_owner"
        owner.mkdir()
        (owner / "model.rs").write_text("pub struct RepoTab {\n    path: String,\n}\n")
        (owner / "construction.rs").write_text(
            "impl RepoTab { pub fn new_deferred() -> Self { Self { path: String::new() } } }\n")
        (repo / "mod.rs").write_text("mod tab_owner;\n")
        self.commit()
        with patch("architecture.git", side_effect=self.git):
            moved = report("HEAD", 1)
        for key in ("repo_tab_fields", "constructor_lines", "dispatcher_lines", "root_action_variants"):
            self.assertEqual(moved["summary"][key], result["summary"][key])
        self.assertEqual(moved["central_declarations"]["constructor"]["path"],
                         "src/repo/tab_owner/construction.rs")
        amplification = moved["change_amplification"]
        self.assertEqual(amplification["locations"]["repo_tab_fields"],
                         ["src/repo/tab_owner/model.rs", "src/repo/mod.rs"])
        self.assertEqual(amplification["overall"]["touches"],
                         {"repo_tab_fields": 1, "constructor": 1, "action": 0, "dispatcher": 0, "any": 1})
        self.assertEqual(moved["fitness"], {})

    def write(self, files):
        for name, text in files.items():
            path = self.root / name
            if text is None:
                path.unlink()
                continue
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text)
        self.git("add", "-A")
        self.git("commit", "-qm", "fixture")
        return self.git("rev-parse", "HEAD").decode().strip()

    def amplification(self, windows=1):
        with patch("architecture.git", side_effect=self.git):
            self.full = report("HEAD", 50, windows)
        return self.full["change_amplification"]

    def test_amplification_follows_moves_and_counts_only_declaration_lines(self):
        unrelated = "fn unrelated() {\n    let a = 1;\n}\n"
        touched = {}
        touched[self.write({
            "src/repo/mod.rs": TAB + TAB_IMPL + ACTION + unrelated,
            "src/tray/mod.rs": ACTION,
        })] = ["repo_tab_fields", "constructor", "action", "dispatcher"]
        touched[self.write({"src/repo/mod.rs": TAB.replace("path: String,", "path: String,\n    name: String,")
                            + TAB_IMPL + ACTION + unrelated})] = ["repo_tab_fields"]
        # Outside every central span, including lines that look like diff headers.
        base = TAB.replace("path: String,", "path: String,\n    name: String,") + TAB_IMPL + ACTION
        touched[self.write({"src/repo/mod.rs": base + unrelated.replace("    let a = 1;", "-- a/x.rs\n++ b/y.rs"),
                            "src/tray/mod.rs": ACTION.replace("Reload", "Quit"),
                            "README.md": "docs only\n"})] = []
        # RepoTab, its constructor and Action move out of mod.rs (Action to a quoted path).
        moved_tab = TAB.replace("path: String,", "path: String,\n    name: String,")
        touched[self.write({
            "src/repo/mod.rs": "mod tab_owner;\n" + unrelated,
            "src/repo/tab_owner/model.rs": moved_tab,
            "src/repo/tab_owner/construction.rs": TAB_IMPL.replace("RepoTab", "super::RepoTab", 1),
            "src/repo/act ü.rs": ACTION,
        })] = ["repo_tab_fields", "constructor", "action", "dispatcher"]
        touched[self.write({"src/repo/act ü.rs": ACTION.replace("Reload,", "Reload,\n    Close,")})] = ["action"]
        touched[self.write({"src/repo/tab_owner/model.rs": moved_tab + "\nfn after() {}\n",
                            "src/repo/apply.rs": "fn decoy() {}\n"})] = []
        # A merge counts once, as its first-parent diff; the side commit is outside the survey.
        self.git("checkout", "-qb", "side")
        self.write({"src/repo/tab_owner/construction.rs":
                    TAB_IMPL.replace("RepoTab", "super::RepoTab", 1).replace("String::new()", "\"x\".into()")})
        self.git("checkout", "-q", "-")
        self.git("merge", "-q", "--no-ff", "-m", "merge", "side")
        touched[self.git("rev-parse", "HEAD").decode().strip()] = ["constructor"]

        result = self.amplification()
        expected = {commit: kinds for commit, kinds in touched.items() if kinds}
        self.assertEqual(result["touching_commits"], expected)
        self.assertEqual(result["locations"], {
            "repo_tab_fields": ["src/repo/tab_owner/model.rs", "src/repo/mod.rs"],
            "constructor": ["src/repo/tab_owner/construction.rs", "src/repo/mod.rs"],
            "action": ["src/repo/act ü.rs", "src/repo/mod.rs"],
            "dispatcher": ["src/repo/tab_owner/construction.rs", "src/repo/mod.rs"],
        })
        self.assertEqual(result["overall"]["commits"], 7)
        self.assertEqual(result["overall"]["touches"],
                         {"repo_tab_fields": 3, "constructor": 3, "action": 3, "dispatcher": 2, "any": 5})
        self.assertEqual(result["overall"]["shares"]["any"], round(5 / 7, 4))
        churn = results(self.full)["history_window"]["central_files"]
        self.assertEqual(churn["src/repo/act ü.rs"], {"commits": 2, "added": 5, "deleted": 0})
        self.assertEqual(churn["src/repo/mod.rs"]["commits"], 4)

        # Equal windows, newest first; the oldest remainder is left out.
        windows = self.amplification(windows=2)
        self.assertEqual(windows["window_commits"], 3)
        self.assertEqual([w["touches"]["any"] for w in windows["windows"]], [2, 2])
        self.assertEqual(windows["windows"][0]["newest"], list(touched)[-1])
        self.assertEqual(windows["windows"][1]["oldest"], list(touched)[-6])

        # Local diff configuration cannot change the result.
        for key, value in (("diff.noprefix", "true"), ("diff.renames", "copies"),
                           ("diff.algorithm", "histogram"), ("core.quotePath", "false")):
            self.git("config", key, value)
        self.assertEqual(self.amplification(), result)

    def test_amplification_only_follows_declarations_that_moved(self):
        # The tray's Action is edited alongside the root's creation; it did not move there.
        self.write({"src/tray/mod.rs": ACTION})
        self.write({"src/tray/mod.rs": ACTION.replace("Reload", "Quit")})
        created = self.write({"src/repo/mod.rs": TAB + TAB_IMPL + ACTION,
                              "src/tray/mod.rs": ACTION.replace("Reload", "Show")})
        result = self.amplification()
        self.assertEqual(result["touching_commits"],
                         {created: ["repo_tab_fields", "constructor", "action", "dispatcher"]})
        self.assertEqual(result["locations"]["action"], ["src/repo/mod.rs"])

    def test_amplification_rejects_equally_near_move_sources(self):
        self.write({"src/repo/mod.rs": TAB + TAB_IMPL, "src/repo/a.rs": ACTION,
                    "src/repo/z.rs": ACTION})
        moved = self.write({"src/repo/a.rs": None, "src/repo/z.rs": None,
                            "src/repo/actions.rs": ACTION})
        with self.assertRaisesRegex(ValueError, f"{moved}: action at src/repo/actions.rs moved from one of"):
            self.amplification()

    def test_fitness_counts_results_and_deltas_against_previous_results(self):
        self.write({"src/repo/mod.rs": TAB + TAB_IMPL + ACTION})
        commit = self.write({
            "src/repo/mod.rs": TAB.replace("path: String,", "path: String,\n    name: String,") + TAB_IMPL + ACTION,
            "ci/arch-fitness/baseline.json": json.dumps({"repo_tab_mutations": [
                {"domain": "agents", "field": "busy_op"}, {"domain": "diff", "field": "status"}]}),
        })
        measured = self.root / "fitness.json"
        measured.write_text(json.dumps({
            "source": {"revision": commit}, "summary": {"repo_tab_fields": 2},
            "repo_tab": {"cross_mutations": [{"domain": "agents", "field": "busy_op", "count": 3},
                                             {"domain": "agents", "field": "status", "count": 1}]},
        }))
        with patch("architecture.git", side_effect=self.git):
            result = report("HEAD", 2, 1, measured)
            with self.assertRaisesRegex(ValueError, "measures"):
                report("HEAD~1", 2, 1, measured)
        self.assertEqual(result["fitness"], {
            "baseline_cross_feature_mutations": 2, "cross_feature_mutations": 2,
            "cross_feature_mutation_sites": 4, "mutating_domains": 1, "repo_tab_fields": 2,
        })

        # Schema 1 results kept the summary as "after"; new metrics have no "before".
        legacy = {"source_revision": "old", "after": {**result["summary"], "repo_tab_fields": 5}}
        compared = deltas(legacy, result)
        self.assertEqual(compared["revision"], "old")
        self.assertEqual(compared["metrics"]["repo_tab_fields"], {"before": 5, "after": 2, "delta": -3})
        self.assertEqual(compared["metrics"]["fitness_cross_feature_mutation_sites"],
                         {"before": None, "after": 4, "delta": None})

        summary = results(result, compared)
        self.assertEqual(summary["compare"], compared)
        self.assertEqual(summary["source_revision"], commit)
        self.assertEqual(list(summary["history_window"]["central_files"]), ["src/repo/mod.rs"])
        self.assertEqual(summary["history_window"]["central_files"]["src/repo/mod.rs"]["commits"], 2)
        again = deltas(summary, result)
        self.assertEqual(again["revision"], commit)
        self.assertEqual({m["delta"] for m in again["metrics"].values()}, {0})
        self.assertEqual(again["metrics"]["share_touching_repo_tab_fields"]["after"], 1.0)

    def test_cli_compares_against_the_results_file_it_replaces(self):
        self.write({"src/repo/mod.rs": TAB + TAB_IMPL + ACTION})
        saved = self.root / "results.json"
        saved.write_text(json.dumps({"source_revision": "old", "after": {"repo_tab_fields": 3}}))
        script = Path(__file__).with_name("architecture.py")
        out = subprocess.run([sys.executable, str(script), "--commits", "5", "--results", str(saved),
                              "--compare", str(saved)], cwd=self.root, check=True,
                             capture_output=True, text=True).stdout
        written = json.loads(saved.read_text())
        self.assertEqual(written["schema"], 3)
        self.assertEqual(written["compare"], json.loads(out))
        self.assertEqual(written["compare"]["metrics"]["repo_tab_fields"],
                         {"before": 3, "after": 1, "delta": -2})
        self.assertEqual(written["change_amplification"]["overall"]["touches"]["any"], 1)

    def test_a_merge_changes_what_it_brings_to_its_first_parent(self):
        self.write({"src/lib.rs": "mod a;\n"})
        self.git("checkout", "-qb", "side")
        self.write({"src/a.rs": "fn a() {}\n"})
        self.git("checkout", "-q", "-")
        parent = self.write({"src/b.rs": "fn b() {}\n"})
        self.git("merge", "-q", "--no-ff", "-m", "merge", "side")
        merge = self.git("rev-parse", "HEAD").decode().strip()
        with patch("architecture.git", side_effect=self.git):
            self.assertEqual(first_parent_commits("HEAD", 1), [(merge, parent)])
            self.assertEqual(changed_paths([(merge, parent)]), {merge: ["src/a.rs"]})

    def test_isolated_feature_changes_and_function_trend(self):
        policy = {
            "crates": [{"name": "gitcraft", "root": "src/lib.rs"},
                       {"name": "gitcraft_os", "root": "crates/os/src/lib.rs", "domain": "os"}],
            "domains": {
                "repo-core": {"layer": "coordinator", "modules": ["=gitcraft::repo", "gitcraft::repo::apply",
                                                                  "gitcraft::repo::model"]},
                "diff": {"layer": "features", "modules": ["gitcraft::repo::diff"]},
                "sync": {"layer": "features", "modules": ["gitcraft::repo::push"]},
                "git": {"layer": "services", "modules": ["gitcraft::git"]},
            },
        }
        long_test = "#[cfg(test)]\nmod tests {\n    fn slow() {\n" + "        step();\n" * 210 + "    }\n}\n"
        self.write({
            "ci/arch-fitness/policy.json": json.dumps(policy),
            "src/lib.rs": "mod repo;\nmod git;\n",
            "src/git.rs": "fn git() {}\n",
            "crates/os/src/lib.rs": "fn os() {}\n",
            "src/repo/mod.rs": "mod apply;\nmod diff;\nmod push;\n#[path = \"owner/model.rs\"]\nmod model;\n" + ACTION,
            "src/repo/owner/model.rs": TAB,
            "src/repo/apply.rs": TAB_IMPL,
            "src/repo/diff.rs": "fn show() {}\n" + long_test,
            "src/repo/push.rs": "#[cfg(test)]\nmod checks;\nfn push() {}\n",
            "src/repo/push/checks.rs": "fn helper() {}\n",
        })
        confined = self.write({"src/repo/diff.rs": "fn show() {\n" + "    row();\n" * 120 + "}\n" + long_test,
                               "src/repo/push/checks.rs": "fn helper() { let _ = 1; }\n",  # a test file
                               "locales/en.ftl": "row = Row\n"})
        spread = self.write({"src/repo/push.rs": "#[cfg(test)]\nmod checks;\nfn push() { apply(); }\n",
                             "src/repo/owner/model.rs": TAB + "fn after() {}\n",
                             "crates/os/src/lib.rs": "fn os() { let _ = 1; }\n"})
        self.write({"src/git.rs": "fn git() { let _ = 1; }\n"})  # no feature
        sweep = self.write({"src/repo/push.rs": "#[cfg(test)]\nmod checks;\nfn push() {}\n",
                            "src/repo/diff.rs": "fn show() {}\n" + long_test})
        with patch("architecture.git", side_effect=self.git):
            result = report("HEAD", 4, 2)
        isolation = result["feature_isolation"]
        self.assertEqual(isolation["changes"], {
            confined: {"features": ["diff"], "files": 3, "production_files": 1, "outside_files": 0},
            spread: {"features": ["sync"], "files": 3, "production_files": 3, "outside_files": 2},
            sweep: {"features": ["diff", "sync"], "files": 2, "production_files": 2},
        })
        overall = {key: value for key, value in isolation["overall"].items() if key not in ("newest", "oldest")}
        self.assertEqual(overall, {
            "commits": 4, "feature_changes": 3, "isolated": 2, "isolated_share": 0.6667, "median_files": 3.0,
            "median_production_files": 2.0, "median_outside_files": 1.0, "confined": 1, "confined_share": 0.5,
        })
        self.assertEqual([w["isolated"] for w in isolation["windows"]], [0, 2])
        self.assertIsNone(isolation["windows"][0]["median_files"])

        trend = result["function_trend"]
        self.assertEqual([point["revision"] for point in trend],
                         [sweep, spread, confined])
        # show() was 122 lines after the confined change; the long test never counts as production.
        self.assertEqual([point["production"]["over_100"] for point in trend], [0, 1, 1])
        self.assertEqual([point["production"]["largest"] for point in trend], [3, 122, 122])
        self.assertEqual([point["test"]["over_200"] for point in trend], [1, 1, 1])

        summary = results(result)
        self.assertNotIn("changes", summary["feature_isolation"])
        compared = deltas({"source_revision": "old", "summary": {}}, summary)["metrics"]
        self.assertEqual(compared["isolation_median_outside_files"], {"before": None, "after": 1.0, "delta": None})
        self.assertEqual(compared["production_function_over_100"]["after"], 0)

        # A revision without the policy has no such sections unless one is passed.
        self.write({"ci/arch-fitness/policy.json": None})
        saved = self.root / "policy.json"
        saved.write_text(json.dumps(policy))
        with patch("architecture.git", side_effect=self.git):
            self.assertNotIn("feature_isolation", report("HEAD", 4, 2))
            self.assertEqual(report("HEAD", 4, 2, policy_path=saved)["feature_isolation"]["overall"]["isolated"], 1)


class ModuleTests(unittest.TestCase):
    def test_tree_follows_paths_includes_and_test_modules(self):
        sources = {
            "src/lib.rs": "// mod ghost;\nmod a;\nmod flat;\n#[cfg(lab)]\nmod rig;\n#[cfg(not(lab))]\nmod plain;\n#[cfg(any(test, unix))]\nmod either;\n"
                          "#[cfg(not(test))]\npub(crate) mod live;\n",
            "src/a/mod.rs": '#[cfg(test)]\n#[path = "../shared/checks.rs"]\nmod checks;\n'
                            '#[path = "seams/b.rs"]\npub mod b;\n#[cfg(all(test, unix))]\nmod unix;\n',
            "src/a/seams/b.rs": "mod c;\n",
            "src/a/seams/c.rs": "",
            "src/a/seams/b/c.rs": "",
            "src/a/unix.rs": "",
            "src/shared/checks.rs": 'include!("cases.rs");\nmod deep;\n',
            "src/shared/cases.rs": "",
            "src/shared/deep.rs": "",
            "src/shared/checks/deep.rs": "",
            "src/flat.rs": '#[cfg(test)]\nmod inner {\n    #[path = "x.rs"]\n    mod x;\n    mod more { mod y; }\n'
                           '    include!("flat/listed.rs");\n}\nmod after;\n',
            "src/flat/inner/x.rs": "",
            "src/flat/inner/more/y.rs": "",
            "src/flat/listed.rs": "",
            "src/flat/after.rs": "",
            "src/rig.rs": "",
            "src/plain.rs": "",
            "src/either.rs": "",
            "src/live.rs": "",
            "src/ghost.rs": "",
        }
        codes = {path: mask(source) for path, source in sources.items()}
        places = module_tree(sources, codes, [{"name": "gitcraft", "root": "src/lib.rs", "cfg": {"lab": False}},
                                              {"name": "absent", "root": "tests/*.rs", "test": True}],
                             block_end)
        self.assertEqual({path: tuple(place) for path, place in places.items()}, {
            "src/lib.rs": ("gitcraft", False),
            "src/a/mod.rs": ("gitcraft::a", False),
            "src/a/seams/b.rs": ("gitcraft::a::b", False),
            "src/a/seams/c.rs": ("gitcraft::a::b::c", False),
            "src/a/unix.rs": ("gitcraft::a::unix", True),
            "src/shared/checks.rs": ("gitcraft::a::checks", True),
            "src/shared/cases.rs": ("gitcraft::a::checks", True),
            "src/shared/deep.rs": ("gitcraft::a::checks::deep", True),
            "src/flat.rs": ("gitcraft::flat", False),
            "src/flat/inner/x.rs": ("gitcraft::flat::inner::x", True),
            "src/flat/inner/more/y.rs": ("gitcraft::flat::inner::more::y", True),
            "src/flat/listed.rs": ("gitcraft::flat::inner", True),
            "src/flat/after.rs": ("gitcraft::flat::after", False),
            "src/plain.rs": ("gitcraft::plain", False),
            "src/either.rs": ("gitcraft::either", False),
            "src/live.rs": ("gitcraft::live", False),
        })

    def test_items_only_a_test_build_has_are_test_code(self):
        source = """
fn live(size: [u8; 4]) { fn nested() {} }
#[cfg(all(test, unix))]
pub(crate) fn helper<T>(size: [u8; 4], run: impl Fn() -> T) -> T { fn inner() {} run() }
#[test]
#[cfg(unix)]
fn checks() {}
#[cfg(test)]
impl Live { fn seen(&self) {} }
#[cfg(test)]
use other::{a, b};
#[cfg(any(test, unix))]
fn either() {}
struct Kept { #[cfg(test)] count: usize, }
fn last() {}
"""
        code = mask(source)
        spans = test_spans(code, block_end)
        found = {name: any(start <= code.index(f"fn {name}") < end for start, end in spans)
                 for name in ("live", "nested", "helper", "inner", "checks", "seen", "either", "last")}
        self.assertEqual({name for name, test in found.items() if test}, {"helper", "inner", "checks", "seen"})

    def test_vanished_files_get_the_module_their_name_implies(self):
        for path, place in {
            "src/repo/stash.rs": ("gitcraft::repo::stash", False),
            "src/repo/mod.rs": ("gitcraft::repo", False),
            "src/repo/stash_tests.rs": ("gitcraft::repo::stash_tests", True),
            "src/repo/tests/undo.rs": ("gitcraft::repo::tests::undo", True),
            "src/repo/test_lane/dot.rs": ("gitcraft::repo::test_lane::dot", False),
            "crates/gone/src/lib.rs": (None, False),
        }.items():
            self.assertEqual(tuple(implied_place(path)), place)


if __name__ == "__main__":
    unittest.main()
