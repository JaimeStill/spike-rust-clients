//! Files of each kind, as little of each as tells it.

use std::io::{Cursor, Write};
use std::path::PathBuf;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

pub const DOCX: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
pub const XLSX: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
pub const PPTX: &str = "application/vnd.openxmlformats-officedocument.presentationml.presentation";
pub const ODT: &str = "application/vnd.oasis.opendocument.text";
pub const EPUB: &str = "application/epub+zip";
/// The main part of a Word document with macros.
pub const DOCM_MAIN: &str = "application/vnd.ms-word.document.macroEnabled.main+xml";

/// An archive of these parts.
pub fn archive(parts: &[(&str, &[u8])], is_packed: bool) -> Vec<u8> {
    let mut file = ZipWriter::new(Cursor::new(Vec::new()));
    let method = if is_packed {
        CompressionMethod::Deflated
    } else {
        CompressionMethod::Stored
    };
    for (name, bytes) in parts {
        let options = SimpleFileOptions::default().compression_method(method);
        file.start_file(*name, options).unwrap();
        file.write_all(bytes).unwrap();
    }
    file.finish().unwrap().into_inner()
}

/// What an office document says it holds, with a main part of this type, and `more`.
pub fn listed(main: &str, more: &str) -> Vec<u8> {
    let list = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="{main}"/>{more}</Types>"#
    );
    list.into_bytes()
}

/// An office document whose main part is of this type.
pub fn office(main: &str) -> Vec<u8> {
    let list = listed(main, "");
    archive(
        &[
            ("[Content_Types].xml", &list),
            ("word/document.xml", b"<w/>"),
        ],
        true,
    )
}

pub fn main_of(media_type: &str) -> String {
    format!("{media_type}.main+xml")
}

/// An archive that names itself this first.
pub fn named(media_type: &str) -> Vec<u8> {
    archive(
        &[
            ("mimetype", media_type.as_bytes()),
            ("content.xml", b"<w/>"),
        ],
        false,
    )
}

/// A folder of the test's own, which goes with this.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new(test: &str) -> Self {
        let path = std::env::temp_dir().join(format!("open-{test}-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    pub fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        _ = std::fs::remove_dir_all(&self.0);
    }
}
