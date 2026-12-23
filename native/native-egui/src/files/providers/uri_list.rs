//! A list of files as the freedesktop desktops write one: `text/uri-list` (RFC 2483), which Wayland's drops bring, and its
//! addresses one by one, which the portal does.

use native_toolkit::{FileList, NoFiles, Refused, Unfit};
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;

/// Reads a list that its source has closed: an address a line, and `#` before a comment. RFC 2483 ends each line, and
/// Chromium, with all that is built on it, leaves the last without an end, so that one is taken as well.
///
/// A source that died while it wrote leaves the same. The last name may then be the start of the one that was meant, which
/// nothing here can tell: the disk is asked for it, and a person is shown it. A cut within an escape is told, and refused.
///
/// # Errors
///
/// As [`FileList::new`].
pub fn read(list: &[u8]) -> Result<FileList, NoFiles> {
    let ended = list.iter().rposition(|byte| *byte == b'\n');
    let (ended, last) = list.split_at(ended.map_or(0, |at| at + 1));
    let ended = ended.split(|byte| *byte == b'\n').filter_map(named);
    let last = named(last).map(|last| {
        if ends_within_escape(last) {
            Err(refused(last, Unfit::NoAddress))
        } else {
            path_of(last)
        }
    });
    FileList::new(ended.map(path_of).chain(last))
}

/// The address on a line, where it has one.
fn named(line: &[u8]) -> Option<&[u8]> {
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    (!line.is_empty() && line[0] != b'#').then_some(line)
}

fn ends_within_escape(line: &[u8]) -> bool {
    matches!(line, [.., b'%']) || matches!(line, [.., b'%', digit] if digit.is_ascii_hexdigit())
}

fn refused(address: &[u8], why: Unfit) -> Refused {
    let name = String::from_utf8_lossy(address).into_owned();
    Refused { name, why }
}

/// Reads the address of a file on this machine (RFC 8089). What comes is the path that was written, or nothing. The
/// WHATWG's URL standard, by which browsers read one, mends much in silence, and a name that is mended is another file's:
/// so this reads the path itself, and refuses what that standard would mend.
pub fn path_of(address: &[u8]) -> Result<PathBuf, Refused> {
    path(address).map_err(|why| refused(address, why))
}

fn path(address: &[u8]) -> Result<PathBuf, Unfit> {
    let text = std::str::from_utf8(address).map_err(|_| Unfit::NoAddress)?;
    let (scheme, rest) = text.split_once(':').ok_or(Unfit::NoAddress)?;
    if !scheme.eq_ignore_ascii_case("file") {
        let is_letter = |it: char| it.is_ascii_alphanumeric() || matches!(it, '+' | '-' | '.');
        let is_scheme = scheme.starts_with(|it: char| it.is_ascii_alphabetic())
            && scheme.chars().all(is_letter);
        return Err(if is_scheme {
            Unfit::NotLocal
        } else {
            Unfit::NoAddress
        });
    }
    // Letters that its writer had to escape, and a space at its end.
    let is_unescaped = |letter: char| letter.is_control() || matches!(letter, '\\' | '?' | '#');
    if text.contains(is_unescaped) || text.ends_with(' ') {
        return Err(Unfit::NoAddress);
    }
    let path = if let Some(rest) = rest.strip_prefix("//") {
        let (host, _) = rest.split_once('/').ok_or(Unfit::NoAddress)?;
        if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") {
            return Err(Unfit::NotLocal);
        }
        &rest[host.len()..]
    } else {
        rest
    };
    let names = path.strip_prefix('/').ok_or(Unfit::NoAddress)?;
    let mut bytes = Vec::with_capacity(path.len());
    for name in names.split('/') {
        let name = unescaped(name);
        // A step, or a slash within a name, leads elsewhere than it says, and a NUL would end it early.
        if matches!(&name[..], b"." | b"..") || name.iter().any(|byte| b"/\0".contains(byte)) {
            return Err(Unfit::NoAddress);
        }
        bytes.push(b'/');
        bytes.extend(name);
    }
    Ok(OsString::from_vec(bytes).into())
}

/// The bytes that a name's escapes stand for. A `%` with no two digits after it stands for itself.
fn unescaped(name: &str) -> Vec<u8> {
    let digit = |byte: u8| char::from(byte).to_digit(16);
    let mut rest = name.as_bytes();
    let mut bytes = Vec::with_capacity(rest.len());
    while let [first, after @ ..] = rest {
        rest = after;
        let mut byte = *first;
        if let (b'%', [high, low, beyond @ ..]) = (first, after)
            && let (Some(high), Some(low)) = (digit(*high), digit(*low))
        {
            byte = (high * 16 + low) as u8;
            rest = beyond;
        }
        bytes.push(byte);
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    fn paths(list: &[u8]) -> Vec<PathBuf> {
        read(list).unwrap().paths().to_vec()
    }

    /// Numbers beneath a limit, by Knuth's generator, the same on every machine.
    fn numbers(mut seed: u32) -> impl FnMut(usize) -> usize {
        move |most| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) as usize % most
        }
    }

    /// Each name comes as it is on the disk, whichever way its line ends, with comments and empty lines left out.
    #[test]
    fn a_list_names_its_files() {
        let files = [
            ("file:///plain.txt", "/plain.txt"),
            (
                "file:///with%20spaces%20&%20100%25.txt",
                "/with spaces & 100%.txt",
            ),
            ("file:///a%23b%3Fc.txt", "/a#b?c.txt"),
            ("file:///%E6%97%A5%E6%9C%AC.pdf", "/日本.pdf"),
            ("file:///日本.pdf", "/日本.pdf"),
            ("file:///not escaped.txt", "/not escaped.txt"),
            ("file:///100%.txt", "/100%.txt"),
            ("file:///..a...b", "/..a...b"),
            ("file:///C:", "/C:"),
            ("file:/a", "/a"),
            ("FILE://localhost/a", "/a"),
        ];
        for end in ["\r\n", "\n"] {
            let mut list = format!("# copied{end}{end}");
            for (address, _) in &files {
                list += &format!("{address}{end}");
            }
            assert_eq!(
                paths(list.as_bytes()),
                files.map(|(_, path)| PathBuf::from(path))
            );
        }
        let unnamed = [b"/caf\xe9".to_vec()].map(OsString::from_vec);
        assert_eq!(
            paths(b"file:///caf%E9\n"),
            unnamed.map(PathBuf::from),
            "not UTF-8"
        );
    }

    /// Chromium's lists: the version that is out now, and the one after it.
    #[test]
    fn a_last_line_needs_no_end() {
        for list in ["file:///a%20b\nfile:///c", "file:///a%20b\r\nfile:///c"] {
            let due = ["/a b", "/c"].map(PathBuf::from);
            assert_eq!(paths(list.as_bytes()), due, "{list:?}");
        }
        assert_eq!(paths(b"file:///one"), [PathBuf::from("/one")]);
    }

    /// A source that dies as it writes ends its list anywhere. What was written before stands, and of the last name comes
    /// its start at most, letter for letter, or it is refused: never a name that no part of the list has.
    #[test]
    fn a_list_that_is_cut_names_no_more_than_the_start_of_its_last_file() {
        let list = b"file:///a%20b\r\nfile:///%E6%97%A5\r\nfile:///100%25%2B.txt\r\n";
        let whole = paths(list);
        assert_eq!(whole.len(), 3);
        for end in 1..=list.len() {
            let cut = &list[..end];
            let it = read(cut).unwrap();
            let ended = cut.iter().filter(|byte| **byte == b'\n').count();
            let (before, last) = it.paths().split_at(ended);
            assert_eq!(before, &whole[..ended], "{end}");
            assert!(last.len() + it.refused().len() <= 1, "{end}: {it:?}");
            for last in last {
                let (start, meant) = (last.as_os_str(), whole[ended].as_os_str());
                let is_start = meant
                    .as_encoded_bytes()
                    .starts_with(start.as_encoded_bytes());
                assert!(is_start, "{end}: {last:?} of {meant:?}");
            }
        }
        assert_eq!(read(b""), Err(NoFiles::Empty));
        assert_eq!(read(b"# only words\r\n\r\n"), Err(NoFiles::Empty));
    }

    /// What isn't a file here is refused by itself, by its name, and the files around it arrive.
    #[test]
    fn an_entry_that_is_no_file_here_costs_only_itself() {
        let cases: [(&[u8], Unfit); 26] = [
            (b"sftp://example.org/x.txt", Unfit::NotLocal),
            (b"https://example.org/a.png", Unfit::NotLocal),
            (b"file://elsewhere/tmp/x", Unfit::NotLocal),
            (b"file://C:/x", Unfit::NotLocal),
            (b"data:,x", Unfit::NotLocal),
            (b"relative.txt", Unfit::NoAddress),
            (b"/tmp/x", Unfit::NoAddress),
            (b"/tmp/x:y", Unfit::NoAddress),
            // The standard would start these at the top.
            (b"file:relative.txt", Unfit::NoAddress),
            (b"file:", Unfit::NoAddress),
            (b"file://", Unfit::NoAddress),
            // What hides a name's end.
            (b"file:///a%00b", Unfit::NoAddress),
            (b"file:///a\0b", Unfit::NoAddress),
            // What the standard would drop, turn or trim, and so name another file.
            (b"file:///a?b", Unfit::NoAddress),
            (b"file:///a#b", Unfit::NoAddress),
            (b"file:///a\\b", Unfit::NoAddress),
            (b"file:///a\tb", Unfit::NoAddress),
            (b"file:///a\rb", Unfit::NoAddress),
            (b"file:///a ", Unfit::NoAddress),
            (b" file:///a", Unfit::NoAddress),
            // What leads elsewhere than it says.
            (b"file:///a%2Fb", Unfit::NoAddress),
            (b"file:///a/../b", Unfit::NoAddress),
            (b"file:///a/%2e%2E/b", Unfit::NoAddress),
            (b"file:///a/./b", Unfit::NoAddress),
            (b"file:///a/%2e", Unfit::NoAddress),
            (b"\xff\xfe", Unfit::NoAddress),
        ];
        for (line, why) in cases {
            let list = [b"file:///good\r\n", line, b"\r\nfile:///good\r\n"].concat();
            let list = read(&list).unwrap();
            let name = String::from_utf8_lossy(line);
            assert_eq!(
                list.paths(),
                [PathBuf::from("/good"), PathBuf::from("/good")],
                "{name:?}"
            );
            let refused: Vec<_> = list
                .refused()
                .iter()
                .map(|it| (&*it.name, it.why))
                .collect();
            assert_eq!(refused, [(&*name, why)]);
        }
    }

    /// Whatever bytes a list has, each path that comes of it is whole and has no NUL, and no entry is lost: each is a path
    /// or refused.
    #[test]
    fn any_bytes_come_to_whole_paths_or_refusals() {
        let pieces: [&[u8]; 15] = [
            b"file:///a",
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
        let mut next = numbers(1);
        let (mut came, mut written) = (0, 0);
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
            // Nothing in this one can be refused, whatever stands on the lines around it.
            written += list
                .split(|it| *it == b'\n')
                .filter(|it| it == b"file:///a")
                .count();
            match read(&list) {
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
        assert!(written > 0 && came >= written, "{came} came of {written}");
    }

    /// What comes of an address is the path that was written, letter for letter, or nothing: addresses are made here of
    /// names that are known, by letters written as they are and escaped, and one with a name that leads elsewhere is
    /// refused.
    #[test]
    fn what_comes_is_the_path_that_was_written() {
        // As it is written, and what it stands for.
        let pieces = [
            ("a", "a"),
            ("%41", "A"),
            ("日", "日"),
            ("%E6%9C%AC", "本"),
            (" ", " "),
            ("%20", " "),
            ("%2523", "%23"),
            ("%3F", "?"),
            ("%5C", "\\"),
            (":", ":"),
            ("|", "|"),
            (".", "."),
            ("%2e", "."),
            ("%2E", "."),
            ("%2F", "/"),
            ("%00", "\0"),
        ];
        let mut next = numbers(7);
        let (mut came, mut refused) = (0, 0);
        for _ in 0..20_000 {
            let (mut address, mut meant) = ("file://".to_owned(), String::new());
            let mut is_good = true;
            for _ in 0..=next(3) {
                let letters = (0..=next(3)).map(|_| pieces[next(pieces.len())]);
                let (written, name): (String, String) = letters.collect();
                is_good &= name != "." && name != ".." && !name.contains(['/', '\0']);
                address += &format!("/{written}");
                meant += &format!("/{name}");
            }
            is_good &= !address.ends_with(' ');
            let list = read(format!("{address}\n").as_bytes()).unwrap();
            let paths: Vec<&OsStr> = list.paths().iter().map(|it| it.as_os_str()).collect();
            if is_good {
                assert_eq!(paths, [OsStr::new(&meant)], "{address}");
                came += 1;
            } else {
                assert_eq!(paths, Vec::<&OsStr>::new(), "{address}");
                refused += 1;
            }
        }
        assert!(
            came > 1000 && refused > 1000,
            "{came} came, {refused} refused"
        );
    }
}
