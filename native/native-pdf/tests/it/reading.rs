//! What comes of a PDF's bytes, and of bytes that are none, or stop short, or were changed.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use native_pdf::{Ask, Error, KEPT, LONGEST, Room, Size};

use crate::support::{
    Kept, RED_HALF, SMALL, at, draw, head, one, pdf, plain, program, sizes, stream,
};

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

/// As in `pdf.js`: 125 % of 96 pixels to an inch of 72 points.
#[test]
fn a_page_shows_as_wide_as_its_room_and_no_larger_than_a_quarter_over_its_size_on_paper() {
    let letter = Size::new(612.0, 792.0).unwrap();
    let slide = Size::new(960.0, 540.0).unwrap();
    for (size, wide, scale, shows) in [
        (letter, 900, 1.0, 900),
        (letter, 1540, 1.0, 1020),
        (slide, 1540, 1.0, 1540),
        (slide, 1700, 1.0, 1600),
        (letter, 1900, 2.0, 1900),
        (letter, 3000, 2.0, 2040),
        (letter, 0, 1.0, 1),
    ] {
        assert_eq!(
            size.shown_in(Room {
                wide,
                scale,
                ..Room::default()
            })
            .0,
            shows,
            "{wide}, {scale}"
        );
    }
    let plain = Room {
        wide: 100,
        ..Room::default()
    };
    assert_eq!(Size::new(612.0, 792.0).unwrap().shown_in(plain).0, 100);
}

#[test]
fn a_page_that_a_person_has_larger_is_so_many_times_as_wide_as_it_fits_while_that_is_sharp() {
    let letter = Size::new(612.0, 792.0).unwrap();
    let at = |size: &Size, wide, times| {
        let room = Room {
            wide,
            scale: 2.0,
            size: times,
        };
        size.shown_in(room).0
    };
    assert_eq!(at(&letter, 800, 1.0), 800);
    assert_eq!(at(&letter, 800, 1.5), 1200);
    // By what it fits, which on a wide view is a quarter over its size on paper.
    assert_eq!(at(&letter, 3000, 1.25), 2550);
    assert_eq!(at(&letter, 800, 4.0), 3200);
    for times in [9.0, f32::INFINITY] {
        assert_eq!(at(&letter, 800, times), 3200, "no more than four times");
    }
    let wide = at(&letter, 3000, 4.0);
    assert!(wide < 4 * 2040);
    let (across, down) = Ask::new(0, &letter, wide).pixels();
    assert_eq!(
        (across, down),
        (wide, letter.high_at(wide)),
        "as sharp as it shows"
    );
    assert!(u64::from(across) * u64::from(down) <= KEPT);
    // One so long that it is drawn with fewer pixels than it fits by is no smaller for that.
    let receipt = Size::new(100.0, 19_000.0).unwrap();
    assert!(Ask::new(0, &receipt, 333).pixels().0 < 333);
    assert_eq!((at(&receipt, 900, 1.0), at(&receipt, 900, 2.0)), (333, 333));
}

/// Packed as `zlib` does, by blocks that are only stored: their bytes, and the sum over all.
fn packed(bytes: &[u8]) -> Vec<u8> {
    let mut all = vec![0x78, 0x01];
    for block in bytes.chunks(usize::from(u16::MAX)) {
        let long = u16::try_from(block.len()).unwrap();
        all.push(0);
        all.extend(long.to_le_bytes());
        all.extend((!long).to_le_bytes());
        all.extend(block);
    }
    // The last, with nothing in it.
    all.extend([1, 0, 0, 0xff, 0xff]);
    let (mut one, mut two) = (1_u32, 0_u32);
    for byte in bytes {
        one = (one + u32::from(*byte)) % 65_521;
        two = (two + one) % 65_521;
    }
    all.extend((two << 16 | one).to_be_bytes());
    all
}

const ZLIB: &str = "/Filter/FlateDecode";

fn is_damaged(file: &[u8]) -> bool {
    let outline = program().sizes(Kept::of(file).open(), || true);
    outline.unwrap().is_damaged
}

/// A file's bytes with one thing in place of another.
fn with(file: &[u8], old: &str, new: &str) -> Vec<u8> {
    let at = file.windows(old.len()).rposition(|it| it == old.as_bytes());
    let at = at.unwrap();
    [&file[..at], new.as_bytes(), &file[at + old.len()..]].concat()
}

/// The same file, saved again with one object more, as programs do that only add to a file.
fn saved_again(file: &[u8]) -> Vec<u8> {
    let object = b"9 0 obj\n<</Producer(x)>>\nendobj\n";
    let table = file.len() + object.len();
    let before = file.windows(5).position(|it| it == b"xref\n").unwrap();
    let end = format!(
        "xref\n9 1\n{:010} 00000 n \ntrailer\n<</Size 10/Root 1 0 R/Prev {}>>\nstartxref\n{table}\n%%EOF\n",
        file.len(),
        before,
    );
    [file, object, end.as_bytes()].concat()
}

#[test]
fn a_file_that_lost_its_end_says_so() {
    let whole = plain();
    let table = whole.windows(5).position(|it| it == b"xref\n").unwrap();
    for cut in [table - 1, table + 30, whole.len() - 8] {
        assert!(is_damaged(&whole[..cut]), "{cut}");
    }
    assert!(is_damaged(&with(&whole, "startxref", "")));
    // The end of the first is still in it.
    let saved = saved_again(&whole);
    assert!(is_damaged(&saved[..whole.len() + 10]));
    assert!(is_damaged(&saved[..saved.len() - 8]));
}

#[test]
fn a_file_that_names_pages_it_has_not_says_so() {
    let page = b"<</Type/Page/MediaBox[0 0 9 9]>>".to_vec();
    for (kids, is_lost) in [
        ("3 0 R 9 0 R", true),
        ("9 0 R 3 0 R", true),
        ("3 0 R", false),
    ] {
        let objects = [&head(kids)[..], std::slice::from_ref(&page)].concat();
        assert_eq!(is_damaged(&pdf(&objects, "")), is_lost, "{kids}");
    }
    // A node beneath the first, which is there or lost one, and one that leads back.
    for (kids, is_lost) in [
        ("4 0 R", false),
        ("4 0 R 9 0 R", true),
        ("4 0 R 2 0 R", false),
    ] {
        let node = format!("<</Type/Pages/Kids[{kids}]>>").into_bytes();
        let objects = [&head("3 0 R")[..], &[node, page.clone()]].concat();
        assert_eq!(is_damaged(&pdf(&objects, "")), is_lost, "{kids}");
    }
}

/// Other readers open each without a word.
#[test]
fn a_file_that_is_whole_and_untidy_is_not_called_damaged() {
    let whole = plain();
    let table = whole.windows(5).position(|it| it == b"xref\n").unwrap();
    let count = "/Type/Pages/Count 7/Kids";
    for (name, file) in [
        ("as it is", whole.clone()),
        ("zeros after it", [&whole[..], &[0; 100_000]].concat()),
        (
            "a web page after it",
            [&whole[..], &b"<html>1 object</html>\n".repeat(200)].concat(),
        ),
        ("a mail before it", [b"From a mail\n", &whole[..]].concat()),
        (
            "another place of its table",
            with(&whole, &format!("startxref\n{table}"), "startxref\n7"),
        ),
        ("a count too high", with(&whole, "/Type/Pages/Kids", count)),
        ("saved again", saved_again(&whole)),
    ] {
        assert!(!is_damaged(&file), "{name}");
        assert_eq!(sizes(&file).unwrap().len(), 1, "{name}");
    }
}

/// Each would take the program longer than it has, were what stands after the end gone through more than a few times.
#[test]
fn what_stands_after_the_end_may_be_long() {
    let whole = plain();
    let blanks = " ".repeat(1000);
    for (name, what, long) in [
        ("spaces", " ", 1 << 20),
        ("newlines", "\n", 1 << 20),
        ("words", " obj", 8 << 20),
        ("numbers and words", "1 objects ", 8 << 20),
        ("words far apart", &format!("{blanks}obj"), 8 << 20),
        ("digits", "1", 8 << 20),
    ] {
        let tail = what.repeat(long / what.len());
        let file = [&whole[..], tail.as_bytes()].concat();
        let outline = program().sizes(Kept::of(&file).open(), || true);
        assert_eq!(outline.map(|it| it.is_damaged), Ok(false), "{name}");
    }
}

/// The page would take the program longer than it has, were 16 MB unpacked for each time that it names them.
#[test]
fn what_a_blank_page_names_many_times_is_looked_through_once() {
    let says = format!("{SMALL}/Resources<</XObject<</X 5 0 R>>>>");
    // Of no kind that is drawn, so it costs the drawing nothing.
    let named = stream(ZLIB, &packed(&vec![b' '; 16 << 20]));
    let file = one(&says, stream("", &b"/X Do ".repeat(20_000)), vec![named]);
    assert!(draw(&file, 0, 100).is_ok());
}

#[test]
fn a_page_whose_content_is_lost_says_so_and_a_blank_one_is_drawn() {
    let long = [RED_HALF, &[b' '; 100]].concat();
    let whole = packed(&long);
    let mut torn = whole.clone();
    // The first instruction, so that nothing shows.
    torn[7..40].fill(b' ');
    let with = |says: &str, content| one(&format!("{SMALL}{says}"), content, vec![]);
    let form = "/Resources<</XObject<</X 9 0 R>>>>";
    for (name, file) in [
        ("torn", with("", stream(ZLIB, &torn))),
        ("no packing", with("", stream(ZLIB, &[7; 100]))),
        ("not there", with("", b"null".to_vec())),
        ("its form isn't there", with(form, stream("", b"/X Do"))),
    ] {
        let came = draw(&file, 0, 100);
        // An object that is null is as if nothing were said, by the standard.
        let expected = if name == "not there" {
            None
        } else {
            Some(Error::Unreadable)
        };
        assert_eq!(came.err(), expected, "{name}");
    }
    let page = "/Contents 9 0 R";
    let missing = pdf(
        &[
            &head("3 0 R")[..],
            &[format!("<</Type/Page{page}{SMALL}>>").into_bytes()],
        ]
        .concat(),
        "",
    );
    assert_eq!(draw(&missing, 0, 100), Err(Error::Unreadable));
    for content in [
        stream(ZLIB, &whole),
        stream(ZLIB, &packed(&[b' '; 100])),
        stream(ZLIB, &packed(b"")),
        stream("", b""),
    ] {
        assert!(draw(&with("", content), 0, 100).is_ok());
    }
    // What shows of a page is no less for what is torn after it.
    let mut torn = whole;
    torn[90..].fill(b' ');
    assert!(draw(&with("", stream(ZLIB, &torn)), 0, 100).is_ok());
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
            Err(Error::Damaged | Error::NoPage(0) | Error::Shapeless | Error::Unreadable) => {
                failed += 1
            }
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
