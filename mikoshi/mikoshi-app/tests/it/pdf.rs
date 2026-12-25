//! That the app's own program draws a PDF's page where it was started for one, before it does anything else.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::fs::{self, File};
use std::path::Path;

use native_pdf::{Ask, Error, Program};

/// One page of 200 by 100 points, with its left half red, without the table that a reader does without.
const PDF: &[u8] = b"%PDF-1.7
1 0 obj <</Type/Catalog/Pages 2 0 R>> endobj
2 0 obj <</Type/Pages/Kids[3 0 R]>> endobj
3 0 obj <</Type/Page/MediaBox[0 0 200 100]/Contents 4 0 R>> endobj
4 0 obj <</Length 26>>
stream
1 0 0 rg 0 0 100 100 re f 
endstream endobj
trailer <</Root 1 0 R>>
";

/// It would open a window, or fail for want of one, if it did anything before.
#[test]
fn the_app_draws_a_page_where_it_was_started_for_one() {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("page.pdf");
    fs::write(&path, PDF).unwrap();
    let app = Program::at(env!("CARGO_BIN_EXE_mikoshi-app"));
    let sizes = app.sizes(File::open(&path).unwrap(), || true).unwrap();
    assert_eq!((sizes[0].wide(), sizes[0].high()), (200.0, 100.0));
    let page = app
        .draw(
            File::open(&path).unwrap(),
            Ask::new(0, &sizes[0], 20),
            || true,
        )
        .unwrap();
    assert_eq!(page.size(), (20, 10));
    assert_eq!(page.pixels()[..4], [255, 0, 0, 255]);
    let none = app.draw(
        File::open(&path).unwrap(),
        Ask::new(1, &sizes[0], 20),
        || true,
    );
    assert_eq!(none, Err(Error::NoPage(1)));
}
