"""What rules_names.py refuses, and what it lets by."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rules_names import refused  # noqa: E402

ALLOWED = [
    "use native_surface::{Event, Files, Point};",
    "use native_surface::{\n    Event,\n    Rect,\n};",
    "use native_surface::Rect;",
    "use native_surface::{DOUBLE_CLICK, Event};",
    "/// Where it was [drawn](native_surface::Rect), a part of the [frame](crate::scene::Scene).",
    "use native_interface::{Kind, aria::NodeId};",
    "use crate::{Page, Used};",
    "use std::collections::{HashMap, HashSet};",
    "/// A backend's field leaves Enter alone.",
]
REFUSED = [
    "use native_surface::Backend;",
    "use native_surface::{Event, Backend};",
    "fn show(backend: &mut dyn native_surface::Backend) {}",
    "use native_surface::adapter::Update;",
    "use native_surface::{adapter::Update, Event};",
    "use native_surface::*;",
    "use native_surface::{Event, *};",
    "use native_surface::{Event as Backend};",
    "use native_surface::{self as all};",
    "use native_surface as all;",
    "use native_surface::Rect as Other;",
    "use native_surface :: Backend;",
    "extern crate native_surface;",
    "use std::time::Instant;",
    "let now = std::time::SystemTime::now();",
    "let text = std::fs::read_to_string(path);",
    "use std::net::TcpStream;",
    "use std::thread;",
    "use std::{fs, mem};",
    "use std :: thread;",
]


class RulesNames(unittest.TestCase):
    def test_the_document_and_plain_data_are_let_by(self):
        for text in ALLOWED:
            with self.subTest(text):
                self.assertEqual(refused(text), [])

    def test_whatever_else_is_named_is_refused(self):
        for text in REFUSED:
            with self.subTest(text):
                self.assertEqual(len(refused(text)), 1)

    def test_the_line_is_told(self):
        self.assertEqual(refused("//! A.\n\nuse native_surface::Job;\n"), [(3, "use native_surface::Job;")])


if __name__ == "__main__":
    unittest.main()
