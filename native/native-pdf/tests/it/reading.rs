//! What comes of a PDF's bytes, and of bytes that are none, or stop short, or were changed.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use native_pdf::{Ask, Error, KEPT, LONGEST, Size};

use crate::support::{Kept, SMALL, at, draw, head, one, pdf, plain, program, sizes, stream};

const RED: [u8; 4] = [255, 0, 0, 255];
const WHITE: [u8; 4] = [255; 4];

/// Pages of these dictionaries, each with nothing on it.
fn blank(pages: &[&str]) -> Vec<u8> {
    let kids: String = pages
        .iter()
        .map(|it| format!("<</Type/Page{it}>>"))
        .collect();
    pdf(&head(&kids), "")
}

#[test]
fn each_page_says_how_large_it_is_as_it_is_read() {
    let file = blank(&[
        "/MediaBox[0 0 200 100]",
        "/MediaBox[0 0 200 100]/Rotate 90",
        "/MediaBox[0 0 200 100]/CropBox[50 0 200 100]",
        "",
    ]);
    let sizes = sizes(&file).unwrap();
    let sides: Vec<_> = sizes
        .iter()
        .map(|it| (it.wide().round(), it.high().round(), it.is_known()))
        .collect();
    let a4 = (595.0, 842.0, true);
    assert_eq!(
        sides,
        [
            (200.0, 100.0, true),
            (100.0, 200.0, true),
            (150.0, 100.0, true),
            a4
        ]
    );
}

#[test]
fn a_page_is_drawn_as_wide_as_it_is_wanted_on_white() {
    let page = draw(&plain(), 0, 400).unwrap();
    assert_eq!(page.size(), (400, 200));
    assert_eq!((at(&page, 5, 5), at(&page, 195, 195)), (RED, RED));
    assert_eq!((at(&page, 205, 5), at(&page, 395, 195)), (WHITE, WHITE));
}

/// A quarter turn with the clock brings the left half to the top.
#[test]
fn a_page_that_is_turned_or_cut_shows_as_its_size_says() {
    let turned = one(
        &format!("{SMALL}/Rotate 90"),
        stream("", super::support::RED_HALF),
        vec![],
    );
    let page = draw(&turned, 0, 100).unwrap();
    assert_eq!(page.size(), (100, 200));
    assert_eq!((at(&page, 50, 5), at(&page, 50, 195)), (RED, WHITE));
    let cut = one(
        &format!("{SMALL}/CropBox[50 0 200 100]"),
        stream("", super::support::RED_HALF),
        vec![],
    );
    let page = draw(&cut, 0, 150).unwrap();
    assert_eq!((at(&page, 45, 50), at(&page, 55, 50)), (RED, WHITE));
}

#[test]
fn a_page_is_drawn_within_the_limit_whatever_it_and_the_view_say() {
    let vast = one("/MediaBox[0 0 1000000 1000000]", stream("", b""), vec![]);
    let page = draw(&vast, 0, u32::MAX).unwrap();
    assert_eq!(page.size(), (4000, 4000));
    assert!(u64::from(page.size().0) * u64::from(page.size().1) <= KEPT);
    assert_eq!(draw(&vast, 0, 0).unwrap().size(), (1, 1));
    let long = one("/MediaBox[0 0 100 10000]", stream("", b""), vec![]);
    assert_eq!(draw(&long, 0, 5000).unwrap().size(), (163, 16_300));
}

/// Whoever shows a page asks how high it is where it is so wide, and gets the height that it is drawn with.
#[test]
fn a_page_is_drawn_as_high_as_it_shows() {
    for (wide, high) in [
        (595.0, 842.0),
        (612.0, 792.0),
        (841.9, 595.3),
        (400.0, 601.0),
    ] {
        let size = Size::new(wide, high).unwrap();
        for wide in 1..2000 {
            let (across, down) = Ask::new(0, &size, wide).pixels();
            assert_eq!((across, down), (wide, size.high_at(wide)));
            let exact = wide as f32 * size.high() / size.wide();
            assert!(
                (down as f32 - exact).abs() <= 0.51 || down == 1,
                "{exact}: {down}"
            );
        }
    }
}

#[test]
fn a_failure_keeps_its_detail_for_who_looks_closer() {
    let failed = Error::Failed("no such file".to_owned());
    assert!(!failed.to_string().contains("no such file"));
    assert_eq!(failed.technical(), Some("no such file"));
    assert_eq!(Error::TooSlow.technical(), None);
}

#[test]
fn a_page_of_no_shape_has_a_place_and_is_not_drawn() {
    let endless = format!("/MediaBox[0 0 1{} 1]", "0".repeat(60));
    for says in [
        "/MediaBox[0 0 100000 1]",
        "/MediaBox[0 0 1100000 1100000]",
        &endless,
    ] {
        let file = one(says, stream("", b""), vec![]);
        let size = sizes(&file).unwrap()[0];
        assert_eq!(
            (size.wide(), size.high(), size.is_known()),
            (595.0, 842.0, false)
        );
        assert_eq!(draw(&file, 0, 100), Err(Error::Shapeless));
    }
}

#[test]
fn what_is_past_a_limit_says_which() {
    let many = blank(&vec![""; 10_001]);
    assert_eq!(sizes(&many), Err(Error::TooMany(10_001)));
    assert_eq!(sizes(&blank(&vec![""; 10_000])).unwrap().len(), 10_000);
    assert_eq!(draw(&plain(), 1, 100), Err(Error::NoPage(1)));
    // It has no blocks on the disk but the first.
    let long = Kept::of(&plain());
    std::fs::File::options()
        .write(true)
        .open(&long.0)
        .unwrap()
        .set_len(LONGEST + 1)
        .unwrap();
    assert_eq!(
        program().sizes(long.open(), || true),
        Err(Error::TooLong(LONGEST + 1))
    );
}

/// The words of the standard's own lock, with a proof of the password that none fits.
#[test]
fn a_file_that_is_locked_says_so() {
    let locked = |version: u8| {
        let zeros = "00".repeat(32);
        let lock = format!(
            "/ID[<00><00>]/Encrypt<</Filter/Standard/V {version}/R 3/Length 128/P -4/O<{zeros}>/U<{zeros}>>>"
        );
        let mut objects = head("3 0 R").to_vec();
        objects.push(b"<</Type/Page>>".to_vec());
        pdf(&objects, &lock)
    };
    assert_eq!(sizes(&locked(2)), Err(Error::Locked));
    assert_eq!(draw(&locked(2), 0, 100), Err(Error::Locked));
    assert_eq!(sizes(&locked(99)), Err(Error::Locked));
}

/// Whatever is cut off or changed, there is an answer, and it is one of a file and never of the process.
#[test]
fn bytes_that_are_damaged_end_in_an_answer() {
    for none in [&b""[..], b"%PDF-1.7", &[b'x'; 100_000]] {
        assert_eq!(sizes(none), Err(Error::Damaged));
    }
    let more = vec![stream(
        "/Type/XObject/Subtype/Image/Width 2/Height 2/ColorSpace/DeviceGray/BitsPerComponent 8",
        b"abcd",
    )];
    let says = format!(
        "{SMALL}/Resources<</XObject<</I 5 0 R>>/Font<</F<</Type/Font/Subtype/Type1/BaseFont/Times-Roman>>>>>>"
    );
    let content = b"q 90 0 0 90 5 5 cm /I Do Q BT /F 40 Tf 100 40 Td (Harbor) Tj ET";
    let whole = one(&says, stream("", content), more);
    assert!(draw(&whole, 0, 200).is_ok());
    let mut seed = 7_u64;
    let mut next = move |most: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) as usize % most
    };
    let step = whole.len() / 100;
    let cut = (0..100).map(|it| whole[..it * step].to_vec());
    let mut changed: Vec<Vec<u8>> = cut.collect();
    for _ in 0..200 {
        let mut other = whole.clone();
        for _ in 0..=next(6) {
            let index = next(other.len());
            other[index] = next(256) as u8;
        }
        changed.push(other);
    }
    let mut failed = 0;
    for file in changed {
        match draw(&file, 0, 200) {
            Ok(_) => {}
            Err(Error::Damaged | Error::NoPage(0) | Error::Shapeless) => failed += 1,
            Err(why) => panic!("{why:?} of {:?}", String::from_utf8_lossy(&file)),
        }
    }
    assert!((20..280).contains(&failed), "{failed} of 300 failed");
}

/// The same letters in the font of each script, which the file names and doesn't bring.
#[test]
fn a_page_whose_letters_have_no_font_says_so() {
    let page = |fonts: &str| {
        let says = format!("{SMALL}/Resources<</Font<</F {fonts}>>>>");
        let content = stream("", b"BT /F 40 Tf 10 30 Td <6E2F> Tj ET");
        draw(&one(&says, content, vec![]), 0, 200).unwrap()
    };
    for (letters, code) in [
        ("Japan1", "UniJIS"),
        ("GB1", "UniGB"),
        ("CNS1", "UniCNS"),
        ("Korea1", "UniKS"),
    ] {
        let set = format!("<</Registry(Adobe)/Ordering({letters})/Supplement 0>>");
        let font = format!("<</Type/Font/Subtype/CIDFontType0/BaseFont/Any/CIDSystemInfo{set}>>");
        let page = page(&format!(
            "<</Type/Font/Subtype/Type0/BaseFont/Any/Encoding/{code}-UTF16-H/DescendantFonts[{font}]>>"
        ));
        assert!(page.lacks_letters(), "{letters}");
        assert!(
            page.pixels().iter().all(|it| *it == 255),
            "{letters}: nothing shows it"
        );
    }
    let latin = page("<</Type/Font/Subtype/Type1/BaseFont/Any>>");
    assert!(!latin.lacks_letters());
    assert!(latin.pixels().iter().any(|it| *it != 255));
}
