//! The list of files from outside, whoever wrote it: what it takes, what it refuses, and what costs the whole list.

use native_toolkit::{FileList, NoFiles, Unfit};
use std::path::PathBuf;

/// The address of a file by this name, escaped already, at the top of this system's disk, and its path unescaped.
fn at_top(escaped: &str, name: &str) -> (String, PathBuf) {
    let (address, top) = if cfg!(windows) {
        ("file:///C:/", "C:\\")
    } else {
        ("file:///", "/")
    };
    (
        format!("{address}{escaped}"),
        PathBuf::from(format!("{top}{name}")),
    )
}

fn paths(list: &[u8]) -> Vec<PathBuf> {
    match FileList::read(list) {
        Ok(it) => it.paths().to_vec(),
        Err(why) => panic!("{why}"),
    }
}

/// Each name comes as it is on the disk, whichever way its line ends, with comments and empty lines left out.
#[test]
fn a_list_names_its_files() {
    let files = [
        ("plain.txt", "plain.txt"),
        ("with%20spaces%20&%20100%25.txt", "with spaces & 100%.txt"),
        ("a%23b%3Fc.txt", "a#b?c.txt"),
        ("%E6%97%A5%E6%9C%AC.pdf", "日本.pdf"),
        ("日本.pdf", "日本.pdf"),
        ("not escaped.txt", "not escaped.txt"),
    ]
    .map(|(escaped, name)| at_top(escaped, name));
    for end in ["\r\n", "\n"] {
        let mut list = format!("# copied{end}{end}");
        for (address, _) in &files {
            list += &format!("{address}{end}");
        }
        assert_eq!(paths(list.as_bytes()), files.clone().map(|(_, path)| path));
    }
    let (address, path) = at_top("a", "a");
    let own = address.replace("file:///", "FILE://localhost/");
    assert_eq!(paths(format!("{own}\n").as_bytes()), [path]);
}

/// A list that ends anywhere within a line is refused whole, so that no name ever comes that wasn't in it: a source that
/// dies as it writes leaves such a one.
#[test]
fn a_list_that_is_cut_never_names_another_file() {
    let files = ["a%20b", "%E6%97%A5", "c"].map(|name| at_top(name, "").0);
    let list = files.map(|it| it + "\r\n").concat();
    let whole = paths(list.as_bytes());
    assert_eq!(whole.len(), 3);
    for end in 0..=list.len() {
        let cut = &list.as_bytes()[..end];
        match FileList::read(cut) {
            Ok(it) => {
                assert!(cut.ends_with(b"\n"), "{end}");
                assert_eq!(it.paths(), &whole[..it.paths().len()], "{end}");
            }
            Err(why) if end == 0 => assert_eq!(why, NoFiles::Empty),
            Err(why) => assert_eq!(why, NoFiles::CutShort, "{end}"),
        }
    }
}

/// What isn't a file here is refused by itself, by its name, and the files around it arrive.
#[test]
fn an_entry_that_is_no_file_here_costs_only_itself() {
    let top = at_top("", "").0;
    let first = |rest: &str| format!("{top}{rest}").into_bytes();
    let cases: Vec<(Vec<u8>, Unfit)> = vec![
        (b"sftp://example.org/x.txt".to_vec(), Unfit::NotLocal),
        (b"https://example.org/a.png".to_vec(), Unfit::NotLocal),
        (b"file://elsewhere/tmp/x".to_vec(), Unfit::NotLocal),
        (b"data:,x".to_vec(), Unfit::NotLocal),
        (b"relative.txt".to_vec(), Unfit::NoAddress),
        (b"/tmp/x".to_vec(), Unfit::NoAddress),
        // The standard would start this at the top.
        (b"file:relative.txt".to_vec(), Unfit::NoAddress),
        (b"file:".to_vec(), Unfit::NoAddress),
        // What hides a name's end.
        (first("a%00b"), Unfit::NoAddress),
        (first("a\0b"), Unfit::NoAddress),
        // What the standard would drop, turn or trim, and so name another file.
        (first("a?b"), Unfit::NoAddress),
        (first("a#b"), Unfit::NoAddress),
        (first("a\\b"), Unfit::NoAddress),
        (first("a\tb"), Unfit::NoAddress),
        (first("a\rb"), Unfit::NoAddress),
        (first("a "), Unfit::NoAddress),
        (b" file:///a".to_vec(), Unfit::NoAddress),
        (b"\xff\xfe".to_vec(), Unfit::NoAddress),
    ];
    let (address, path) = at_top("good", "good");
    for (line, why) in cases {
        let mut list = format!("{address}\r\n").into_bytes();
        list.extend(&line);
        list.extend(format!("\r\n{address}\r\n").as_bytes());
        let list = FileList::read(&list).unwrap();
        let name = String::from_utf8_lossy(&line);
        assert_eq!(list.paths(), [path.clone(), path.clone()], "{name:?}");
        let refused: Vec<_> = list
            .refused()
            .iter()
            .map(|it| (&*it.name, it.why))
            .collect();
        assert_eq!(refused, [(&*name, why)]);
    }
}

/// A list may hold so many entries, those that are refused too, and weigh so much, and not one more of either.
#[test]
fn a_list_over_a_limit_is_refused_whole() {
    let (address, path) = at_top("a", "a");
    let lines = |good: usize, bad: usize| {
        let good = format!("{address}\n").repeat(good);
        good + &"https://example.org\n".repeat(bad)
    };
    let most = FileList::MOST_FILES;
    let read = FileList::read(lines(most - 1, 1).as_bytes()).unwrap();
    assert_eq!((read.paths().len(), read.refused().len()), (most - 1, 1));
    for list in [lines(most + 1, 0), lines(most, 1), lines(0, most + 1)] {
        assert_eq!(FileList::read(list.as_bytes()), Err(NoFiles::TooMany));
    }
    let mut list = format!("{address}\n#");
    list += &"x".repeat(FileList::MOST_BYTES - list.len() - 1);
    assert_eq!(
        paths((list.clone() + "\n").as_bytes()),
        std::slice::from_ref(&path)
    );
    assert_eq!(
        FileList::read((list + "x\n").as_bytes()),
        Err(NoFiles::TooLong)
    );

    // As a system or a portal gives them.
    let of = |count| FileList::from_paths(vec![path.clone(); count]);
    assert_eq!(of(most).unwrap().paths().len(), most);
    assert_eq!(of(most + 1), Err(NoFiles::TooMany));
    let long = path.join("x".repeat(FileList::MOST_BYTES));
    assert_eq!(FileList::from_paths([long]), Err(NoFiles::TooLong));
    let of = |count| FileList::from_addresses(&vec![address.clone(); count]);
    assert_eq!(of(most).unwrap().paths().len(), most);
    assert_eq!(of(most + 1), Err(NoFiles::TooMany));
    let long = address.clone() + &"x".repeat(FileList::MOST_BYTES);
    assert_eq!(FileList::from_addresses(&[long]), Err(NoFiles::TooLong));
}

/// A list that names nothing is no files, and not an empty list of them.
#[test]
fn a_list_of_nothing_is_no_files() {
    for list in ["", "\r\n", "\n\n", "# only words\r\n"] {
        assert_eq!(
            FileList::read(list.as_bytes()),
            Err(NoFiles::Empty),
            "{list:?}"
        );
    }
    assert_eq!(FileList::from_paths([]), Err(NoFiles::Empty));
    assert_eq!(FileList::from_addresses(&[]), Err(NoFiles::Empty));
}

/// Paths that a system gives as such are held to the same: whole ones, with no NUL in them.
#[test]
fn a_path_that_starts_nowhere_or_hides_its_end_is_refused() {
    let (_, path) = at_top("a", "a");
    let hidden = path.with_file_name("a\0b");
    let list = FileList::from_paths([PathBuf::from("a"), path.clone(), hidden]).unwrap();
    assert_eq!(list.paths(), [path]);
    let refused: Vec<Unfit> = list.refused().iter().map(|it| it.why).collect();
    assert_eq!(refused, [Unfit::NoAddress; 2]);
}

/// What the disk says of a path refuses that one alone, after those that were refused before.
#[test]
fn what_the_disk_says_refuses_one_by_one() {
    let (folder, file) = (at_top("folder", "folder"), at_top("file", "file"));
    let list = format!("https://example.org\n{}\n{}\n", folder.0, file.0);
    let list = FileList::read(list.as_bytes()).unwrap();
    let list = list.refuse(|path| path.ends_with("folder").then_some(Unfit::Folder));
    assert_eq!(list.paths(), [file.1]);
    let refused: Vec<_> = list
        .refused()
        .iter()
        .map(|it| (it.name.clone(), it.why))
        .collect();
    let folder = folder.1.display().to_string();
    let web = "https://example.org".to_owned();
    assert_eq!(refused, [(web, Unfit::NotLocal), (folder, Unfit::Folder)]);
}

/// Whatever bytes a list has, each path that comes of it is whole and has no NUL, and no entry is lost: each is a path or
/// refused.
#[test]
fn any_bytes_come_to_whole_paths_or_refusals() {
    let pieces: [&[u8]; 14] = [
        b"file:",
        b"//",
        b"/",
        b"C:",
        b"..",
        b"%00",
        b"%2e%2e",
        b"%",
        b"localhost",
        b"a",
        b"\xff",
        b"?",
        b"\0",
        b"\n",
    ];
    // Knuth's generator, the same on every machine.
    let mut seed = 1_u32;
    let mut next = |most: usize| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 16) as usize % most
    };
    let mut came = 0;
    for _ in 0..20_000 {
        let mut list: Vec<u8> = Vec::new();
        for _ in 0..=next(12) {
            list.extend(pieces[next(pieces.len())]);
        }
        list.push(b'\n');
        let lines = list
            .split(|it| *it == b'\n')
            .filter(|it| !it.is_empty())
            .count();
        match FileList::read(&list) {
            Ok(it) => {
                assert_eq!(it.paths().len() + it.refused().len(), lines);
                came += it.paths().len();
                for path in it.paths() {
                    let is_whole = path.is_absolute() && !path.to_string_lossy().contains('\0');
                    assert!(is_whole, "{path:?} of {:?}", String::from_utf8_lossy(&list));
                }
            }
            Err(why) => assert_eq!((why, lines), (NoFiles::Empty, 0)),
        }
    }
    assert!(came > 50, "only {came} paths came at all");
}
