"""Tests for the scoreboard generator's arrow bookkeeping.

The generator appends a history row only when the score moved, and the page's
arrows compare the newest row with an earlier one. When a run appends, its own
row becomes the newest row on the page, so the row it must measure against is
the one it replaces. Getting that wrong wrote a page that failed `--check` on
the very next pass: the run could not reproduce its own output, and a commit
built on it could not pass `scoreboard_matches_its_generator`.
"""

import importlib.util
import os
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SPEC = importlib.util.spec_from_file_location("score", os.path.join(HERE, "score.py"))
score = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(score)


def row(date, total, speed):
    return {"date": date, "total": total, "areas": {"Speed": speed, "Safety": 94}}


class ComparisonRow(unittest.TestCase):
    def test_a_run_that_appends_compares_against_the_row_it_replaces(self):
        history = [row("a", 88, 72), row("b", 88, 74)]
        self.assertEqual(score.comparison_row(history, True), history[-1])

    def test_a_run_that_appends_nothing_compares_against_the_row_before(self):
        history = [row("a", 88, 72), row("b", 88, 74)]
        self.assertEqual(score.comparison_row(history, False), history[-2])

    def test_a_single_row_is_its_own_comparison(self):
        history = [row("a", 88, 72)]
        self.assertEqual(score.comparison_row(history, False), history[0])

    def test_an_empty_history_has_no_comparison(self):
        self.assertIsNone(score.comparison_row([], True))
        self.assertIsNone(score.comparison_row([], False))


class Convergence(unittest.TestCase):
    """The page one run writes is the page the next run would write."""

    def test_appending_a_row_leaves_the_page_self_consistent(self):
        history = [row("a", 88, 72), row("b", 88, 74)]
        areas_now = {"Speed": 76, "Safety": 94}
        total_now = 88

        # Pass one: the score moved, so this run appends its own row, and the
        # arrows must measure against the row it replaces.
        prev_first = score.comparison_row(history, True)
        written = history + [{"date": "c", "total": total_now, "areas": areas_now}]

        # Pass two, on the tree the first pass left behind: the row is in the
        # history now, nothing moved, and the page must not change.
        moved_second = (written[-1]["total"] != total_now
                        or written[-1]["areas"] != areas_now)
        prev_second = score.comparison_row(written, moved_second)

        self.assertFalse(moved_second)
        self.assertEqual(prev_first, prev_second)


class ShallowClone(unittest.TestCase):
    """A clone with no history cannot date a number, so it must not write one.

    The write path used to put " (no history: shallow clone)" where the date
    goes, write the page and exit 0: a page whose numbers carry a stamp that is
    not a date, from a run that reported success. Writing is still refused. A
    check is not, because it compares the numbers against the committed page and
    normalizes the dates away, which is what lets `cargo test --workspace` pass
    on a `git clone --depth 1` (#25).
    """

    def setUp(self):
        self.orig = score.repo_is_shallow
        score.repo_is_shallow = lambda: True

    def tearDown(self):
        score.repo_is_shallow = self.orig

    def test_a_stamp_is_never_invented(self):
        # Not a placeholder like "(no history)" in the place a date goes: no
        # stamp at all, because the clone cannot know one.
        self.assertEqual(score.artifact_stamp(os.path.join(score.ROOT, "BENCHMARKS.md")), "")

    def test_the_generator_refuses_to_write(self):
        argv = sys.argv
        sys.argv = ["score.py"]
        try:
            self.assertEqual(score.main(), 2)
        finally:
            sys.argv = argv

    def test_a_check_compares_the_numbers_and_not_the_dates(self):
        # A shallow clone can compare the numbers, which is what the check is
        # for. The stamps are normalized away, so a committed page with dates
        # still matches a page this clone would write without them.
        stamped = "interpreter: median 5.18x (BENCHMARKS.md as of 4e210e0 2026-12-06)"
        bare = "interpreter: median 5.18x (BENCHMARKS.md)"
        self.assertEqual(score.normalize(stamped), score.normalize(bare))
        self.assertNotIn("4e210e0", score.normalize(stamped))


if __name__ == "__main__":
    unittest.main()
