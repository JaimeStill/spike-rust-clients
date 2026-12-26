# 2026-12-26: Open a copy, its button

The button on what [m3-open-copy](2026-12-26-m3-open-copy.md) built: a person opens a copy of an item's file in the program that
their system has for it.

**It stands beside Download,** which stays first, in every card whose file may be opened (`Item::may_be_opened`), and beneath the facts of a picture and
a PDF, which Mikoshi shows by itself. A text or a file that may not be opened has no button and no word of it
(`copying::a_copy_is_offered_of_what_another_program_may_open_and_of_nothing_else`).

**One line says what it is** before it is pressed: "Opens a copy in another program. Changes there don't come back to Mikoshi." The same line
then says how far the fetch is, that the system was asked, and how it ended. While it is fetched the button is "Stop opening", and a second press at once
is for nothing. "Your system took the copy" is all that is known: whether a program shows it, nothing tells.

**The doubt whether a video plays** is held once, by the item's view, and no longer also in what is shown: a fetch that is stopped shows it again from there.

**The door for made-up parts:** `scripts/check/deps.sh` refuses `mikoshi-app` built with a `testing` feature. It holds for `-p mikoshi-app` alone: a build of the
whole workspace joins the features of all.

**A double click opens one copy,** also where the system answers within it: `Command::OpenCopy` counts as what stops something
(`copying::a_double_click_opens_one_copy`), and what one frame turns is held by the rule of [m3-steady](2026-12-26-m3-steady.md).

**Over a PDF on a phone** the button and its two lines take some 90 points: at 390 by 560 no page shows before a person scrolls.

**Differs from the web client:** it has no such button. A browser opens a download by itself, or its person does.

**Left, each beneath the screen:**

- On Android and iOS nothing opens a copy yet, so the button's answer there is a failure (`native-open/src/phone.rs`).
- The system's question stands by itself, and a program may open behind Mikoshi's window: the opener takes neither the window's name nor a token.
- It goes on where a person leaves the page, and a program then opens over what they do.
- Nothing was tried on a real desktop: no test or capture may open anything on the one it runs on.
- What the real helper says where its program isn't found (`Why::NotFound`) is tried with a made-up helper alone. The real one looks in fixed folders, on purpose.

**The row of the parity matrix, for whoever leads:** I6 gains, after its words on Download: "Open a copy" stands beside it for what another program may open, with how
far it is, a Stop, and each answer in words: `copying::*` in `mikoshi-screens`, `.state/shots/preview/copy-*/`, `picture-copy-*`, `pdf-copy-*`. The web client has none.
