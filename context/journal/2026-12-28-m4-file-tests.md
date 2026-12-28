# What no test noticed in a file on its way

2026-12-28, branch `m4-file-tests`, issue 76, for the critical base "A file arrives whole, once, and is the one that was chosen".

`cargo mutants` on `native-http/src/file.rs` against that crate's own tests: 118 changes, 19 missed, 1 timed out, 14 that don't build (at 4efef2c0, 13 minutes on the other machine).

- **Two were loops of ours that nothing could reach,** and they are gone. `Partial::create` tried again where its name was taken, though `beside` gives each name once; with any
  other error taken for that, it would have gone round for ever. `copy_whole` went on after a read that was interrupted, which `read_to_end` does itself.
- **Two could have cost a person something.** `read_whole` could have said of a file that can't be opened that there is none, so that what is kept there would be written over;
  and a name whose last point is followed by more than 200 characters could have ended the program. Both hold today, and are tested now.
- **The rest are tested by what was there already, asked more closely:** how far the reading of a file is told, block by block; a name that can't be made isn't tried with a number; and
  a file is copied whole or what was there stays, which only the crate above had tested.
- **Left:** a read that fails on an open file, for which no test has a disk that breaks; `<` against `<=` at the end of a lock's patience, which is the same to anybody; and four in the
  part for Windows, where the uploads' own tests would see them and `cargo mutants` didn't run.
