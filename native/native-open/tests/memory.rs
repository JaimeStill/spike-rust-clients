//! How much memory an archive that lies has asked for in one request. A binary of its own, since it looks at what the whole
//! process allocates.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::fs::{self, File};
use std::io::{Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use native_open::opener::{Answer, Opener};

const DOCX: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";

struct Counting;

#[global_allocator]
static ALL: Counting = Counting;

/// The largest that was asked for in one request.
static LARGEST: AtomicUsize = AtomicUsize::new(0);

#[expect(
    unsafe_code,
    reason = "only the global allocator sees every allocation"
)]
// SAFETY: each call goes on to the system's allocator as it came, and a note of its size allocates nothing.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LARGEST.fetch_max(layout.size(), Ordering::Relaxed);
        // SAFETY: the caller's word on `layout` holds for the system's too.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        // SAFETY: as above, and `at` came from the system's.
        unsafe { System.dealloc(at, layout) }
    }
}

/// An archive's last end tells of nothing, and an earlier one, as far from the end as a reader that goes back may look, has
/// the larger record before it, which tells of more than a million parts.
#[test]
fn an_archive_that_tells_of_a_million_parts_asks_for_no_room_for_them_in_one_request() {
    /// Of 64 MiB, none of which is written.
    const LENGTH: u64 = 64 << 20;
    /// How far before the file's end `zip` 9.10.1 looks for an end, the most of any reader known here.
    const REACH: u64 = 32 + 4 + (1 << 16);
    const RECORD: u64 = 56;
    let at = LENGTH - REACH - 20 - RECORD;
    let parts = at / 47;
    let mut record = b"PK\x06\x06".to_vec();
    record.extend((RECORD - 12).to_le_bytes());
    record.extend([45, 0, 45, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    for number in [parts, parts, parts * 46, parts] {
        record.extend(number.to_le_bytes());
    }
    record.extend(b"PK\x06\x07\0\0\0\0");
    record.extend(at.to_le_bytes());
    record.extend(1_u32.to_le_bytes());
    record.extend(b"PK\x05\x06\0\0\0\0");
    record.extend([0xFF; 14]);
    let mut end = b"PK\x05\x06\0\0\0\0\x01\0\x01\0\0\0\0\0".to_vec();
    end.extend(u32::try_from(LENGTH - 22).unwrap().to_le_bytes());
    end.extend([0, 0]);

    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("memory");
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join("a.docx");
    let mut file = File::create(&path).unwrap();
    file.write_all(b"PK\x03\x04").unwrap();
    for (at, bytes) in [(at, record), (LENGTH - 22, end)] {
        file.seek(SeekFrom::Start(at)).unwrap();
        file.write_all(&bytes).unwrap();
    }
    assert_eq!(file.metadata().unwrap().len(), LENGTH);
    drop(file);

    LARGEST.store(0, Ordering::Relaxed);
    let (tell, told) = mpsc::channel();
    let asking = Opener::over("unix:path=/nobody").open(&path, DOCX, move |it| _ = tell.send(it));
    assert_eq!(told.recv().unwrap(), Answer::Refused);
    drop(asking);
    let largest = LARGEST.load(Ordering::Relaxed);
    assert!(largest <= 1 << 20, "{largest} bytes in one request");
    fs::remove_file(path).unwrap();
}
