"""What rules_names.py refuses, and what it lets by."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rules_names import refused  # noqa: E402

ALLOWED = [
    "use crate::{Control, Event, Point, Used};",
    "use crate::{\n    Control,\n    node_id,\n};",
    "use crate::Rect;",
    "/// A part of the [frame](crate::interaction::scene::Scene), as [`Page::place`](crate::Page::place) counts.",
    "pub(crate) struct Lent;",
    "use native_interface::{Kind, aria::NodeId};",
    "use super::places::Layers;",
    "use std::collections::{HashMap, HashSet};",
    "/// A backend's field leaves Enter alone.",
]
REFUSED = [
    "use crate::Backend;",
    "use crate::{Control, Backend};",
    "fn show(ui: &mut crate::Ui<'_, u8>) {}",
    "use crate::view::Budget;",
    "use crate::adapter::Update;",
    "use crate::*;",
    "use crate::{Control, *};",
    "use crate::{Control as Backend};",
    "use crate::{self as all};",
    "use crate as all;",
    "use crate::Control as Other;",
    "use crate::{view::Ui, Control};",
    "use crate :: Backend;",
    "use native_surface::Rect;",
    "use std::time::Instant;",
    "let now = std::time::SystemTime::now();",
    "let text = std::fs::read_to_string(path);",
    "use std::net::TcpStream;",
    "use std::thread;",
    "use std::{fs, mem};",
    "use std :: thread;",
]


class RulesNames(unittest.TestCase):
    def test_the_page_and_plain_data_are_let_by(self):
        for text in ALLOWED:
            with self.subTest(text):
                self.assertEqual(refused(text), [])

    def test_whatever_else_is_named_is_refused(self):
        for text in REFUSED:
            with self.subTest(text):
                self.assertEqual(len(refused(text)), 1)

    def test_the_folder_s_own_file_names_nothing_around_it(self):
        self.assertEqual(refused("use super::Backend;", is_top=True), [(1, "use super::Backend;")])

    def test_the_line_is_told(self):
        self.assertEqual(refused("//! A.\n\nuse crate::Ui;\n"), [(3, "use crate::Ui;")])


if __name__ == "__main__":
    unittest.main()
