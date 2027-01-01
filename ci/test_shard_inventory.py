"""Compiled-inventory compatibility checks; no Rust tests execute here."""
import importlib.util
from collections import Counter
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("shards", Path(__file__).with_name("test-shards.py"))
shards = importlib.util.module_from_spec(spec)
spec.loader.exec_module(shards)


class MigrationTests(unittest.TestCase):
    def test_missing_duplicate_stale_and_incomplete_inventory_fail(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "renames.md"
            path.write_text("| `old::test` | `new::test` |\n")
            for inventory in [Counter(), Counter({"new::test": 2}),
                              Counter({"old::test": 1, "new::test": 1})]:
                with self.assertRaises(RuntimeError):
                    shards.verify_renamed_tests(inventory, [(path, 1)])
            with self.assertRaises(RuntimeError):
                shards.verify_renamed_tests(Counter({"new::test": 1}), [(path, 2)])
            shards.verify_renamed_tests(Counter({"new::test": 1}), [(path, 1)])
            shards.verify_renamed_tests(Counter(), [(path, 1)], {"new::test"})
            with self.assertRaises(RuntimeError):
                shards.verify_renamed_tests(Counter({"new::test": 1}), [(path, 1)], {"new::test"})


# Formerly isolated or serial; their causes are fixed (docs/ci.md, Isolated and serial
# Windows tests), so each must run in the parallel process of its shard.
RETURNED = {
    "repo-d-f": [
        "repo::drag_drop::tests::a_commit_dropped_on_another_of_the_branch_is_squashed_into_it",
        "repo::file_comparison::tests::actual_lens_boundary_buttons_stage_and_unstage_the_displayed_snapshot",
    ],
    "repo-q-r": [
        "repo::reflog::tests::closing_the_view_stops_its_scan",
        "repo::reflog::tests::a_commit_lost_in_the_terminal_comes_back_as_a_branch",
        "repo::rehearse::tests::applying_does_it_for_real_and_it_can_be_undone",
    ],
    "repo-s": ["repo::stack::tests::undoing_a_rebase_that_updated_dependent_branches_puts_them_back"],
    "repo-rest": ["repo::tests::the_command_line_opens_a_file_s_blame_at_a_line"],
    "repo-g-m": [
        "standalone::model::tests::binary_whole_side_choices_preserve_bytes_and_stale_inputs_refuse_save",
        "standalone::save::tests::native_windows_dacl_only_tightening_at_save_boundaries_never_reports_success",
        "parallel_bisect::tests::finds_the_first_bad_commit_with_any_parallelism",
        "app::palette::tests::thousands_of_branches_open_and_filter_quickly",
    ],
}
# Tests that start the PowerShell reference reader (Windows only).
SERIAL = [
    "standalone::windows_metadata::native_equivalence_tests::"
    "native_copies_reproduce_every_fixture_policy_as_the_helper_reads_it",
    "standalone::windows_metadata::native_refusal_tests::"
    "named_data_streams_are_refused_like_the_helper_refuses_them",
]
NAMES = ["git::apple::test", "git::zebra::test", "repo::apple::test", "repo::delta::test",
         "repo::golf::test", "repo::november::test", "repo::quebec::test", "repo::stack::other",
         "repo::zebra::test", "app::test", "parallel_bisect::tests::other",
         "resolver::park::tests::other", "resolver::other", "repo::resolver::other", "standalone::other", "standalone::windows_metadata::tests::other",
         *[name for names in RETURNED.values() for name in names], *SERIAL]


def libtest(names):
    """libtest's selection: any include substring (all without one), no --skip substring."""
    def inventory(binaries, filters):
        includes, excludes, exact = [], [], "--exact" in filters
        iterator = iter(filters)
        for value in iterator:
            if value == "--skip":
                excludes.append(next(iterator))
            elif value != "--exact":
                includes.append(value)
        matches = (lambda name, part: name == part) if exact else (lambda name, part: part in name)
        return Counter({name: 1 for name in names
                        if (not includes or any(matches(name, part) for part in includes))
                        and not any(part in name for part in excludes)})
    return inventory


class BalancedPartitionTests(unittest.TestCase):
    def processes(self, names, shard):
        with patch.object(shards, "inventory", side_effect=libtest(names)):
            return [(kind, set(selected)) for _, _, _, kind, selected, _
                    in shards.shard_processes([(Path("binary"), Path("."))], shard)]

    def test_partition_is_complete_and_returned_tests_run_in_parallel(self):
        with patch.object(shards, "inventory", side_effect=libtest(NAMES)), \
             patch.object(shards, "verify_renamed_tests"):
            shards.verify_partition([])
        for shard, names in RETURNED.items():
            parallel = [selected for kind, selected in self.processes(NAMES, shard)
                        if kind == "parallel"]
            self.assertEqual(len(parallel), 1, shard)
            self.assertLessEqual(set(names), parallel[0], shard)

    def test_only_the_powershell_reference_tests_stay_serial_and_nothing_is_isolated(self):
        self.assertEqual(shards.ISOLATED, {})
        self.assertEqual(shards.SERIAL_GROUPS, {"repo-g-m": [
            "standalone::windows_metadata::native_equivalence_tests::",
            "standalone::windows_metadata::native_refusal_tests::",
        ]})
        processes = self.processes(NAMES, "repo-g-m")
        self.assertEqual([kind for kind, _ in processes], ["parallel", "serial", "serial"])
        self.assertEqual(set().union(*[s for kind, s in processes if kind == "serial"]), set(SERIAL))
        self.assertFalse(processes[0][1] & set(SERIAL))
        core = self.processes(NAMES, "core")
        self.assertEqual(core, [("parallel", {"app::test", "parallel_bisect::tests::other", "resolver::other"})])

    def test_parked_merges_run_on_repo_s_only(self):
        running = [shard for shard in shards.SHARDS
                   if any("resolver::park::tests::other" in selected for _, selected in self.processes(NAMES, shard))]
        self.assertEqual(running, ["repo-s"])

    def test_isolated_tests_run_alone_once_and_never_in_the_parallel_process(self):
        name = "repo::stack::tests::undoing_a_rebase_that_updated_dependent_branches_puts_them_back"
        with patch.dict(shards.ISOLATED, {"repo-s": [name]}), \
             patch.dict(shards.SHARDS, {"repo-s": [*shards.REPO_S, *shards.CORE_ON_REPO_S, "--skip", "git::",
                                                   "--skip", name]}):
            processes = self.processes(NAMES, "repo-s")
            self.assertEqual(processes, [("parallel", {"repo::stack::other", "resolver::park::tests::other"}),
                                         ("isolated", {name})])
            with patch.object(shards, "inventory", side_effect=libtest(NAMES)), \
                 patch.object(shards, "verify_renamed_tests"):
                shards.verify_partition([])
        # A shard's parallel filters must skip what its isolated process runs.
        with patch.dict(shards.ISOLATED, {"repo-s": [name]}), \
             patch.object(shards, "inventory", side_effect=libtest(NAMES)), \
             patch.object(shards, "verify_renamed_tests"), \
             self.assertRaisesRegex(RuntimeError, "overlap"):
            shards.verify_partition([])


if __name__ == "__main__":
    unittest.main()
