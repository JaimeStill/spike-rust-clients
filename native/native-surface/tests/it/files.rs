//! The list of files from outside, whichever system gave it: what it takes, what it refuses, and what costs the whole
//! list.

use native_surface::{FileList, Files, NoFiles, Point, Refused, Unfit};
use std::path::PathBuf;

/// The path of a file by this name, at the top of this system's disk.
fn at_top(name: &str) -> PathBuf {
    let top = if cfg!(windows) { "C:\\" } else { "/" };
    PathBuf::from(format!("{top}{name}"))
}

/// An entry that a system's reader has refused already.
fn refused(name: &str) -> Refused {
    let why = Unfit::NotLocal;
    Refused {
        name: name.to_owned(),
        why,
    }
}

/// A list may hold so many entries, those that are refused too, and weigh so much, and not one more of either. What makes
/// them is asked for no more than that, so that a list without an end is given up too.
#[test]
fn a_list_over_a_limit_is_refused_whole() {
    let most = FileList::MOST_FILES;
    let of = |good: usize, bad: usize| {
        let good = std::iter::repeat_n(Ok(at_top("a")), good);
        FileList::new(good.chain(std::iter::repeat_n(Err(refused("web")), bad)))
    };
    let list = of(most - 1, 1).unwrap();
    assert_eq!((list.paths().len(), list.refused().len()), (most - 1, 1));
    for (good, bad) in [(most + 1, 0), (most, 1), (0, most + 1)] {
        assert_eq!(of(good, bad), Err(NoFiles::TooMany));
    }
    let mut asked = 0;
    let endless = std::iter::repeat_with(|| {
        asked += 1;
        Ok(at_top("a"))
    });
    assert_eq!(FileList::new(endless), Err(NoFiles::TooMany));
    assert_eq!(asked, most + 1);

    let first = at_top("a");
    let rest = FileList::MOST_BYTES - first.as_os_str().len();
    for (over, is_taken) in [(0, true), (1, false)] {
        let long = "x".repeat(rest + over);
        let own = at_top(&long[at_top("").as_os_str().len()..]);
        for entry in [Ok(own), Err(refused(&long))] {
            let list = FileList::new([Ok(first.clone()), entry]);
            assert_eq!(list.is_ok(), is_taken, "{over} over");
            assert!(is_taken || list == Err(NoFiles::TooLong));
        }
    }
}

/// A list that names nothing is no files, and not an empty list of them.
#[test]
fn a_list_of_nothing_is_no_files() {
    assert_eq!(FileList::new([]), Err(NoFiles::Empty));
}

/// A path is held to be whole, with no NUL in it, whoever gives it, and costs the others nothing where it isn't.
#[test]
fn a_path_that_starts_nowhere_or_hides_its_end_is_refused() {
    let own = at_top("a");
    let mut broken = vec![PathBuf::from("a"), PathBuf::new(), at_top("a\0b")];
    if cfg!(windows) {
        // A drive alone is wherever a program last was on it.
        broken.extend(["C:", "C:a", "\\a", "/a"].map(PathBuf::from));
    }
    let count = broken.len();
    let entries = broken.into_iter().chain([own.clone()]).map(Ok);
    let list = FileList::new(entries).unwrap();
    assert_eq!(list.paths(), [own]);
    let refused: Vec<Unfit> = list.refused().iter().map(|it| it.why).collect();
    assert_eq!(refused, vec![Unfit::NoAddress; count]);
}

/// What the disk says of a path refuses that one alone, after those that were refused before.
#[test]
fn what_the_disk_says_refuses_one_by_one() {
    let (folder, file) = (at_top("folder"), at_top("file"));
    let entries = [Err(refused("web")), Ok(folder.clone()), Ok(file.clone())];
    let list = FileList::new(entries).unwrap();
    let list = list.refuse(|path| path.ends_with("folder").then_some(Unfit::Folder));
    assert_eq!(list.paths(), [file]);
    let folder = Refused {
        name: folder.display().to_string(),
        why: Unfit::Folder,
    };
    assert_eq!(list.refused(), [refused("web"), folder]);
}

#[test]
fn files_say_where_they_are_only_where_the_system_told_it() {
    let at = Some(Point::new(3.0, 4.0));
    let files = Err(NoFiles::Empty);
    assert_eq!(Files::Over(at).at(), at);
    let dropped = Files::Dropped {
        files: files.clone(),
        at,
    };
    assert_eq!(dropped.at(), at);
    assert_eq!(Files::Picked(files).at(), None);
    assert_eq!(Files::Over(None).at(), None);
}
