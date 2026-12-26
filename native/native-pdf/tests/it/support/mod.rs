//! PDFs that a test writes itself, and the program that draws them.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::fs::{self, File};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use native_pdf::{Ask, Drawn, Error, Program, Size};

/// The crate's own program.
pub fn program() -> Program {
    Program::at(env!("CARGO_BIN_EXE_native-pdf"))
}

/// A file with these bytes, which is gone with this.
pub struct Kept(pub PathBuf);

impl Kept {
    pub fn of(bytes: &[u8]) -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("{}-{count}.pdf", std::process::id());
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
        fs::write(&path, bytes).unwrap();
        Self(path)
    }

    pub fn open(&self) -> File {
        File::open(&self.0).unwrap()
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        _ = fs::remove_file(&self.0);
    }
}

pub fn sizes(bytes: &[u8]) -> Result<Vec<Size>, Error> {
    program()
        .sizes(Kept::of(bytes).open(), || true)
        .map(|it| it.sizes)
}

pub fn draw(bytes: &[u8], index: usize, wide: u32) -> Result<Drawn, Error> {
    let kept = Kept::of(bytes);
    let sizes = program()
        .sizes(kept.open(), || true)
        .map(|it| it.sizes)
        .ok();
    // Where it says no size of this page, it is asked for with another's, as when the file was changed since.
    let size = sizes.and_then(|it| it.get(index).copied());
    let size = size.unwrap_or_else(small);
    let ask = Ask::new(index, &size, wide);
    program().draw(kept.open(), ask, || true)
}

/// The size of [`plain`]'s page.
pub fn small() -> Size {
    program()
        .sizes(Kept::of(&plain()).open(), || true)
        .unwrap()
        .sizes[0]
}

/// The first page, of [`SMALL`]'s size, this many pixels wide.
pub fn ask(wide: u32) -> Ask {
    Ask::new(0, &small(), wide)
}

/// The pixel at this place.
pub fn at(page: &Drawn, x: u32, y: u32) -> [u8; 4] {
    let from = 4 * (y * page.size().0 + x) as usize;
    page.pixels()[from..from + 4].try_into().unwrap()
}

/// A stream of these bytes, whose dictionary has this beside its length.
pub fn stream(says: &str, bytes: &[u8]) -> Vec<u8> {
    let mut object = format!("<<{says}/Length {}>>\nstream\n", bytes.len()).into_bytes();
    object.extend(bytes);
    object.extend(b"\nendstream");
    object
}

/// A PDF of these objects, numbered from 1. The first is its catalog, and `trailer` stands in its trailer.
pub fn pdf(objects: &[Vec<u8>], trailer: &str) -> Vec<u8> {
    let mut bytes = b"%PDF-1.7\n".to_vec();
    let mut places = String::new();
    for (index, object) in objects.iter().enumerate() {
        places += &format!("{:010} 00000 n \n", bytes.len());
        bytes.extend(format!("{} 0 obj\n", index + 1).bytes());
        bytes.extend(object);
        bytes.extend(b"\nendobj\n");
    }
    let (count, start) = (objects.len() + 1, bytes.len());
    let table = format!("xref\n0 {count}\n0000000000 65535 f \n{places}");
    let end =
        format!("trailer\n<</Size {count}/Root 1 0 R{trailer}>>\nstartxref\n{start}\n%%EOF\n");
    bytes.extend(table.bytes().chain(end.bytes()));
    bytes
}

/// The catalog, and the one node over these pages.
pub fn head(kids: &str) -> [Vec<u8>; 2] {
    [
        b"<</Type/Catalog/Pages 2 0 R>>".to_vec(),
        format!("<</Type/Pages/Kids[{kids}]>>").into_bytes(),
    ]
}

/// A PDF of one page: `says` stands in its dictionary beside the content's reference, and `more` are the objects from 5.
pub fn one(says: &str, content: Vec<u8>, more: Vec<Vec<u8>>) -> Vec<u8> {
    let page = format!("<</Type/Page/Parent 2 0 R/Contents 4 0 R{says}>>");
    let mut objects = head("3 0 R").to_vec();
    objects.extend([page.into_bytes(), content]);
    objects.extend(more);
    pdf(&objects, "")
}

/// A page of 200 by 100 points.
pub const SMALL: &str = "/MediaBox[0 0 200 100]";
/// Its left half in red.
pub const RED_HALF: &[u8] = b"1 0 0 rg 0 0 100 100 re f";

/// A PDF of [`SMALL`], with its left half red.
pub fn plain() -> Vec<u8> {
    one(SMALL, stream("", RED_HALF), Vec::new())
}
