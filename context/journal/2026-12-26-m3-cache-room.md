# M3: one large recording no longer empties the cache of files (issue 261)

- **A large file has a place of its own.** Of the files over an eighth of the cache's room only the newest stays, and it doesn't count. So a
  recording of 1 GB takes nothing from the pages and pictures that were kept. The most that can lie there is the 1 GiB of the room, one such file
  of up to 1 GB, and what is being written. Browsers draw a line at an eighth too, but keep nothing over it.
- **What was used longest ago goes first.** Until now it was what was *put* there longest ago, whatever the issue said: to be found is a use now,
  and is noted by the file's own time. Nothing is weighed by its size.
- **A clock that was set back:** a time that is still to come was before the change, and so before all others. One of less than a minute ahead is
  of now: a share's server stamps by its own clock.
- **Two that look for one file at once both find it.** The first draft noted a use by the file's time, and the one still reading took that for a
  change and failed. What is found goes by its digest alone now (review;
  `cache::one_that_is_found_twice_at_once_is_found_by_both`, at each step of the reading). One that is made shorter as it is read isn't found,
  and is fetched again, where that was an error.

**A file that is open as it goes** is read to its end, on Linux and on Windows, by the test that CI runs on each. A path that was handed out and
isn't opened yet may be gone, if another window puts a large one in that moment. Then the client says that it can't be opened, and to try again
fetches it. A sound that plays has the file open and never looks for it by its name again
(`decoding::it_is_read_by_the_file_that_was_opened_and_never_by_its_name_again` in `native-sound`).

**Evidence.** `cache::*` in `native-http` (10), eleven planted faults, each seen, one of them only after its test was mended, and four more for what the review changed. 30 runs one after the
other of the first eight, with the one of two clients among them.

**Left:** a way for a person to see what is kept and to clear it. It needs a place in the settings, and isn't M3's.
