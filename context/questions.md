# Questions for Jaime

Each has the default the work proceeds on. An answer moves to a decision record.

| # | Question | Default | Asked |
|---|----------|---------|-------|
| A15 | Should the app open a location given from outside, such as a link of the web client's or one handed to a copy that is running? The browser gives the web client that | Not yet: a location comes from inside the app, or from where it was left | 2026-12-22 |
| A20 | What does a dropped folder do? | It is refused, with a short reason: a large one is easily dropped by mistake | 2026-12-23 |
| A21 | Are dropped files listed first, and sent once the person says "Upload N files"? The web client sends them at once, as files that were picked are sent here | Yes: a drop is easily an accident, and a list that was cut short can name another real file ([0013](../docs/decisions/0013-files-in.md)) | 2026-12-23 |
| A22 | How long may a double click take? Here the second press came within 0.3 s, as in egui. GTK 4 gives it 0.4 by default and Windows 0.5, and a person can set it longer. A slower double click on an option still presses what stands beneath | Each system's usual time since 2026-12-26: 0.4 s on Linux, 0.5 s on Windows and macOS, 0.3 s on Android. It was 0.3 s everywhere, until a tester's two clicks 0.31 s apart opened a file twice. The price: a second click meant apart, within that time on what the first one started or stopped, does nothing, such as Play and then Pause. The person's own setting is issue 306. The lead changed this alone; to go back is 0.3 s everywhere | 2026-12-26 |
| A23 | What is a press for that lands on what is told over the page, such as why something couldn't be done? It lies over nothing that can be pressed where there is room; in a small window with the largest text there may be none | It is for what is told, which the person sees there: that goes, and nothing beneath it is pressed | 2026-12-25 |
| A24 | Does the second press of a double click on Stop send the draft, where Send has come there by then? By your 120 ms alone it would from then on, until the time of a double click (A22) | No, nor does one on Send stop the answer: nobody means both by one double click, and a message can't be taken back. This is the lead's reading of your rule, for you to undo. Two clicks further apart act as they did | 2026-12-25 |
| A26 | How large a PDF loads by itself? By your rule for texts, at or below a size it loads, and above it the person chooses | Up to 32 MB by itself, up to 64 by "Load the content", and above that the file alone, as for pictures: its bytes lie on the disk, where a text's take many times their size in memory | 2026-12-25 |

## Decided in Jaime's absence, for Jaime to undo

On 2026-12-25 Jaime left the questions of product and order to the lead. Each of these stands until Jaime says otherwise, and none waits
for an answer.

| # | Decision | Why | Date |
|---|----------|-----|------|
| A49 | Whether a person keeps a file open while asking about it: until Jaime says, the layouts are built both ways | It decides between the layouts `places` and `split`, which the drawing calls "Side by side" | 2026-12-28 |
| A51 | Whether what is being processed is shown for everyone's files or a person's own: everyone's, until Jaime says | It is what the service can tell today | 2026-12-28 |
| A52 | The monospaced font stays in headings and buttons and leaves the lists, until Jaime says | It gives the app some character, and makes long names harder to scan. It changes what row P4 of [parity](parity.md) was judged by, and the choice of type in the settings stays | 2026-12-28 |
| A53 | In the layout "Places" C goes from the chats to the contexts, with the files that were open there, and so nothing puts the list of chats away while a chat shows. Today's layout has no new button: T leads to all chats from anywhere, and so does "All chats" beside a context's sessions | Jaime chose C for the contexts, wherever a person is. One more button gave the header a third row on a phone | 2026-12-28 |
| A54 | A quick second click where a question has just opened, as over Delete: may it answer the question? It does today where the question's own Delete lies under the pointer, or where the click was made while a slow frame still drew it. The narrow mend holds the second press of a double click from what opened under it since the first, and takes that press from whoever meant both | Leave it: each click acts on what is under it, however soon. From the bar's own button the layout keeps the question's Delete from under the pointer, and a double click there deletes nothing in any window that is tested | 2026-12-28 |
| A48 | The keys for going back, forward and home: Shift+H and Shift+L for back and forward, as Vimium has them, beside Alt with an arrow; `~` and Alt+Home for home. Jaime had thought of Shift+H for home | Shift+H for home would leave back and forward without a pair that is known from elsewhere. The letters work outside a field only. On many keyboards `~` is a dead key, which takes two presses, or needs AltGr, and few Mac keyboards have a Home key, so one of the two may be missing and on some Macs both are awkward. A key is one line to change | 2026-12-28 |
| A29 | A call that is gone keeps its place, with "This call no longer waits." where its buttons were, and the one that comes next stands beneath it. A press on the gone card does nothing. It stays while any of it is in view and another call waits, on whichever side, whatever the person presses; where none waits it goes by a press or a key elsewhere. **The price:** where the whole session fits in its window, it stays until the other calls are decided. **The limit:** one that is out of view as it goes leaves no card, and the line on what is left says that the other went | Another call that slid into its place could be approved by a press meant for the first | 2026-12-28 |
| A30 | The half second in which a button takes no press (A28) holds for Approve, Deny and "Always allow", and begins again as a button comes to do something else; not for what can be taken back | None of these can be taken back once sent. Deleting can't either, but asks in a dialog of its own first | 2026-12-25 |
| A31 | A list, a conversation or a page that couldn't be read again keeps what it showed, and "Not updating" stands where its title does. What a person was writing stays in every case | Old words with a sign are worth more than an empty page | 2026-12-26 |
| A32 | A session that was deleted, or that the service now refuses, leaves the page, all but what was being written. The words of a deleted one could also stay until the person leaves, if Jaime prefers that | They are no longer the person's to read | 2026-12-26 |
| A33 | Until a person acts, the focus isn't told to be anywhere: the first Tab comes to the first one, and Return or Space at launch only shows where the focus is | A key must not press what nothing showed | 2026-12-26 |
| A34 | Leaving a recording stops it, and coming back starts at its beginning. How loud it is, and whether it is muted, hold for the next one until the app closes | One sound with one place to stop it | 2026-12-25 |
| A35 | No choice of speed for a recording in M3 | The browser's own player has it in a menu; it's on the list of differences (issue 110) | 2026-12-26 |
| A36 | On Linux a recording in AAC plays by the video helper, with the system's own codecs, and the card names the package where one is missing. On macOS and Windows it is saved | By A16 to A19 the helper may use them, and most `.m4a` files are AAC | 2026-12-26 |
| A37 | "Open a copy" hands a read-only copy, kept in the client's own folder, to the program that the system names for it. It goes after 7 days or beyond 2 GB, never within its first day, and never once it was changed; one that was changed is not handed out again | The person's own program is the best view of a file that this client can't show, and work saved into a copy must not be lost | 2026-12-26 |
| A38 | Only kinds on a list are opened so, and only where name, type and bytes agree. The old Word, Excel and PowerPoint kinds are on it, as LibreOffice ran no macro of theirs when tried | Anybody who may upload can send a file | 2026-12-26 |
| A39 | A copy stays for its 7 days after its item is deleted, or refused by the service, but is opened only from an item that shows as readable | The person was given it, as with Download | 2026-12-26 |
| A40 | Of files larger than an eighth of the cache, only the newest is kept, beside the cache's room; for the rest, what was used longest ago goes first | One long recording pushed out nearly all else. Chromium and Firefox bound a single file at an eighth | 2026-12-26 |
| A41 | A certificate that the system doesn't trust is refused, with no way round it in the app | A way round it would be used where it does harm; a private authority belongs in the system's own list | 2026-12-25 |
| A42 | After a rename or a move, a line says so with Undo, in every view of the context and in Signals. Ctrl+Z takes back only while that line is in view; where it's scrolled away, the first press leads to it and the next takes back. One step back, no pop-up and no timer, and none for deleting | What Undo takes back must be in sight: an hour later it would have renamed a context that isn't on the screen | 2026-12-26 |
| A43 | A video whose usual kinds this system can't play is said so before it's fetched, with the packages that help, and Play stays; only where it can't play at all is there no Play | Whether a file plays is known only from the file. Refusing it on a guess would take away what might work | 2026-12-26 |
| A44 | "Open a copy" stands beside Download in a file's card, and beside "Show the stages" for a picture or a PDF. A line beside it says that it's a copy, and that changes in it don't come back to Mikoshi | Beneath a PDF's pages it would take room for as long as a person reads. Who edits a copy and expects it back in Mikoshi loses work | 2026-12-26 |
| A45 | Stages that were open as an ingest ends stay so until the person folds them or leaves. A click on a tree's row, and what is said above the tree, move no row | Nothing moves by itself under a person's pointer (N15) | 2026-12-26 |
| A46 | The second press of a double click does nothing on a control that starts what goes on outside the app or by itself, such as opening a copy or saving a file, where the first press did something. A third press acts, and so does a second one after the double click's time | It widens what Jaime allowed for a stop alone. Without it, a double click on "Open again" opens two copies, and one on Download can save a small file twice | 2026-12-26 |
| A47 | What a dialog or the drawer covers stays hidden from a screen reader, though that makes opening one take up to 31 ms on performance cores and 52 on efficiency cores while such a tool listens, where the limit is 8. In M6 the cause is looked for in AccessKit's adapter for Linux, with a real screen reader | Without hiding it takes 3.4 at most, by one run on performance cores, but the person can walk out of the dialog into what doesn't answer. Being lost is worse than a pause, and nobody without such a tool meets it | 2026-12-26 |

## Answered

Answered by Jaime on 2026-12-28, from drawings to try; the principles they became are D19 to D28 in [the design
principles](../docs/design-principles.md):

- **A27, where a viewer's controls stand:** on a strip below the content, for every kind of file. Download is an action of the file, beside
  its name.
- **An item's details:** beside the content where there is space, a drawer where there isn't, and the whole screen on a phone. Closed until
  asked for. Two tabs, Metadata and Events. Signals goes: it is drawn from the events and, for a file that this client uploaded, the time
  of the upload, which the first step of Events then says.
- **A chat:** a page, with the assistant's steps on one line, and one press on Approve or Deny. The button that sent them, which A28 and
  A30 name, goes, and their half second stays.
- **Whether a person can see the chats of one context in Places,** where the list holds those of all: by the field that finds a chat (D31), which comes
  after the first build.
- **What the app tells:** where it happened, with nothing floating over the work. Notices are for "anything that the human should know
  about that happens in a workspace outside of what they are currently looking at".
- **How a chat is found:** one field over the list, for names, contexts and what was said; a chosen context includes those beneath it. Both "Yes" (D31).
- **How a sound looks as it plays:** a moving wave first, with bars, a line, a ring and a spectrogram to choose from: "We can keep them all".
- **A50, whether a chat lasts until it is deleted:** yes. Built in the clone, at `0f778cb` (S7 in [mikoshi](mikoshi.md)).

Answered by Jaime on 2026-12-25:

- **How a file looks that Mikoshi can't show,** such as a Word document. Of three drawings (the file, with Open in another program and
  Download; the text that Mikoshi read; the passage that brought the person): "Why not a hybrid of A and B? I like the view of A, with
  enhanced detail from B included." So the file's own view stands, and what Mikoshi read stands with it, named as its reading. No route
  gives an app an item's whole text yet (S21 in [mikoshi](mikoshi.md)), so the file's view is built first, whole without the text.
- **A25, a zoom and a way to a page by its number, for a PDF:** yes, and built (m3-pdf-zoom): it goes up to four times as large as it fits,
  and it fits as wide as the pane and at most 125 % of its size on paper ([0016](../docs/decisions/0016-pdf.md)). A tester found that at 390 wide an A4 page's letters are about 4 points high, and that
  412 pages are 12,000 notches of the wheel. Searching and selecting come later.
- **A16 to A19, playing sound and video:** the defaults stand. The helper may use a system's own `fdkaac` for AAC, whose license isn't the
  GPL and grants no patents, and we ship none of it. A video whose sound can't be played shows its picture, with a note. A file is fetched on
  Play, up to 1 GB, and a larger one is only saved. On macOS and Windows sound plays, and a video is saved, in M3.
- **A28: does an approval take a press as soon as it shows?** No: "Ok, we should have a disabled state that
  visually indicates when the element cannot be interacted with so it's not confusing." Approve, Deny and Send decisions take a
  press by pointer, finger or key once they have stood where they are for half a second, and look disabled until then. A call that
  came just before a press was approved unseen, by a double click on another, and by a single one a second later. It narrows
  "Each click acts on what is under it", for what can't be taken back. The time is that of Chrome's `InputEventActivationProtector`
  and of Firefox's `security.notification_enable_delay`. It counts from when the choice came to the page, or was last moved by
  anything but the person: their own scrolling neither holds nor dims it, nor does going by Tab to what is in view. What Tab or a key that scrolls brings into view
  begins its half second there, since 2026-12-29: nobody had read it yet. An accessibility tool isn't held,
  since it names the control that it means, so it isn't told that one is disabled. It counts from when a control can be used, too, and
  "Always allow" is held as well (`Command::is_final`). Half a second is too short a sign that another call stands there, so none
  comes to: a call in view that goes keeps its room, and "This call no longer waits." stands where its choice was. It stays until the person
  scrolls it away, leaves, or presses something; by a press it goes only where the next call is in view too, or none waits, so that
  nothing comes up under the pointer. What they decided themselves goes without the words.
- **A14: may the video helper on Linux use a system's own FFmpeg that was built with GPL parts?** (Jaime, 2026-12-23.) Yes.
  On Linux we standardize on the system's own components, installed apart from the app, with guidance to see that each
  is there and a fallback where it isn't ([0010](../docs/decisions/0010-system-libraries.md)). We ship none of it, and
  the helper is a program apart from the app.
- **Why not build the interface on HTML and CSS?** (Jaime, 2026-12-21, as devil's advocate.) Two interface stacks keep
  fighting over parity, and the browser already solves much of what this client builds by hand: focus, selection,
  fonts, input methods, accessibility. Answer: the course holds for M3, since the experiment asks how to build native
  clients ([0001](../docs/decisions/0001-scope-and-licensing.md)). The layers allow a hybrid in part:
  `mikoshi-state` and the SDK know no interface, so a native shell could use them as they are; the browser would need
  the SDK's transport replaced, since hyper and Tokio don't build for WebAssembly (untested). M5 adds the web client's
  presentation in a native shell, measured beside the egui client ([milestones](milestones.md), "The interface stack, weighed"), and the
  report answers whether owning the interface pays.

Answered by Jaime on 2026-12-20, each moving the work as it says:

- **Real AI answers and uploads on the local stack are free,** through the AI workstations (`~/architecture/ai-hosting`),
  as long as the queue doesn't overflow to Azure. The gateway falls back to Azure AI Foundry for the agent, vision, and
  audio rows while a row is out. So the client's tests send one request at a time, never in a loop or a benchmark, and
  a run stops when a reply shows it came through the overflow route.
- **A2, right-to-left text:** not needed. If it ever is, it's toolkit work: shaping and laying out such text in the
  backend, beneath our components.
- **A3:** no Android phone. The emulator only, and the record says what it can't show.
- **A4, the gateway key:** at development time, the fnox convention of `~/architecture`'s development secrets: this
  repository's own `fnox.toml`, encrypted to named recipients, handed by mise only to the tasks that need it. Where the
  running app keeps a person's key is the system's secret store, as before, since a person's machine has no fnox.
- **A6 to A9 and A12:** the defaults stand. A narrow screen has one header row; search says "first 20" when capped and
  shows strength only if the service sends a score; sessions are named from their first message; a context's actions
  are a labelled menu with their keys; a light palette may darken its bright hues, inside its theme's character.
- **A10 is replaced by Jaime's rule for palettes:** each hue reads as its name, and every tone holds to the theme's
  character. See [tokens](../docs/tokens.md) §4.
- **Light palettes whose hues can't be read as text in character** (Everforest and Catppuccin light): the middle way.
  A hue's text at 3:1 inside the theme's range where it is large or bold (headings, labels), and at 4.5 where people
  read running text and links, darkened as far as that needs. Jaime: "the palettes are already looking dramatically
  better."
- **A13, Everforest light's filled buttons:** solids deeper than the theme, so that their labels read, as body text
  already is by the middle way.
- **B, an Apple developer account:** not now. The simulator is enough until M6.
- **A11, the form of token files** (2026-12-20): what matters is the schema of the token system, not the file's syntax,
  so TOML is fine. What Jaime meant by CSS: the web client should set its CSS tokens at runtime from the same kind of
  set, as the native client does, with no rebuild. So the schema is the contract, a set is applied at runtime on both
  sides, and the build-time generator is dropped. The shade arithmetic has one owner: the Rust resolver, free of any UI
  or platform code, so that it can compile to WebAssembly for the web (C14). The web side is a proposal for
  web-foundation, which is read-only here.
- **A5, the looser speed limits in [0002](../docs/decisions/0002-foundation.md)** (2026-12-20): accepted. What is sought is the
  best foundation to build from, and speed is worked on as we learn how to manage allocations and how our modules run.
- **A1, a Mac over SSH** (2026-12-19): there is none. macOS and iOS run on GitHub's runners only. Jaime
  may buy a Mac mini. Nothing waits for one. Record each thing the runners can't settle, so that the
  purchase can be judged by what it would add.
