//! Files made to do harm, one for each kind that was met (`docs/decisions/0016-pdf.md`). Each costs its page and nothing
//! else.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::time::Duration;

use native_pdf::{Error, HEAVIEST};

use crate::support::{Kept, SMALL, ask, draw, head, one, pdf, program, sizes, stream};

/// This many bytes of nothing as DEFLATE packs them, by its fixed codes: one literal, and then 258 more of the same for
/// each 13 bits.
fn packed(length: usize) -> Vec<u8> {
    let mut bits: Vec<u8> = vec![1, 1, 0, 0, 0, 1, 1, 0, 0, 0, 0];
    // Eight times, 13 bits are 13 whole bytes, but for the 11 that stand before: so it is packed bit by bit once.
    let again = [1, 1, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 0];
    bits.extend(again.iter().cycle().take(13 * 16));
    let bytes: Vec<u8> = bits
        .as_chunks::<8>()
        .0
        .iter()
        .map(|it| it.iter().rev().fold(0, |byte, bit| byte << 1 | bit))
        .collect();
    let mut all = bytes[..2].to_vec();
    all.extend(bytes[2..15].iter().cycle().take(length / 258 / 8 * 13));
    all
}

/// A page with these forms, patterns or pictures, which `draws` uses.
fn page(resources: &str, draws: &[u8], more: Vec<Vec<u8>>) -> Vec<u8> {
    let says = format!("{SMALL}/Resources<<{resources}>>");
    one(&says, stream("", draws), more)
}

fn picture(says: &str, bytes: &[u8]) -> Vec<u8> {
    let picture = stream(&format!("/Subtype/Image{says}"), bytes);
    page(
        "/XObject<</I 5 0 R>>",
        b"200 0 0 100 0 0 cm /I Do",
        vec![picture],
    )
}

const FORM: &str = "/Subtype/Form/BBox[0 0 200 100]";

/// How a page is stopped that would go on for ever.
fn stops(file: &[u8]) {
    let program = program().within(Duration::from_secs(1));
    let came = program.draw(Kept::of(file).open(), ask(200), || true);
    assert_eq!(came, Err(Error::TooSlow));
}

#[test]
fn forms_that_draw_ten_forms_that_draw_ten_are_stopped() {
    let form = |index: usize| {
        let resources = format!("{FORM}/Resources<</XObject<</F {} 0 R>>>>", index + 6);
        stream(&resources, &b"/F Do ".repeat(10))
    };
    let mut forms: Vec<_> = (0..12).map(form).collect();
    forms.push(stream(FORM, b"0 0 9 9 re f"));
    stops(&page("/XObject<</F 5 0 R>>", b"/F Do", forms));
}

#[test]
fn a_pattern_that_repeats_too_often_is_stopped() {
    let says = "/PatternType 1/PaintType 1/TilingType 1/BBox[0 0 600 600]/XStep 0.1/YStep 0.1/Resources<<>>";
    let pattern = stream(says, b"0 0 1 1 re f");
    let draws = b"/Pattern cs /P scn 0 0 200 100 re f";
    stops(&page("/Pattern<</P 5 0 R>>", draws, vec![pattern]));
}

#[test]
fn a_page_that_unpacks_to_gigabytes_is_refused() {
    let content = stream("/Filter/FlateDecode", &packed(2 << 30));
    assert!(content.len() < 14 << 20);
    let file = one(SMALL, content, vec![]);
    assert_eq!(draw(&file, 0, 200), Err(Error::TooHeavy(HEAVIEST)));
    assert_eq!(sizes(&file).unwrap().len(), 1, "its size is known");
}

/// A person may give the app less memory (`ulimit -d`), by the limit that can be raised again too. This test runs once more in
/// a process that has less.
#[cfg(target_os = "linux")]
#[test]
fn where_the_person_gave_the_app_less_memory_that_holds_and_is_told() {
    use std::process::Command;
    const LESS: usize = 300 << 20;
    const HAS_LESS: &str = "NATIVE_PDF_TEST_HAS_LESS";
    if std::env::var_os(HAS_LESS).is_none() {
        let less = format!("ulimit -S -d {}; exec \"$0\" \"$@\"", LESS >> 10);
        let name = std::thread::current().name().unwrap().to_owned();
        let mut again = Command::new("/bin/sh");
        again
            .args(["-c", &less])
            .arg(std::env::current_exe().unwrap());
        let ended = again.args(["--exact", &name]).env(HAS_LESS, "").output();
        let said = String::from_utf8(ended.unwrap().stdout).unwrap();
        assert!(said.contains("1 passed; 0 failed"), "{said}");
        return;
    }
    let file = one(
        SMALL,
        stream("/Filter/FlateDecode", &packed(2 << 30)),
        vec![],
    );
    let came = draw(&file, 0, 200).unwrap_err();
    assert_eq!(came, Error::TooHeavy(LESS));
    assert!(came.to_string().contains(" 300 MB "), "{came}");
}

/// The table of what is where is unpacked as the file is opened, before anything can be asked of it.
#[test]
fn a_file_whose_table_unpacks_to_gigabytes_is_refused() {
    let mut file = b"%PDF-1.7\n".to_vec();
    let start = file.len();
    file.extend(b"9 0 obj\n");
    let says = "/Type/XRef/Size 9/W[1 2 1]/Root 1 0 R/Filter/FlateDecode";
    file.extend(stream(says, &packed(2 << 30)));
    file.extend(format!("\nendobj\nstartxref\n{start}\n%%EOF").bytes());
    assert_eq!(sizes(&file), Err(Error::TooHeavy(HEAVIEST)));
}

#[test]
fn a_small_picture_of_billions_of_pixels_is_refused() {
    let gray = "/Width 60000/Height 60000/ColorSpace/DeviceGray/BitsPerComponent 1";
    let fax = format!("{gray}/Filter/CCITTFaxDecode/DecodeParms<</K -1/Columns 60000/Rows 60000>>");
    let file = picture(&fax, &[0xff; 7600]);
    assert_eq!(draw(&file, 0, 200), Err(Error::TooHeavy(HEAVIEST)));
}

/// The decoder panics, as its numbers are too large to multiply.
#[test]
fn a_picture_that_says_it_is_four_billion_wide_is_damage() {
    let most = u32::MAX;
    let says = format!("/Width {most}/Height {most}/ColorSpace/DeviceRGB/BitsPerComponent 8");
    assert_eq!(draw(&picture(&says, b"abc"), 0, 200), Err(Error::Damaged));
}

#[test]
fn what_refers_to_itself_and_what_nests_too_deep_is_drawn_without_it() {
    let form = stream(
        &format!("{FORM}/Resources<</XObject<</F 5 0 R>>>>"),
        b"/F Do",
    );
    let itself = page("/XObject<</F 5 0 R>>", b"/F Do", vec![form]);
    let group =
        "/Group<</S/Transparency>>/Resources<</ExtGState<</G<</SMask<</S/Alpha/G 5 0 R>>>>>>>>";
    let mask = stream(&format!("{FORM}{group}"), b"/G gs 0 0 200 100 re f");
    let masked = page(
        "/ExtGState<</G<</SMask<</S/Alpha/G 5 0 R>>>>>>",
        b"/G gs 0 0 200 100 re f",
        vec![mask],
    );
    let nested = one(SMALL, stream("", &b"[".repeat(1_000_000)), vec![]);
    for file in [itself, masked, nested] {
        assert_eq!(draw(&file, 0, 200).unwrap().size(), (200, 100));
    }
}

#[test]
fn pages_that_lead_back_to_themselves_are_none() {
    let file = pdf(&head(&"2 0 R ".repeat(1000)), "");
    assert_eq!(sizes(&file), Err(Error::Damaged));
}
