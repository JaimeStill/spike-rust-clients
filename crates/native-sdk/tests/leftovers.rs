//! What a crash left of a save goes the next time, and nothing beside it.

#[cfg(test)]
mod support;

use std::fs;
use std::path::PathBuf;

use mikoshi_fixture::server::wait_for_close;
use native_sdk::client::Client;
use native_sdk::leftovers::Leftovers;
use support::saving::{CONTENT, names, promise, whole};
use support::{Service, eventually, folder, runtime, write};

async fn save(client: Client, to: PathBuf, leftovers: Leftovers) {
    if let Ok(download) = client.download(&["content"]).await {
        let saved = download.save(&to, promise(), Some(&leftovers), |_| {});
        _ = saved.await;
    }
}

/// How many notes there are, in the folders of every program.
fn notes(state: &std::path::Path) -> usize {
    let folders = fs::read_dir(state)
        .into_iter()
        .flatten()
        .flatten()
        .map(|it| it.path());
    let notes = folders.filter(|it| it.is_dir()).flat_map(|it| names(&it));
    notes.filter(|it| it.ends_with(".json")).count()
}

/// The crash is made by putting back what was there in the middle of a save.
#[test]
fn what_a_crash_left_of_a_save_goes_and_nothing_else() {
    let service = Service::scripted(&[|stream| {
        write(stream, "HTTP/1.1 200 T\r\ncontent-length: 25\r\n\r\nwhat");
        wait_for_close(stream);
    }]);
    let folder = folder("leftovers");
    let (state, desk) = (folder.join("state"), folder.join("desk"));
    fs::create_dir(&desk).unwrap();
    let others = [
        ".notes.part",
        ".tape.txt.12-mine.part",
        "a.part",
        ".tape.txt..part",
        ".tape.txt.1-2-3.part",
    ];
    for name in others {
        fs::write(desk.join(name), "a person's").unwrap();
    }
    let runtime = runtime();
    let leftovers = Leftovers::open(&state).unwrap();
    let saving = save(service.client(), desk.join("tape.txt"), leftovers.clone());
    let saving = runtime.spawn(saving);
    eventually(|| names(&desk).len() > others.len());
    let half = names(&desk);
    let half = half.iter().find(|it| !others.contains(&&***it)).unwrap();

    let running = Leftovers::open(&state).unwrap();
    runtime.block_on(running.clear());
    assert!(desk.join(half).exists(), "its program still runs");

    let own = fs::read_dir(&state).unwrap().flatten().map(|it| it.path());
    let own = own.filter(|it| it.is_dir() && names(it).contains(&"0.json".to_owned()));
    let note = own.last().unwrap().join("0.json");
    let note = fs::read(note).unwrap();
    drop((saving, leftovers, running));
    service.served();
    eventually(|| !desk.join(half).exists());
    // The one that was cancelled has nothing left but its note.
    eventually(|| {
        runtime.block_on(Leftovers::open(&state).unwrap().clear());
        notes(&state) == 0
    });
    let ended = state.join("1-1");
    let away = folder.join("away");
    for (desk_is_there, is_file) in [(false, true), (true, true), (true, false)] {
        _ = fs::create_dir_all(&ended);
        fs::write(ended.join("0.json"), &note).unwrap();
        if is_file {
            fs::write(desk.join(half), "what").unwrap();
        } else {
            fs::create_dir(desk.join(half)).unwrap();
        }
        if !desk_is_there {
            fs::rename(&desk, &away).unwrap();
        }
        let next = Leftovers::open(&state).unwrap();
        runtime.block_on(next.clear());
        if !desk_is_there {
            fs::rename(&away, &desk).unwrap();
            assert_eq!(notes(&state), 1, "it stays noted while its disk is away");
            drop(next);
            runtime.block_on(Leftovers::open(&state).unwrap().clear());
        }
        assert_eq!(desk.join(half).exists(), !is_file, "a folder isn't ours");
        for name in others {
            assert_eq!(fs::read_to_string(desk.join(name)).unwrap(), "a person's");
        }
    }
    assert_eq!(notes(&state), 0);
}

#[test]
fn a_save_that_ends_leaves_no_note() {
    let folder = folder("leftovers-none");
    let (state, desk) = (folder.join("state"), folder.join("desk"));
    fs::create_dir(&desk).unwrap();
    let leftovers = Leftovers::open(&state).unwrap();
    let service = Service::scripted(&[
        |stream| whole(stream, CONTENT, "25"),
        |stream| whole(stream, b"what was said on the tap3", "25"),
    ]);
    for _ in 0..2 {
        let to = desk.join("tape.txt");
        runtime().block_on(save(service.client(), to, leftovers.clone()));
        assert_eq!(names(&desk), ["tape.txt"]);
        assert_eq!(fs::read(desk.join("tape.txt")).unwrap(), CONTENT);
        assert_eq!(notes(&state), 0);
    }
}
