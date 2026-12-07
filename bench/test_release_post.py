"""Tests for the release-post generator's reading of a changelog section.

A changelog section groups its bullets under `### Changed`, `### Added` and
`### Fixed`, and wraps a long bullet over several lines. The reader has to tell
those two things apart: the first version treated every non-empty line as the
wrapped tail of the bullet above it, so the 0.5.0 post printed
"`docs/LIMITS.md`). ### Added" and the groups ran together.
"""

import importlib.util
import os
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SPEC = importlib.util.spec_from_file_location(
    "release_post", os.path.join(HERE, "release_post.py")
)
release_post = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(release_post)


class BulletsOf(unittest.TestCase):
    def test_a_sub_heading_is_not_a_wrapped_bullet(self):
        body = """
### Changed

- first bullet
  wrapped onto a second line.

### Added

- second bullet
"""
        self.assertEqual(
            release_post.bullets_of(body),
            ["first bullet wrapped onto a second line.", "second bullet"],
        )

    def test_every_bullet_in_a_group_is_kept(self):
        body = """
- one
- two
* three
"""
        self.assertEqual(release_post.bullets_of(body), ["one", "two", "three"])

    def test_a_blank_line_does_not_extend_the_bullet_above_it(self):
        body = """
- one

- two
"""
        self.assertEqual(release_post.bullets_of(body), ["one", "two"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
