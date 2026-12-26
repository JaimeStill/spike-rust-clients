# 2026-12-26: Download asks for a place where the system names no folder

Where a system names no folder for downloads, Download did nothing and said nothing. Now the system's own dialog asks for a place, by the item's name
made safe (`Item::file_name`), and the download goes on as any other.

- **The dialog that chooses files saves one too.** `Backend::pick` takes a `Dialog`, for files or for a place, and `Picking` stays the one owner of "a dialog
  of the system's is open", for both. The desktop's portal is asked by `SaveFile` of the same interface (`current_name`), macOS and Windows by `rfd`'s `save_file`, and a
  phone says that it has none.
- **The answer is of the kind that was asked for:** `Files::Placed`, one whole path, and never files to take. The disk isn't asked about it, as nothing has to be there yet.
- **Dismissed, it says that nothing is saved.** Without a dialog, or where it fails, it says why and what would mend it.
- **The upload dialog's going closes its own ask alone,** and not the one for a place. Which of them is open `Picking` alone knows (`Backend::is_placing`): a
  copy of that in the screen went stale where both were asked for in one frame, and no files dialog was closed after that.

Tried by `where_no_folder_is_known_the_person_chooses_a_place` and `a_file_that_gets_no_place_is_not_saved_and_says_so` in `mikoshi-screens`, the contract's
`a_place_is_asked_for_by_the_same_dialog` on both backends, `an_answer_is_of_the_kind_that_was_asked_for` in `native-surface`, and a made-up portal in `native-egui`.

**Differs from the web client:** there the browser has the folder, or asks by itself.

**Left:**

- No real dialog was opened, on any system: no test or capture may open one on the desktop it runs on. `rfd`'s part is compiled alone.
- The system asks whether a file that is there may be replaced. We don't replace it: the download takes the next free name, as "plan (1).pdf", and says so
  (`Claim`). It errs to keeping both.
- In a sandbox, as Flatpak's, the portal gives a path where that one name alone may be written. The `.part` beside it, and a numbered name, fail there, and
  the download says why. The client isn't sandboxed today.
- The notice of the download leads to the context that is chosen as the place comes, which may be another than the one it was asked in, if the person went on.
