# 2026-12-26: Open a copy, its button

The button on what [m3-open-copy](2026-12-26-m3-open-copy.md) built: a person opens a copy of an item's file in the program that
their system has for it.

**It stands beside Download,** which stays first, in every card whose file may be opened (`Item::may_be_opened`), and in the row of "Show the stages", over
its line of words, for a picture and a PDF, which Mikoshi shows by itself. A text or a file that may not be opened has no button and no word of it
(`copying::a_copy_is_offered_of_what_another_program_may_open_and_of_nothing_else`).

**What the button does has one owner,** `State::opens`: from it the control takes its name and its command, and the screen the short words on it.

**The card's words are true of both buttons:** "Open it in a program that reads it, such as LibreOffice or Word." Where this system opens nothing, they
still begin "Download it to open it".

**It isn't there where the system opens nothing,** as on Android and iOS yet: `Opener::here` says so, once, as the client opens
(`copying::a_system_that_opens_nothing_is_offered_none`). Once a phone's share sheet is built, the button comes by itself.

**Another try is offered only where it may go well:** `Answer::Unable`, such as a desktop without a portal, says what to do and no more.

**One line says what it is** before it is pressed: "Opens a copy in another program. Changes there don't come back to Mikoshi." The same line
then says how far the fetch is, that the system was asked, and how it ended. While it is fetched the button is "Stop opening", and a second press at once
is for nothing. "Your system took the copy" is all that is known: whether a program shows it, nothing tells.

**The doubt whether a video plays** is held once, by the item's view, and no longer also in what is shown: a fetch that is stopped shows it again from there.

**The door for made-up parts:** `scripts/check/deps.sh` refuses `mikoshi-app` built with a `testing` feature. It holds for `-p mikoshi-app` alone: a build of the
whole workspace joins the features of all.

**A double click opens one copy,** whatever the system answers within it and the button says by then: `Command::starts`, on the rule of
[m3-starts](2026-12-26-m3-starts.md) (`copying::a_double_click_opens_one_copy`). The same holds for all that starts what goes on by itself: a small
file was saved twice by a double click on Download, and is saved once now (`item::a_double_click_saves_a_small_file_once`). A second press of
Upload opened no second dialog, but was told that one is open already. A row that reads more of a tree says no, as every row does.
"Save session" says no too: it is a check box, and the second of two quick clicks turns it back
(`keeping::tests::two_quick_clicks_leave_the_session_as_it_was`, on both backends). The contract refuses anything but a button or a link that says it starts
something. A stepper is drawn from buttons, so it isn't caught there. While the first click is being sent the box is refused, as every change is, so a second click within that time turns nothing.

**What a tester stumbled over in the words, mended:** a portal that went away was told of twice ("wasn't opened. It wasn't opened: …"); what is
announced says, as the card does, where a copy that was changed is kept; and a document that says that it holds a macro is told apart from
one that isn't what its name says (`Answer::Macro`). An apostrophe is the straight one in all of the client's words, as in the web client's and the
service's: 24 lines had the curly one, and `scripts/check/apostrophes.sh` refuses it in the code.

**Over a PDF on a phone** the button takes no row of its own, and its line of words stands beneath the row.

**Differs from the web client:** it has no such button. A browser opens a download by itself, or its person does.

**Left, each beneath the screen:**

- Where the system names no downloads folder, Download asks for a place by a dialog that isn't built (`Pick::Place`), so it does nothing. That is older than
  this.
- The system's question stands by itself, and a program may open behind Mikoshi's window: the opener takes neither the window's name nor a token.
- It goes on where a person leaves the page, and a program then opens over what they do.
- Nothing was tried on a real desktop: no test or capture may open anything on the one it runs on.
- What the real helper says where its program isn't found (`Why::NotFound`) is tried with a made-up helper alone. The real one looks in fixed folders, on purpose.

**The row of the parity matrix, for whoever leads:** I6 gains, after its words on Download: "Open a copy" stands beside it for what another program may open, with how
far it is, a Stop, and each answer in words: `copying::*` in `mikoshi-screens`, `.state/shots/preview/copy-*/`, `picture-copy-*`, `pdf-copy-*`. The web client has none.
