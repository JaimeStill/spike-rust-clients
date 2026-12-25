"""What surface_names.py refuses, and what it lets by."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from surface_names import refused  # noqa: E402

ALLOWED = [
    "use native_interface::Press;",
    "use native_interface::aria::{Action, NodeId};",
    "use native_interface::aria::{\n    Action,\n    NodeId,\n};",
    "use native_interface::aria;",
    "fn a(it: &native_interface::aria::Node) -> native_interface::Press {}",
    "//! ([`aria`](native_interface::aria)).",
    "// native-interface is a crate, and native_interfaces is none.",
]
REFUSED = [
    "use native_interface::opens;",
    "fn a(it: &native_interface::Page<'_, u8, u8, u8>) {}",
    "use native_interface::*;",
    "use native_interface::aria::*;",
    "use native_interface::{Kind, Press};",
    "use native_interface::{self as document};",
    "use native_interface as document;",
    "extern crate native_interface as document;",
    "use native_interface;",
    "use native_interface::Press as Key;",
    "use native_interface::Pressed;",
    "use native_interface::aria as words;",
    "use native_interface::aria::Role as Kind;",
    "use native_interface::aria::{Action, Role as Kind};",
    "use native_interface::aria::{Action, *};",
    "use native_interface :: Kind;",
    "use native_interface::\n    Kind;",
    "use r#native_interface::Kind;",
    "/// As [its control](native_interface::Control::node) says.",
]


class SurfaceNames(unittest.TestCase):
    def test_aria_and_a_press_are_let_by(self):
        for text in ALLOWED:
            with self.subTest(text):
                self.assertEqual(refused(text), [])

    def test_whatever_else_is_named_is_refused(self):
        for text in REFUSED:
            with self.subTest(text):
                self.assertEqual(len(refused(text)), 1)

    def test_the_line_is_told(self):
        self.assertEqual(refused("//! A.\n\nuse native_interface::Kind;\n"), [(3, "use native_interface::Kind;")])


if __name__ == "__main__":
    unittest.main()
