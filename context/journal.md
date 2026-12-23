# Journal

The journal through pull request 149, newest first. After it each slice writes a file of its own in
[`journal/`](journal/), since branches in flight had all added at this page's top; 2026-12-23 is in both. A file is named
by the day it was begun and its branch, `2026-12-23-m3-journal.md`, and the slice's later rounds go on in it.

Failures and dead ends stay in. An entry once on `main` is never reworded: a new entry, in the folder, corrects it.

## 2026-12-23

- **Every tree that a context is chosen from is a `Picker`** (m3-picker, issue 123, C18a and C18c). It was there three
  times: for a move, for an upload, and for a tool rule, the last two put together by hand. The move itself changed nothing a person meets; the commit after it did.
  - A rule being written is a type of its own with private fields too (`rule.rs`): it says what is missing, and readies
    itself for the next one.
  - **The three weren't alike,** which a run of the same steps on each showed, before and after. When another client deletes
    the context that was chosen, a move chose it no more; an upload and a rule went on with it, and would have sent files
    or a rule to a context that is gone. A rule's tree also marked nothing as chosen, where the other two did.
  - **An upload and a rule let go of a context that is gone now, as a move does, and a rule's tree marks what is chosen.**
    An upload says at once which one is gone, and goes nowhere until a person chooses again: into another context by itself,
    its files would go where nobody chose.
  - The review found that an upload kept a context whose parent was deleted before the dialog's tree had read as far. The
    way down to it is the path's to say until then.
  - Which one is gone is said only of an upload, and only where its delete is heard of. A context that a tree merely stops
    having, as when a read again no longer finds it, is let go of without a reason told.
  - Left as it is, in all three: a context in a branch that the person has closed is chosen no more once anything in that
    branch changes, since a closed branch forgets what is below it. Nothing says why.
- **Every download dragged from Chrome was refused** (m3-list-end, issue 82; [0013](../docs/decisions/0013-files-in.md) as
  built). A list whose last line has no end was taken for one whose source had died, by the RFC, and Chromium never ends it.
  Every source that had been tried does. Such a line is taken now. A name cut short is mostly no file, which the disk says;
  where it is one, only the person can tell, so the upload dialog must show each name before it sends. `mise run look:files
  -- chrome` drags a real download from Chrome, in a sandbox and with a profile of its own.

- **Typing on while something else happens** (m3-typing; issues 140 and 134, and item 12 of 138).
  - **What a person types on when its field goes from under them is for that field,** as long as they type on. Once an
    answer closed a dialog, the rest of a name acted as shortcuts, and a Space pressed what had the focus. The toolkit
    owns the rule (`Toolkit::is_adrift`): a letter that comes with no field there, in a run that a field began, is
    dropped. The run ends by a pause of 0.75 s, by a press, by a key that types nothing, and 3 s after the last letter
    that the field took, so that a shortcut which is tried again and again is soon one. Both times were judged and not
    measured. They are counted by the window's own frames, so no test waits by a clock.
  - **Its limit is an Enter.** It says that a person is done, so the next key is what it is anywhere, as in a browser.
    Where the answer closes the dialog before they type anything more, a letter is a shortcut and a Space presses what
    has the focus. The rule holds after an Enter only where the field still took a letter before it went.
  - A field that is refused is read-only now, as `readonly` is on the web: nothing typed shows for a frame and goes
    again, and what is selected stays so, to copy. The program is still asked at each try, so that it can say why, and
    says it once for as long as it holds.
  - Another client deletes the context that a new one was to be in: the dialog keeps the name and the whole filter, to
    copy, with the reason, as Chat keeps a message (`State::dialog_is_kept`; `.state/shots/preview/kept/`). It hid them.
    The same where the service says so only as it is sent, which was "Not Found".
  - Left open: that dialog's reason stands under its filter, so in a window too low for all of it, as 390 by 500 at the
    Largest text, a person has to scroll to it; a tool is told at once (`.state/shots/preview/kept-low/`). A dialog's trouble
    stood there before too, but beside its button, which had the focus and is gone here.
  - A move whose destination is gone says which one, and chooses it no more (`Trouble::NoPlace`). It said "Not Found"
    twice: what a dialog says as an alert was told as a status too, for every change that failed in one.
  - "Sending…" was told by the list and again by the session that takes its place. It is one region now. That the
    session is open is told where the focus stays in the message.
  - **A test of ours was empty at first:** the driver's `text` on our own backend presses no key, so it can show no
    shortcut. The tests press the letters' keys. Another counted what a composed text asks, which the two backends
    handed over differently; the backend says now itself what it held back.
  - `plant.sh` can't put a fault in `native/` and run a test of `mikoshi/`: that one was done by hand.
- **Lessons are sorted before each merge** (m3-lessons), after Jaime asked how a mistake is kept from coming again. Until
  now the lead had to remember to make a rule of one. Of 2026-12-23's: a push refused while a check runs is in the hook;
  a message held to its sender is C19, and a format tried on what each program writes is C20; claims stronger than the
  code are in the list every agent reads, since only reading both sides finds one. The review of this change found two
  such claims in it, and that its guard, by the folder's beginning, took every worktree's job for the main folder's.

- **The review of how files come in found six faults, and they are mended** (m3-files, issue 82;
  [0013](../docs/decisions/0013-files-in.md) as built).
  - **Windows' checks failed on an address that Windows never meets.** The reader of a `text/uri-list` stood in the toolkit
    and ran everywhere, where only Linux's desktops write one. Jaime asked whether each file system should have a provider:
    each technology has one now, in `native-egui`'s `files/providers/`, and `FileList` keeps what is true on every system.
    The limits stayed in one owner, since the list takes its entries as they are read.
  - **Any program on the session bus could have picked files for the person,** or ended the ask: the portal's answer was
    taken from whoever sent it, at a path that could be guessed. The tests' stand-in for the bus gave no senders, so none
    could tell. It gives them now, a second program forges both, and `look:files` does the same on a real bus.
  - The rule of one dialog at a time was written in both backends, and they differed already. It is `Picking`, in the
    toolkit. Moving it showed one more, that no test had: an ask taken back, asked anew and taken back before the
    window's loop came by left the first dialog open.
  - The event didn't say whether files were dropped or picked, so a drop that failed would have ended a client's wait for a
    dialog.
  - The reader said that it refuses what the URL standard mends, and let `..`, and a `/` escaped in a name, lead elsewhere. It
    reads the path itself now, and a test makes 20,000 addresses of known names and holds what comes to them.

- **Jaime gave the lead the review and refactoring of the code's structure** (issue 123), after reading `native-core`
  with it. Agreed: `request.rs` gets the `Request` that it lacks, and `content.rs` moves to the domain. Restructuring
  comes before checkpoint 6's screens, since the rows that remain would be built on the parts that most need it. It
  changes no behavior, and is done where a type has several jobs or code is in the wrong place, not for looks.

- **Files reach the platform, dropped and picked** (m3-files, checkpoint 6's platform part, issue 82;
  [0013](../docs/decisions/0013-files-in.md) as built). The client's dialog and rows come next.
  - One event, `Files`, one ask, `Backend::pick`, and one reader of what came, `FileList`, held by the contract on both
    backends. Drops on Wayland are heard on the clipboard's own data device, by a patched smithay-clipboard that is ours
    until eframe is on winit 0.31.
  - `mise run look:files` drops, pastes, copies and picks for real in sway and in Hyprland, each its own; Thunar was a source
    too. All was kept on both. It is run by hand after a change to files or the clipboard, and is no gate.
  - **Several files picked at once are proven,** which the probe had left open. Three came by their exact names.
  - The harness cost more than what it tests. GTK's dialog took none of `wtype`'s arrows or Ctrl+A, so it is driven by the
    pointer. Hyprland's gaps and scale moved what a click hit, and it put a new window on the side where the pointer was.
    Each looked like a fault of the app's.
  - A first check of Thunar passed with one file of three, since it asked only that a list came. It asks for the three names.

- **The memory measure failed under stress at 5164ced, and its first mend failed lint on macOS and Windows** (m3-search).
  - The tests' windows keep AccessKit's own tree since the crash's mend, and the measure of a long text counted it as the
    app's. 41d9f34 took off a second tree's weight, which was more than the first took, so real growth could have gone
    unseen. 106bf1c has that one window keep none: 59 MB against a limit of 78.
  - 41d9f34 imported a name that only a Linux test uses, so two platforms refused it. The lead had pushed it before the
    engineer had reported, while its replacement was being written. A commit is pushed once its author has handed it over.
- **A clean-up on the stack went by a name's beginning, and took a tester's contexts with it.** Test data alone, told at
  once, and made again. The rule is in CLAUDE.md: by the ids that the script wrote down.
- **A request is a type of its own, and what a file is shown as is the domain's** (m3-request, issue 123, C18). Neither
  changes what the client does.
  - `native-core` had a request's parts and no request: `native-http` put one together by hand in seven places. `Request`
    has one operation for each thing that is asked, and private fields, so no caller writes a header. Those that write a
    resource take its `Write`; an upload's four take none, for the reasons they give, and nothing but their one caller
    keeps them to an upload's target (issue 144). The type grew no option for any caller.
  - What tells how far a body has gone stays with the transport, since it is the connection that takes the bytes.
  - 35 requests, of every kind a client makes, were written down as they arrived, before and after: the same methods,
    targets, headers in the same order, and bodies by their length and beginning. Uploads of nothing, 5 bytes and 3 MiB
    are among them.
  - An upload's protocol is in two crates now: what is asked in `native-core`, what the answer says in `native-http`,
    whose `Answer` still holds the connection.
  - `native-core`'s `content.rs` is `content/kind.rs` and `content/json.rs` in `mikoshi-domain`. No lint keeps input and
    output out of them there, as `native-core`'s did.

- **A person searches a context, reads what was found, filters it, and goes back and forth** (m3-search, checkpoint 5, Q1 to
  Q8, and S4 for the search view).
  - The wire, the state and the filter editor were there; the view drew none of what was found.
  - **A search isn't asked again by going back.** What was found answers a question asked then, and each asking costs an
    embedding. It is asked again where it failed or never came, and by Try again. The web asks again each time.
  - What the search before found shows until the next answer, as on the web, so an answer says which query it is of
    (`Found::query`): the marks and the count follow that. A walk over the orders of what a person does and what answers
    holds that none stands for another.
  - Typed words were lost as the answer to a delete led to another view, and as other filters were applied. `unasked` is the
    one place that says what is typed and not asked.
  - Where a query's words stand is one type, `Phrase`, which the snippet and the marks both ask. A mark follows the web: any
    case, one phrase, an accent as part of its letter.
  - **The hue's tint can't be a search's mark,** which `docs/tokens.md` has it as: it is made for the window's ground and is
    hardly seen on a control's, in the dark not at all. The mark is as much of the yellow as leaves the ink readable there,
    up to the web's 30% (`Theme::mark`), and marked letters are in the ink. Under the pointer the contrast falls below 4.5
    in some sets, to no less than 3.8.
  - Two hundred matches show at the most, with the number of all: a page of a hundred hits can be in many more items. The
    frame that opens them takes 3.5 ms of gate 2's 4, with 28 marks in each
    (`search::stress::the_most_matches_open_and_scroll_within_a_frame`).
  - The first four: a delete whose context went is not called done, an undo that was done isn't undone by the next, a context
    that another client deletes shows as not found (issues 132 and 133), and the two cases of a focus that is given back
    (issue 121).
  - A plant of the focus's guard went unseen until its test looked at what a second return does.
  - A made-up match in Hebrew failed the contract on egui, which has no right-to-left text by decision (A2 in questions). It
    was taken out.
  - **The review found that the mend of 133.1 took a person's words:** a first message typed in Chat went from view when
    another client deleted the context, since only a session stayed. A view that holds words stays with them now, those
    on their way too, and says that the context is gone and that they can't be sent (`State::holds_words`,
    `State::is_cut_off`; `.state/shots/preview/cut-off/`).
  - Typed words had a second hole: the answer that a session was made led there and took them. Four callers took the text
    and put it back. It is kept as what is typed and not asked now, no view that comes touches it, and only a person who
    goes elsewhere leaves it behind.
  - A search that failed in an outage stayed failed: the list of what is read again left searches out, beside the view that
    already says which are worth it. The view alone says it.
  - The names of what was found had no limit in all, which could be 13 minutes of "Searching…". They have 10 seconds, and a
    match whose name isn't read by then shows its item's id.
  - **By use, every time in the app was UTC.** The machine's zone was never read: `Start` had a default, and the default's
    zone stood in for it without a word, so that a filter's time was sent hours off. A `Start` is made for a zone now and has
    no default; the composition root alone reads the machine's, as the state's app opens. Where none can be read, times are
    in UTC and a notice says so and why. Every place that shows or takes a time asked the state for its zone already.
  - **A screen reader heard fields it could type in as disabled.** The screen took why Enter can't do anything there for why the
    field can't be used. Whether a field can be typed in is asked of what a write there is told (`State::check_typing`), and
    the reason of what can't be done is its button's. An empty field is told what stands in it.
  - By Tab in a low window each match showed its end and not its name: the rule for what has no room was there for what stands
    around a list's rows, and not for the rows. It is one rule now (`List::offset_for`).
  - A mark is of whole letters as a person sees them, whoever says where it goes (`Marked::new`).
  - Words typed and not asked stay as the place that shows is opened again. A search that the service refused, or whose
    context is gone, is asked again by a person alone, and not each time that a connection returns.
  - **egui can't turn a font's ligatures off,** and Inter draws an arrow for `->` and a sign for the x of `10x20`, in names and
    snippets as well. Each character that could join the next has a section of its own there, which egui shapes alone; the
    backend of our own says it to the shaper (`calt`).
  - **The review found one context's name over another's Rename, Move and Delete.** The last known name was a bare name, kept in
    step by the order of calls, and a step in no context, such as Signals, brought back the name of the context it was left
    from. A name is one value with the id it is of now (`Called`), and is said only of that one.
  - **Use found the message field frozen after a refused Enter, by a mend of the day before.** Since a field that can be typed in
    is no longer told as disabled (5969bce), its Enter says why it can't send, in a box over the field and under the
    pointer; checkpoint 4 said nothing there, and typing went on (both builds were run on the same steps). What froze it is
    older: egui has one switch for a field's pointer and its keys, and the backend turned it off wherever the pointer
    rested on something over the field. A field with the focus keeps its keys now, and what lies over it takes the pointer.
    The box stands clear of every field (`Ui::clear_of_fields`), and goes as a person types on or its reason ends.
  - A second message still waits for the first to arrive, where the web sends both: the service orders them by when they
    come, and two on their way could change places.
  - A hint that was dismissed came back as the pointer left, since the focus was there still. Escape and a press hide it by
    one rule now, until both have left.
  - The session that a first message makes opened with the focus on its heading, so that the next letters were shortcuts. The
    message field keeps it where a person was in it.
  - Where the zone can't be read, each time in a filter says UTC beside it, and the notice is in our own words.
  - **With an accessibility tool attached, the app crashed about half the times that an answer closed a dialog as a person typed
    on.** A frame drew the page, then ran what was typed, and only then told the tool, of the page as it had become. An
    answer that came between the two closed the dialog, so the update held the field that was drawn, with its text, and no
    dialog for it to be in (`.state/shots/crash/before-updates.log`, update 70). AccessKit takes such an update for a node
    it knows, and panics over it. A frame's tree is now of the page that it drew, from before what was typed is run, as
    in a browser, where a frame's tree and picture are of one state. What comes of the letter is drawn and told a frame later.
  - The contract's own model of a tool let it pass: it asked whether a node was known before the update, and not whether it
    is in the tree after it. The drivers apply every update to AccessKit's own tree now, so every test that shows a frame
    holds it.
  - What is told as a letter is taken over comes after the frame's tree. The next frame took it for told, and dropped it where
    something else was told then; it is noted as told once the frame is drawn.
  - **A test pressed Control with A and C, which a Mac's fields don't take,** the second in two checkpoints. The driver
    selects and copies by the system's own key, our own backend takes the system as a value as egui does, the tests of it
    run with both, and the check refuses a text key pressed by hand (`scripts/check/keys.sh`).

- **Main's run at 0d6255a failed on macOS, in one test: what is paused was already whole** (m3-paused-test).
  - `what_was_paused_stays_so_and_two_clients_never_send_the_same` ran Go on and then Pause, and took it that the pause
    came before the last piece. On a slow runner the file was whole first. The cancel then said so, "Cancelled too late:
    the service has it as an item", which is true; the test wanted it gone.
  - Shown by a wait of 500 ms between the two: the same failure, on Linux. The stand-in now holds the next piece until the
    pause is in, and the test passes with that wait too.

- **A person makes, renames, moves and deletes contexts, and deletes items** (m3-organize, checkpoint 4, A1 to A8 and I10,
  issue 95).
  - The state and the frames were there; what they drew, and what a delete may do, were not. A delete is a type of its own
    now (`Removal`), with what it is of, what was shown, and whether its answer was lost; so is the choice of a context to
    move into (`Picker`). The filter was one already.
  - **Every change is sent once.** Before, a rename, a move and a delete whose answer was lost were sent again by the
    client, which the settled design allowed since a second one changes nothing or is refused. But a second delete can meet
    what another client made meanwhile. What became of it is read, or said not to be known.
  - A delete looks right before it is sent, whether the context has the name and the parent that were shown, and whether
    the item is where it was shown to be. The service checks a number alone, so a change in the moment between is still
    open (`docs/proposals/safe-writes.md`, 3).
  - The model that walks the orders found two faults: the button came alive in the instant that the names of the contexts
    came, so a press could confirm what nobody had read; and while a second delete was on its way, a read that said "not
    found" took the page away, and the doubt with it. What has only just shown can't be confirmed for a second now.
  - **The review found "Deleted P." said while P was there,** and that a press at the instant an answer was lost sent the
    delete again. The model had passed over both: it never went to a context below the one to delete, and didn't count the
    doubt among what a dialog shows. Both failed in it before they were mended. The doubt had two homes, the dialog and,
    once that closed, a notice, told apart from any refusal by nothing. `Doubts` is its one owner now, and the dialog and the
    notice are made of it. That what is in a context can't be found says nothing of the context, so each one above it
    that is in doubt is read before it is called gone.
  - A delete of what was gone already says so, and shows what is left; it said "Nothing was changed". A rename or a move
    that changes nothing says that it is so already.
  - **A field never said why it was refused.** Both backends build the node of a field themselves, for the letters in it, and
    kept only its name. A first mend handed them the reason of a fault alone, so the page's number still said nothing of why
    it can't be used. `Control::node` is the one owner now, of a field as of every other control: a backend is handed what it
    says and adds the letters, and the contract holds the two to each other. A control says that it is refused, as
    `aria-invalid` does.
  - **One turn of the wheel moved two lists.** The dialog's tree scrolls in the dialog's body, which scrolls too, and each took
    the whole turn, or a finger's. The toolkit names the innermost that has room that way now, as a browser does. No screen
    had one list in another before. A test that was written because a plant went unseen found it.
  - The same test found that a low window with large text opened Move with the focused row out of sight: the tree's frame was
    higher than the dialog's view. It never is now.
  - A capture at 390 by 500 with the largest text showed a field's letters over the dialog's foot: the egui backend's field
    didn't keep to what is around it. The backends' contract holds it now.
  - The contract's own rule for a glyph took an arrow that was scrolled away beneath a dialog's foot for the button's own.
  - A test answered every read of an item with the first of twelve, so a delete of the twelfth named another; it had passed.
  - The service takes any text where the client expects one of a list, or a number, so no refusal of a condition could be
    brought about on it: the client doesn't offer Create until each condition is one it can send. The mark on a refused one is
    held by a test and the preview's `refused` alone.
  - The stress run, all 56 green, needed its client half built with one job (`CARGO_BUILD_JOBS=1`): three linkers at once went
    over 4 GB and were stopped.
  - A dialog says that a message written in the context's chat and not sent goes with it. Where the place of that chat
    isn't known here it says that the message may go. Where such a message is kept when the service deletes the
    session is still issue 111.
  - **Using it found what the tests had not** (`parity.md`, checkpoint 4). A name was renamed elsewhere and the open dialog kept
    the old one: the names of the contexts that lose an item were read once, and the look before a delete compared the
    contexts and not their names. They follow the news now, what changed is said in the dialog, and the look compares names.
  - Where a person goes after a delete had an owner for each way it becomes known, and they disagreed: the root when the
    news came before the answer, the parent when the answer did. `State::is_gone_now` is the one owner, whichever comes
    first. The model tells both orders, and found one more: a context moved while its delete was on its way opened the
    parent it had before.
  - A rename, a move or a create whose answer was lost is read, and what became of it is said: done, or as it was and
    ready to be tried again. A create says that the one of that name may be the one just made, since the service keeps
    nothing to tell it by.
  - Create was off, and only a tool was told why. What is wrong with a field shows under it once a person has been there and
    gone on, as forms on the web do (validation on blur), and as they type after that.
  - The place in a long text was lost on coming back to it from another item. A click in the tree leaves the place with no
    focus of its own, so the focus fell back to the heading and was scrolled to. It is older than this work.
  - Those words take room, so a press on what is beneath the field moved it from under the pointer, and did nothing. They
    wait for the press to end now.
  - **CI on Windows failed some 60 tests by one cause, of the tests' own.** The model's walks opened 221,523 connections to the
    stand-in, one for each request, and Windows has about 16,000 ports to give, each held for minutes after. The stand-in
    keeps a connection now, and the walks open 38. A fault showed through it: a context that was moved unheard, and whose way
    down couldn't be read, was asked about by its bare name, and could be deleted so. It can't be until the way was read.

## 2026-12-22

- **What review and use found in a text shown whole** (m3-whole, issue 120;
  [measures](../docs/foundation-proof.md#opening-a-list-a-conversation-and-a-text-m3-checkpoint-3)).
  - The beginning of JSON showed as it was sent and the whole laid out, so a reader at record 28 was at record 2 when the
    rest came. The beginning is laid out by the same walk now. Where the rest proves invalid, or too long to lay out, the laid
    out beginning stays, with the rest after it as it was sent, and the words over it say so.
  - A tool heard the progress ten times a second. It hears the start, each quarter and the end; the screen counts on. A
    download's "Saving: …" is plain words in the tree and no status, so nothing announced it.
  - A table of 15 MiB was fetched whole and then refused. The weight of the first 128 KiB foretells it, and the words beside
    the button say so. A first version took the button away there, and a file that begins with a table and goes on in prose
    could never be shown: an estimate only tells now, and what was measured refuses (issue 127).
  - The end of a beginning says that more follows, with the same button.
  - A double click on "Show all of it" stopped what it had started. The second press of a double click does nothing now on a
    control that says it stops what it started, as a download's does too. Every other click stays for what is under it then,
    as Jaime chose on 2026-12-20; a first version of the rule was for every button, and the test of that caught it.
  - Whoever asked for the rest at the end of a beginning lost their place, by some lines or to the very start. Three causes,
    all in who keeps a place: the short last piece's place was kept as a share of its height, and a longer piece came in its
    stead; a view beneath the last row held on to nothing; and the focus, sent to the text as the button went, brought the
    text's start into view by what had shown a frame before. The list keeps the line itself now, asked of what the row is laid
    out as, for every shape and for an answer that streams.
  - Which commands stop something is the command's own answer, by a match that a new one has to join; an upload's Pause is
    among them. A held Enter presses a button once, on both backends, by a test there was.
  - A stop waited up to 1.1 s in one long block; now 0.16 at most, since the parser is asked within a step.
  - The plant that went unseen, that a pass starts at the head of a block when a row inside it moves, has its test: the view
    just under a table's first piece, and a far piece that wraps once the window is narrower. The same rule stood in a second
    place, where nothing needed it, and is gone there.
  - "512 MiB" is a weight. What the process holds at it is some 850 MB, and up to 500 more while another text is read.
- **A long text is shown whole** (m3-whole, issue 120, the second of two parts;
  [measures](../docs/foundation-proof.md#opening-a-list-a-conversation-and-a-text-m3-checkpoint-3)).
  - What a person meets: a text to 1 MiB shows whole by itself. One to 32 MiB shows its beginning and "Show all of it (SIZE)",
    which reads it with its progress and can be stopped; the beginning stays meanwhile, and after a stop or a failure. A
    longer one, or one that would take more than 512 MiB of memory as it shows, shows its beginning, says why, and has the
    download. Back brings a whole text back where it was, or its beginning and why.
  - **Memory has a limit of its own,** since what a text takes follows from its shape: a table takes 150 times its file,
    one line twice. A 32 MiB table is refused, and one of 3 MiB is just within.
  - A tool is told of a text in shares, 512 nodes a frame, from the view outwards, in parts of 32. Where more follows it reads
    "More of it follows in a moment.", so an end that isn't one is never met.
  - **Our own tree didn't show what the system's library does.** The library for Linux sees through a group with no role, and
    compares each child of a changed node with every other: 440 ms for one update. The parts are row groups and sections now.
    It still takes 30 to 115 ms once or twice in a text of hundreds of thousands of nodes, as its own table of them grows.
  - Two faults that the new tests found: when all of a text came, the focus fell from the button that went to the heading, and
    the view jumped to the top; and letters that a person chose anew left a list's old rows as they were.
  - Two of the first nineteen plants went unseen: no test held that what a jump passes over is told, and one does now; and a call that
    let go of kept texts did nothing where it stood, and is gone.
  - A capture of the system's own tree showed "Show all of it" after 128 KiB of text, where a person sees it above; it is told
    there too now. The stress run, all green, showed a word that streams at five times its cost, since only 4 ms was held.
  - Two more plants, on where rows are told to stand, went unseen: a test said that a tool ends with what a fresh one is told,
    and compared nothing. It does now, and at once found that a group kept its old width after the window changed, and that a message
    with no words yet left "More of it follows" at the end for good.
  - One plant is still unseen: that a pass starts at the head of a block when a row inside it moves. In every text tried the
    pass under way comes to the head by itself, so the rule is kept without a test that needs it.
  - A test that found the busy mark by its exact color failed once the frames before it changed, since a faint one is read
    back rounded. It allows for that now.
- **Which run proves a gate** ([C10b](../STANDARDS.md)): the stress run on `main` failed on a slow shared runner, 4.72 ms of 4,
  where this laptop has 3.3. A test that holds a time asks one place for its limit now: the gate itself on a person's
  machine, and twice that where `CI` is set, where it only guards against growth.
- **What the review of the cut found, and why short lines opened slower** (m3-long, issue 120;
  [measures](../docs/foundation-proof.md#opening-a-list-a-conversation-and-a-text-m3-checkpoint-3)).
  - A piece could be empty: a rest that starts with a line break and goes on with more white space than is looked through.
    A test over random texts of every form now holds what the cut promises, set whole and as they arrive; the longer one
    ran 1,500 texts.
  - Four places worked out for themselves whether a block goes on. `native-markdown` alone says it now, and a document keeps
    the range of each block's pieces, so nothing walks a block to find its end.
  - Half of what short lines cost more was telling a tool, and is mended. The other half is the cut itself, 3 ms for 150,000
    lines. The 14 ms between two runs of the stress test was mostly the memory that the shape before had left.
  - One plant showed what no test held: where a tool is told that the third piece of a block stands. One does now.
  - Our own window paints no letters beside its clip either; the contract's reader had asked for them.
- **A long block is cut into pieces, so a frame costs by what shows** (m3-long, issue 120, the first of two parts;
  [measures](../docs/foundation-proof.md#opening-a-list-a-conversation-and-a-text-m3-checkpoint-3)). The limit is still
  128 KiB, so a person sees no other change than the two defects mended.
  - `native-markdown` alone cuts, after its links are made: at the first end of a word after 4 KiB, or after 32 lines or
    rows. A cut waits for the word that follows it, so an answer that streams never moves what is shown. A piece says how it
    goes on, and all that is one is asked of the whole: a copy, a word, a passage, a link, code's box, a table's widths.
  - The two defects: a table was copied in the square of its cells (16 s for 232,000, now 9 ms), and our own window filled
    an icon far above the view in a loop that never ended, since `y += 0.25` adds nothing beyond 4 million pixels.
  - Our own window paints nothing now that is out of its clip. Two tests had read letters that no one sees, to tell whether
    something had scrolled; they read what shows now.
  - A sample of a table's cells gives its widths. The first try took the cells with the most letters, and numbers wrapped,
    since digits differ in width. The sample goes by about how wide letters are now, and a cell that is a little wider runs
    into the space beside it.
  - The first try also made a word that streams into 200 turns cost 119 µs, from 66: each row was asked in each frame
    whether it goes on from the last. It is noted once now, as a row is put in: 81.
  - Three of the plants went unseen at first: a letter of two code points never stood at a cut, a link told twice was one in
    the tool's map, and a rule guarded what can't be, which is gone.
  - Left as they are: a heading, an image's words and one giant cell aren't cut; a tool that hears of a block compares its
    pieces with each other, so a block of code with very many short lines costs more than its length, which matters at 32
    MiB; what is lit of text from the right is wrong, cut or not (question A2).
- **A correction to the entry on a focus whose opener is gone:** that a layer which closed "put the focus on a heading out of
  view" was shown in the toolkit's harness, and in the client by Settings over a list whose item goes, not by a delete.
- **Checkpoint 3, Find and read, is done** (m3-find and m3-kept; pull request 116; [parity](parity.md)). 37 of 94 rows pass, from
  23. Jaime ran checkpoint 2's build that day: "Checkpoint 2 looks good on my machine".
  - What a person can do: walk the tree, open a context and its items, read Markdown, JSON, text and pictures, download the
    rest, go back and forward to a place as it was left, and open the app where it was left.
  - **Use and review found different faults, again.** Use found the missing Downloads folder, the foot that went with a
    failed page, and the reader's place lost after a search. Review found a search's words on disk, files fetched to be
    shown to nobody, and tests that passed with their rule taken out. Neither found the other's.
  - **The lead's brief caused one of them:** it asked for the last place to be kept, and not what may be written to disk.
  - **Two tests failed on Windows alone,** where a locked file can't be read, and the lead saw it two pushes late.
  - Jaime's decision: a document over a threshold offers to be shown whole in the app (issue 120).
- **Whose move a focus is decides whether the view scrolls** (m3-find, on the next entry; [parity](parity.md) S4).
  - An item jumped to its top after a search or Settings, since the focus went back to its heading and the view went after it.
    One that is given back scrolls nothing now, by the toolkit alone: from a layer, the search, and Back. The search had
    sent the focus to the heading always; it goes back to what had it.
  - The rule that keeps the focus in view was held by no test: with it always off, and always on, all of them passed. It is
    one rule for a body and an item's text now, with a test in a view and one in a dialog.
  - Two of the new tests were weak at first, and a planted fault showed the second: what had the focus before and the
    fallback were one control, so either answer passed.
  - The first mend went too far: a layer that closed after its opener was gone put the focus on a heading out of view, also
    after a key. Only the very control that had it is given it unscrolled now; for any other, the one rule for a control
    that is gone decides. The search gives it back to where a person came from by themselves too.
  - What moves the caret brings its field into view, as in a browser: letters, keys, and text still being composed.
  - Escape cleared a selection before it closed what was open, and did so where nothing was selected, so an empty Notices
    stayed. It is heard last now, and only where something is selected.
- **Two tests failed on Windows alone** (m3-find): they read files while a `Disk` still locked one, which Windows refuses.
  The helper that reads them asks for each file's lock first now, so that Linux fails there too.
- **What a check by use of finding and reading found** (m3-find, on the next entry; [parity](parity.md) S4, C1, C5, I6). Four
  rows failed where every test passed.
  - A download into a missing folder saved nothing and said so only behind the bell; one that worked said so only to a tool.
    It is said now beneath what was pressed. The tests had asked whether it was told, not whether a person sees it.
  - A row taller than the room, with the space asked for around it, was pushed out of view by its own reveal.
  - The current tab was only drawn. It is told now, but AccessKit's adapter for Linux drops it.
  - An item that is gone read as a wrong address: the check's stand-in for the service left out the field that names what
    is gone. The client was right, and it gives the not-found view however a person comes to it.
  - A fault planted in how egui draws a picture went unseen until the crate that runs the contract was asked. A
    plant that matches no test says nothing about the test.
  - The review of those mends found more. A failed download's sentence was held twice, in its place and in the notices, and
    the two came apart when one was dismissed or forgotten; the notice is made of the other now. What had the focus was
    brought back into view whenever the height of what is around it changed, so a download's end pulled a person back to the
    top of a long text; now only what showed is kept in view. A test that a row shows whole held it to a constant, which a
    row cut by 24 pixels still met; it is held to the row's own height now.
- **The items are the toolkit's list, and a text stands in one box** (m3-find, on the next entry; [parity](parity.md) S4, I2, I3;
  [measures](../docs/foundation-proof.md#opening-a-list-a-conversation-and-a-text-m3-checkpoint-3)).
  - The list lays out only the items that show; laying out all of them is gone. The first frame of 100 fell from 8.0 to
    3.4 ms on the test window. In the demonstration the first opening still misses 4 ms, by 0.1 to 3.2; the later ones meet it.
  - Going back was measured wrong before: that went to the conversation by its address, a new step whose answers are parsed
    anew, and takes 6.6 to 8.2 ms. By Back it takes 3.1 to 3.6.
  - A test held a picture to the window's width with one 2 pixels wide, which no window is narrower than. The review found it.
  - The longest text opens within 100 ms in each of eight shapes; the worst, a table of 29,000 cells, takes 68.
- **What a review found of what is kept and fetched** (m3-kept, on the entries of m3-find below;
  [0011](../docs/decisions/0011-pictures.md)).
  - The words of a search went to disk, in the settings that every service shares, and the next launch asked them of
    whichever service it was given. Where the client was left is one service's state now, in a file of its own beside its
    uploads, and a search is kept as its context. The settings' format is 2, which has no place: an earlier one is dropped
    at the next write.
  - A PDF, a recording or a film was downloaded, up to 32 MiB, to show a line saying that it can't be shown: the screen
    knew, and the state had begun. The domain answers it now, before any read.
  - 0011 said that a JPEG's routines of unsafe code were off twice. On macOS they are built, by the clipboard's crate, and
    only our call keeps them unused. Their pixels are the same as the plain ones', so the first test, which compared them,
    could tell nothing; an assertion where the decoder is called can.
  - A decoder can be stopped by what it reads: its bytes come 16 KB at a time and end once nobody waits. A WebP with loss
    can't be, since its decoder takes all of them first.
- **An item shows what is in it, and the side pane has the web's head** (m3-find, on its first entry below;
  [parity](parity.md) T2, T5, I1 to I3, I6; [0011](../docs/decisions/0011-pictures.md)).
  - A try by use that writes nothing can't write now: `look`'s targets run with writes refused by the client
    (`MIKOSHI_READ_ONLY`), and `app-writes` alone lifts it. In the first round a replayed click had opened a Delete dialog on
    real data. It was closed by hand; care had not been enough.
  - The made-up service had no items, so no contract had ever seen their list. With twelve there, it found two faults at
    once: the ring of the page's size was around a part of the control, and a click on an item cut off by the list's edge
    was lost, since the press scrolled the item from under the pointer. A browser doesn't scroll for a press.
  - Back and Forward in the header pushed the title off a window of 320 at the largest text. The screens' own tests
    passed; the demonstration's, which take minutes, hadn't been run.
  - **Opening 100 items misses gate 2.** Nearly all of the first frame, 7.3 of 8.0 ms on the test window, is laying out the
    texts of all hundred, though a dozen are in view; what is kept from frame to frame saves nothing there. In the
    demonstration on the Intel GPU (`measure-demo.sh 1 screen "" items`, one run, 200 answers in the conversation): with no
    tool the first opening takes 6.4 ms and the next ones 2.3 to 3.0, and going back to the conversation 6.5 to 8.3; with an
    accessibility tool 24.6 to 32.9 and 31.7 to 33.6 on the thread that draws, for a whole view that changes at once. The
    toolkit's `List` lays out only what shows, and is the one that should have the items; a second way beside it wasn't
    added.
- **What a review found of going back** (m3-places, on the entry of m3-find below).
  - A page beyond the end trapped a person: where items went meanwhile, the client showed an empty page 3 of 1, with no
    control that led away. It asks for the last page there is now, once, so that a list that keeps shrinking isn't chased;
    where that one is empty too, Previous leads to the last there is.
  - A place further than five steps kept all that it had loaded, though the code said that it didn't. It keeps what the
    person chose now: the page, its size, the search with its conditions, and whether an item's stages are open. That last
    was lost at any distance.
  - What a search found is asked for again on coming back, as every other read is, and shows meanwhile. What was typed in the
    search and not asked comes back with its place.
  - The model of `kept::*` goes back and forward too, beside sessions that were left before they were read. It found nothing.
- **A place comes back as it was left** (m3-find; [parity](parity.md) S4 to S6, T4, C1 to C5; issue 98). The probe: Back to
  a session kept what was written, and lost the scroll and the focus; and nothing a person could do sent Back at all.
  - The idiom is a browser's: a history entry with a key, a few pages kept whole for coming back (its back/forward
    cache), and the rest read again. The state keeps the views, the screen what is scrolled and focused, by the same
    number for a step; and the toolkit, which owns the focus, is asked to give it back without scrolling to it.
  - Tab selects the one line it comes to, on both backends. Without it a page number typed after Tab was added to the one
    that stood there; the first test of it passed all the same, since 29 and 9 both mean the last page of 3.
  - The least height of the items was two of the first one's at first. One long name on a phone made all of the view
    scroll, and the foot left the window: seen in a capture, by no test. It is six lines of text now.
  - The largest page, 100 items, takes 0.94 ms at worst for a frame of scrolling and 7.9 ms for its first
    (`items::stress`), on this client's own test window, on the drawing thread, without a graphics card. Its rows have no icons,
    so issue 92 isn't needed for them.
- **Checkpoint 2, Ask a question, is done** (PR 105): 23 of 94 rows pass, by use, L1, L2, H1 to H5, H7 and H8 among them.
  Real questions were asked, stopped, and followed up, and the same session reads alike in the web client.
  - **Reviews and use found different faults.** Reading found the orders in which a message was lost or sent twice, and a link
    that could open a file. Use found the caret, the question under its answer, and the double click, which every
    model and review had passed. Neither would have done alone.
  - **One fault was mended twice before its cause was gone.** The client guessed from equal words whether a message had
    arrived. The first mend made the guess better, and the second took it away: words leave a draft only when it is
    certain that they arrived.
  - **The lead decided one thing wrongly:** that an Escape which hides a hint does nothing else. The web's way was
    right, and use showed it.
  - What the web client and the services could do better is in [mikoshi](mikoshi.md) from now on, at Jaime's request. Its
    review found three of its first thirteen entries wrong.
  - Jaime ran checkpoint 1's build on their own desktop: "the progress is great so far". Rough edges wait for the
    milestone's review.
- **A double click could send a message twice** (m3-ask), found by use. The connection broke at once, so the words were
  back in 30 ms, before the second press. For a second after words come back the state refuses to send them, by any key,
  unless the person has changed them (`state/drafts.rs`, `SEEN`). A state has no clock: it waits for `Request::Pause` as it
  does for a read.
  - The model of `kept::*` had never pressed at once. After every step it presses both keys now, and lets time go by as a
    step of its own.
  - A person who leaves a message in doubt finds a notice of it, and what is told last is that it did arrive, once it is
    seen to have.
- **Only a refusal shows that a change wasn't done** (m3-doubt), found by reading. A 502 or 504 was told as a refusal,
  though a proxy sends one after it has passed the change on, and the message went twice untold.
  - The service's own 5xx was read in its handlers and its SDK. It answers 500 to whatever it didn't expect, and a
    bare 503 to a lost database, which can be at the commit. Its 503 that says why, that no agent is configured, comes
    before it begins. So that one is a refusal, a 4xx is, and every other 5xx may have been done:
    `service::only_a_refusal_shows_that_a_change_was_not_done`.
  - In the model of `kept::*`, half the lost messages end with a proxy's 504 now, and a second try excuses an untold
    repeat only until its draft is empty.
- **Ask a question, the round after use** (m3-ask; [parity](parity.md) L2, H2, H7, and S4 for the sessions).
  - Text given back had the caret at its start, on both backends, so "hello" and "more" made "morehello". The contract says
    now where a caret goes when the program changes a text: it stays where only what stands before it came, and goes to the
    end otherwise.
  - After a cut, the question stood under its answer. What was taken but not kept says now where it stood.
  - Escape hides a hint until the person has left its control and come back, and the same press does what it does with no
    hint there, as in the web (issue 104). At first it did nothing else, and with the pointer resting on a button an
    answer took two presses to stop: use found that (H5). A hint
    stands clear of the page's other controls where there is room. At Largest at 390 there is none by Upload: Help is
    below it and the pane's button above, so it still covers Help until Escape or leaving.
  - A lost connection was told as "client error (SendRequest)". It is told in plain words now, with the library's in
    brackets after them.
  - One real answer in `multilingual` was stopped by the button on its first words, and the next message answered. `look`
    has a step for that, `until`, which waits for words in the accessibility tree, up to a limit.
  - A test of the bubble passed while it never saw the title it was about; its planted fault showed that.
- **Words leave their draft only when it is certain that they arrived** (m3-doubt, corrects the entry below on it). A review
  found an order that still lost text: words in doubt with one agent and given up there, then lost on the way to another. A
  read showed the first in the queue, which names nobody, and the client took it for the second.
  - The client had guessed whose a queued message was, from what else was in doubt. The guess is gone. Only an agent's
    own turns count, and what is known to wait for it; where a session has no sub-agent, all that waits is the main one's.
  - The other half is the count before a send, which is now the most that the agent can have been told: a message that was
    given up, or taken and nowhere to be seen, is in it. Two orders more lost text by that count, both with one agent:
    `chat::a_message_that_was_given_up_is_no_sign_of_the_same_words_said_again` and
    `chat::a_message_that_an_answer_is_still_to_take_is_no_sign_of_the_same_words_after_it`.
  - The price: after a second try of the same words, or where they waited for nobody known, a doubt can stay until the person
    sends or clears.
  - The model of `kept::*` had counted the same words across all agents, so a copy in one place hid a loss in another. Each
    time they are written counts by itself now, a message can be nowhere to be seen for a while, and
    `kept::what_was_given_up_is_no_sign_of_what_is_lost_after_it` walks the orders of the review. All three walks fail on
    the code before this.
- **A message that may have arrived could go twice** (m3-doubt), found by reading and then by
  `chat::a_message_with_no_answer_stays_in_doubt_whatever_is_sent_from_another_draft`. The doubt was one for a session, and
  a message from the main side ended that of a sub-agent's. It is the draft's now; `state/drafts.rs` says what ends it and
  what stays in doubt.
  - The model behind `kept::*` had claimed any order and knew one agent in one session. It has a sub-agent, two sessions and
    one that is made, old reads, another window, cut turns that are kept, sessions that go, and drafts changed or cleared
    now. It found four faults more. The same words, sent and written again before the refusal, came back once and not twice.
    A message kept after a cut waited forever once another answer had ended before the next read. A sub-agent's side wasn't
    read again on coming back to it. And the first mend took an undo of a cleared draft for a new message.
  - Every order goes two steps deep from eleven beginnings, where it went three from four; 600 walks of 50 steps go on from
    there. 20,000 of them passed once, in 200 seconds.
  - A link's command carries what the transcript decided of it, so the app reads no address again. A row of the Citations
    dialog is named by what it cites and not by its number.
- **A link in an answer is safe to follow** (m3-links). A review found, by reading, that `Backend::visit`'s promise didn't
  hold; tests that open nothing confirmed what it let through, and `webbrowser`'s source what becomes of it.
  - A hand-written check let through what no browser can read, such as `https://[zz]/../..`, and `webbrowser` takes that
    for the path of a file and opens it. The idiom is to let one parser decide: `url`, the WHATWG's standard, reads a link,
    and its serialization alone is shown and opened. `webbrowser`'s `hardened` is on besides, and `deps.sh` holds that.
  - Refused: a user's name before the host, backslashes, control and format characters, what the standard would mend at
    the host, over 8,000 bytes, a host of over 253, and words that name another host's address. A refused link is its
    words, as text.
  - The hint shows the host in ASCII and whole, and at most 200 letters. A test of it found that a hint with room neither
    below nor above its control started over the window's top, where the host is.
  - A link's hint shows at once, as a browser's status line does, and a button's after half a second still; none shows
    while a person selects, where it would cover the text. Words that name the site with or without `www.` stay a link.
  - Not mended: a tap follows a link before a person has seen where it leads, since touch has nothing that rests (M4).
- **Ask a question, the second of two rounds** (m3-ask; [parity](parity.md) L1, L2, H1 to H5, H7, H8).
  - What a person writes is checked against a model of the service, in every order of three steps from four starts and in
    400 walks of 40 steps (`kept::*`): nothing is lost, nothing goes twice, and what was committed stays after a Stop. Four
    steps deep passed once too. It found no fault in the state; both failures on the way were the model's.
  - A first message with no answer may have made its session all the same. The client says so and reads the list again,
    where the web says only that it failed.
  - A restart keeps no text that wasn't sent, as in the web client.
  - Two real questions, in `multilingual`. The first showed a fault that no test had: an accessibility tool was told a
    message by a name it had before, or by another message's, once a title changed or a message came to stand before it. A
    group was told anew only where its height or place changed. It is now wherever a row of it did
    (`replacing::a_message_is_told_by_the_name_it_has_now`).
  - That answer cited in full-width brackets, `【h8】`, which neither client nor service takes for a citation, so it had no
    links. The second cited `[h4]`, and led to its item.
  - A dialog that fits its window had a scroll bar and a stop for Tab in a window 500 high: its place was rounded to a hair
    less than its content. A list under 0.01 px too long doesn't scroll now
    (`sessions::a_dialog_that_fits_does_not_scroll`).
  - A word into 200 turns, the whole screen on egui, release: a median of 1.03 ms, a 95th percentile of 1.83, the most 2.58,
    with an accessibility tool listening; 0.97, 1.74 at the 99th, 3.07 without.
  - Backspace and Delete had given the toolkit a crate its list does not allow, which `check:fast` refused. The backend finds
    the letter now and the toolkit says how much of it goes, so the list stays as it was.
  - `mise run look` has the steps `moves` and `stills`: between them a shot is what shows, since an answer never rests.
- **A session as the web client shows it** (m3-ask, the first of two rounds; [parity](parity.md) H1 to H4, part of H8).
  - A message of the conversation changes in one way, `Transcript::set`, whether a word comes, a turn is kept, a citation
    resolves or a call opens. The reader's place, the focus and what is open stay. A selection stays on the letters a
    person selected, or is let go where they changed; it never moves to others.
  - A word into a session of 200 turns, release, the whole screen's frame on the own backend: a median of 0.65 ms, a
    95th percentile of 0.88, the most 1.2; into 2 turns 0.49, 0.71 and 1.2 (`session::stress_a_word_into_two_hundred_turns`).
  - An answer's link to the web opens in the person's browser by `Backend::visit`, http and https alone, after it was
    told where it leads. egui's window needed eframe's `links` feature for it.
  - JSON set out by its depth would have made gigabytes of twenty thousand brackets. It is set in 32 levels at the most.
  - A role this client doesn't know was first shown as the agent's. It is named by its own word now.
  - Where an answer is under way its mark never rests, so `mise run look` calls the picture unfinished: its last picture,
    `*-failed.png`, is the capture.
- **Checkpoint 1 of M3, Make it yours:** settings, help, the header and the keys, checked in the running app beside the
  web client. 10 of its 11 rows pass and P7 differs, as Jaime accepted; 14 of 94 pass in all, from 6.
  - **The screen was built in about an hour, and made right in about three.** Use found what no test had: Help's end out of
    a keyboard's reach, words broken at the largest text, keys heard with Super held, a long name cut, a dialog opening
    where another was scrolled to. Reviews found what use hadn't: a scheme no longer followed after a slow start, an
    icon that can't be seen passing the contract, and text copied wrongly after a combining mark.
  - **Most of the mending was in the platform,** so later screens have it: a region that scrolls is reached by keyboard,
    hints show by themselves, lines break by UAX #14, and each kind of dialog keeps its own place.
  - **What to change:** a brief for a screen now names the largest text at 390, a 390 by 500 window, long names, and the
    keyboard alone, so that the builder tries them before anyone else does.
- **The first screens at parity: Settings, Help and the header** (m3-chrome; [parity](parity.md) S1, S3, S7, S8, P1 to P8).
  What was built, and what it taught:
  - Regular text went from 15 to 16 px, as a browser's root text, first and alone, so that every size compares.
  - `Kind::Choice` has keys of its own, asked before its arrows, which only the settings' rows fill: Up, Down, J and K go
    from row to row, where a radio group's would choose. One list, `BINDINGS`, holds the page's keys: the page hears it,
    the header shows it, and the help lists it.
  - The system's scheme is a Reactor over the desktop portal's `SettingChanged`, tested over a socket with a portal of the
    test's own.
  - The toolkit's contract took a disabled control's text and a button shown by its glyph as faults, since no control was
    either before; it now asks 3:1 of the first and the glyph of the second.
  - 16 px text also moved a point of the contract onto the edge of a field, and showed that egui hovers a field from
    5 px beside it. Its radius is 0 now.
  - Icons at 16 px are bold (issue 45), mended apart.
- **Icons as thin as the web's** (issue 45). `native-egui` filled a path by lyon and then drew a line around it to smooth
  its edge, so each stroke grew by about a pixel at 16 px. It now draws a path as a letter is drawn, by how much of each
  pixel it covers, with `vello_cpu`, which egui already carries; lyon left the tree. Over five icons the ink is within
  0.8% of Chrome's at scale 1 and 0.3% at scale 2. A list's 80
  icons add this to every frame, egui's own tessellation included: the medians of 100 frames, over five runs or more, on
  a performance core (on an efficiency core in brackets).

  | | Scale 1 | Scale 2 |
  |---|---|---|
  | lyon's, before | 1.30 to 1.37 ms (1.62 to 1.78) | 1.32 to 1.35 ms (1.58 to 1.75) |
  | `vello_cpu`, a context for each path | 1.17 to 1.51 (1.96 to 2.17) | 1.77 to 1.86 (2.52 to 2.77) |
  | `vello_cpu`, one context a frame, as kept | 1.07 to 1.38 (1.55 to 1.98) | 1.66 to 1.72 (2.37 to 2.73) |

  The worst single frames on a performance core were 3.7 ms with lyon, 4.0 with a context for each path, and 4.0 as kept.
  **80 icons cost more than gate 2's worst frame leaves,** 0.23 to 0.36 ms of 4, as they did with lyon. So the first
  screen with many icons is to be measured, by issue 92, which holds the idea of a small texture for each icon. No cache
  is built. A path as high as a 4K window takes 13.5 to 19 ms, a median measured likewise (the 10.8 first
  written here was the least of ten frames, without tessellation): nothing draws one.

  What is out of sight is now cut away before it is counted: a cubic with the largest coordinates there are took all the
  memory before. No one time limits these stress tests on both a fast core and a slow machine, so they compare with the
  rasterizer's own time for the same paths in the same run: once is 3.7 to 4.2 times it, twice 7.9 or more, and 6 is the
  limit. The cut first gave a closed outline an askew join where it ended, a rounding away from its start; a second
  review found it, and a comparison of 400 paths, cut and whole, now holds it.

  `native-own` now leaves an open outline open and draws a line of two points. The contract counts coverage by itself,
  pixel by pixel; the old one passed over the very line that made icons bold.
- **One stand-in Mikoshi for the tests** ([0009](../docs/decisions/0009-tighten-then-screens.md), B). The tree of contexts
  was held five times and sessions twice, each copy answering a little otherwise; `mikoshi_fixture::store::Store` now
  holds them, with the items and uploads, and a test scripts only what differs. Two conversations,
  `keeps_its_rules` and `lists_keep_their_rules`, are asked of the stand-in in the suite and of this experiment's own
  Mikoshi among the live tests. The first live run found the stand-in wrong, read as it was from the service's source: a
  list read by cursor is counted too. Swapping an item's id and name in the store fails 23 tests, a fault in the tree 33.
  The demonstration's own tree is left (issue 83).
  The first review found the lists, sessions and searches held by no test, and this entry wrong: the state tests'
  `World` still answered items, searches and names from data of its own. It now asks the store, through the client's own
  `Service`; the sub-agents, the rules, and what is done to a session or an ingest still come from `Chats`. One module,
  `pages`, reads a page's query and writes the page. Its cursor names the last entry read, as the service's does; the
  old one was an offset, and a tree test expected the entry it skipped. A world's client takes 12 ms to make, so the walk of
  400 seeds fills one world again rather than make 400: it takes 6.4 s, where it took 4.6. The live tests pass, 10 of 10.
- **What could overturn the strategy, most of it tried** ([0009](../docs/decisions/0009-tighten-then-screens.md), C).
  The demo's 21 PDFs show well by `hayro`. Its two Vorbis files, and MP3, FLAC, WAV and Opus made from one, decode well
  by `symphonia` and `libopus`; nothing was played. AAC and video are downloads, by their licenses
  ([media](../docs/media.md)). One real answer came through the client whole, its citations with it: 12.2 s to the first
  word and 64 ms at most between two pieces, so the chat screen must show the searches meanwhile (issue 84). winit
  0.30's source gives no dropped files on Wayland (issue 82): read, not run. Dropping and picking files are both
  untried, and the uploads slice opens with both. Nothing found so far changes the strategy.
- **`main` was red after pull request 71**, on the tree's opening: 17.7 ms against 16.7 on CI's machine. Measured before
  and after it on the laptop, five times each: 7.0 to 8.2 ms and 7.2 to 8.0, so the code is no slower. The review found
  that the measure, which says it runs alone, ran beside two heavy tests: the stress profile now runs one at a time. The
  measure is the least of five openings too, and a stress test that passes shows its numbers. No earlier run did, so
  what CI's machine usually takes isn't known yet.
- **Two faults of the runner of heavy work,** found by the settings slice's first captures. `look` built inside a sandbox
  with process ids of its own, from which systemd gives no scope, so no target could be built: `look` now runs every
  target's build by `bounded.sh`, outside the sandbox, and the build ends when `look` does, killed or not. And systemd put
  its own values for each `${NAME}` in the command it was given, and `$` for `$$`: a script given to `bounded.sh` in its
  arguments could run otherwise than written. It is told not to. `look:test`'s promises all hold, a new one for that too.
- **Scripts and CI small enough to trust** ([0009](../docs/decisions/0009-tighten-then-screens.md), B). The samples not
  chosen are gone, 36,143 lines, and the tag `bakeoff-samples` holds them. One script, `copy-work.sh`, copies the work.
  `plant` had reported an unseen fault as seen, on the last fault's build: of two plants in a row, the old script called
  the second "seen, 13 of 14 failed" where the new one says "NOT seen, 51 passed", so earlier plants made one after
  another aren't to be relied on. The planner chooses whole crates and their dependents: `touched.py` 249 to 120 lines,
  its table 490 to 184. The phone samples are members of `native/`, so one lock file holds them. Given up: a change of a
  native crate's tests alone may start the phone builds in CI.
- **The suite proves behaviour once, and never the machine's speed** ([0009](../docs/decisions/0009-tighten-then-screens.md),
  B). The toolkit's contract is three entries: `keep_page`, what holds whatever draws a page, once for each of the
  client's states; `keep_drawn`, what a backend draws and tells, on each; `keep_pace`, 4 ms a frame, in release among the
  stress tests. The toolkit's own `desk`, every kind of control with and without a dialog, keeps all of it on both
  backends. `mikoshi-preview`'s contract tests fell from 127 s to 17.6 s here (776 s of processor time to 171), and the
  worst frame in release took about 0.9 ms. The desk found two faults of `native-egui` that the client's screens hadn't:
  a drag that went on selecting after the window lost focus, and a covered field's scroll bar shown under a dialog. The
  review found the page's rules no longer kept on egui for the client's own screens; each state now keeps them there among
  the stress tests, 10 s in release. It also found five of thirteen rules marked Proven short of the standard's own bar.
- **One accessibility vocabulary** (step 5, pull request 71). `native-router` became `native-controls`, which holds
  WAI-ARIA's roles, states and properties, and `native-toolkit`'s `adapter.rs` alone names AccessKit. The first review
  found that the tests read the tree through the adapter's own translation, so a wrong one agreed with itself: `Heard`
  now keeps the nodes a backend handed over, and roles are held against AccessKit's own in a literal table, both ways.
  A text field's node is still the backend's (issue 37), and small leftovers are issue 74. The memory failure of
  2026-12-22 ended the fixer before its report; its commits held the work, and the second review took each item from the
  diff. A fixer's commits should each name the item they close.
- **Step 5, two slices at once (m3-net, PR 70; m3-a11y, PR 71).** Built in parallel in two worktrees, each about
  3 hours against an hour's brief, most of it waiting on long runs under the shared lock. *Network:* the probe found
  that Mikoshi at `ce3a365` reads neither `Idempotency-Key` nor `If-Match`, and no record has a version: a repeated
  message send is queued and answered twice. So the client does its half by the IETF draft (one key per intended
  write, kept across attempts, tested against `native-fixture`'s new ledger), what protects a person today stays the
  rule that a write not safe to repeat is never sent again after any network error or timeout (an ambiguous send is
  told as maybe sent and looked for), and
  the server's half is a proposal (`docs/proposals/safe-writes.md`). Issue 40's convention stays, with why. The live
  test `a_context_made_over_a_connection_that_breaks_is_sent_once_and_held_once` passed against our own Mikoshi; a
  message is proven against fixtures only, since a live message may cost money. `native-core` builds for wasm32 in
  2.3 s, now in the targets check. *Accessibility:* public items naming AccessKit went from 17 across the toolkit to
  6 in its one `adapter` module; egui's 8 are left to issue 69. One tree update (issue 37). A reader's view of the
  real screen, dumped at 1280 and 390 before and after, is identical. A tree row's level and open state were already
  in the tree; Orca's gap is upstream. *Look back:* two builders at once worked, and neither stepped on the other;
  the lock queued their builds. Both overran the hour waiting on full runs, and both `mutants` runs ran out of time
  (hangs at 300 s each; renames counted as changed lines). The one change worth making: a slice that renames or
  stores a person's work names its mutation files in the brief, with a short per-mutant timeout.
- **The model changes.** The lead session moves from Opus 5.5 to Opus 5.6 here, by `claude --continue` and
  `/model`. The records above, the README's next action and the open pull requests carry the work; the new lead is
  asked first to read them and say what it would do differently.
- **Step 4's last slice (m3-screens-split).** *One test binary per crate* (issue 50): every crate's integration
  tests are `tests/it/main.rs` with each file a module, the house idiom of `templates/crate` and `native-catalog`
  (a `tests/main.rs` beside the files would still be found as separate targets). `touched.py` maps a changed test
  file to its binary, and to its module alone (`-E 'test(/^MOD::/)'`) unless another file of the binary names that
  module by a path; the table grew from 27 to 32 rows, a fault planted in each new row failed it. The probe found
  that a lone link is cheap now (rust-lld): the cost was parallel links. For a `native-toolkit` change, the test
  build of it and its dependents went from 80 to 140 s (`native/`) and 44 to 94 s (`mikoshi/`), with 11 to 15 linkers
  at once and 4.4 to 5.9 GB more memory in use, to 3 to 8 s and 6 to 7 s, at most 4 linkers and 0.5 to 1.7 GB (three
  runs each, against a worktree at `9f30f38`, `.agent/scratch/build-deps.sh`). `check:fast` now runs the plan's
  table only when the plan is `all`: `--own` on a `screen.rs` change went from 36.0 to 21.2 s, on a toolkit change
  from 21.0 to 7.1 s. The move found two tests that run themselves again by an `--exact` name, which now needs its
  module: `native-sdk`'s TLS test failed (its parent waited out a 5 s timeout), and `a_full_disk_leaves_what_was_there`
  passed with its child running no test. Both now name their module and assert the child ran one. Removing the
  support modules' `dead_code` allows, which one binary no longer needs, failed Windows CI on Linux-only TLS support,
  now gated as its test is. *The screen by concern*:
  `screen.rs` (1,708 lines) is `screen/` with `names`, `page`, `focus`, `outbox`, `look`, `body`, `header`, `pane`,
  `view`, `over` and `controls`; behaviour and public interface unchanged. *The settle limit* (issue 65): a test's
  window counts a frame's work that can wait in steps (`Budget::steps`, `contract::budget`, 32 rows a frame) where a
  real window counts time. With a probe in `rest`, the 5,000-row stress test's rests took the same frames in debug
  and in release, on both backends (own: 21 at 148, 1 at 152, 3 at 155). That count showed half the steps measuring
  nothing: the list alternated above and below with nothing left above; now a step goes the way that has rows
  (`each_step_of_a_frame_measures_a_row_until_none_is_left`: 20 frames for 640 rows, 38 with the old alternation). A
  frame of fixed work is slow in a debug build: the first full check failed the contract's frame-time rule (47 to
  82 ms against 40) on six of `mikoshi-preview`'s own-backend screens, so that rule now times its frames with the
  time budget a person's window has (`Driver::set_budget`), and the rest of the contract counts steps. Release times
  of the stress test: own 8.7 s, egui 26.9 s (8.5 and 25.3 before). Issue 49 not taken up; the 13.4 s settings test is noted there.

## 2026-12-21

- **Parity on the real screens (PR 63).** The parity and tree contract tests left the demo's own window for
  `mikoshi_screens::Screen` on the fixture feed, both backends, names and assertions kept; the window went, and
  `native-demo` became `mikoshi-preview` (issue 39). The move found a real fault: at home in a narrow window the search
  field, declared a region for its own Escape, was told by both the toolkit and the backend, and after a resize the
  toolkit's disabled node overwrote the backend's (C14 again); `shut` is now the one place a control's own node is
  told (`a_field_with_keys_of_its_own_is_told_by_the_backend_alone`, both backends). Mutants: 42 caught, 3 equivalent.
  The 5,000-row stress test is 8.5 s (own) and 25 s (egui) in release on the real screen, against 2.7 s on the demo:
  heavier, not regressed, but its settle limit counts frames against a time budget (issue 65). About 3 hours; builder
  about 276k tokens, fixer 87k, reviewers 107k and 26k. **The day's balance:** the factory took about 40% of it (PRs
  48, 55, 58), over the fifth CLAUDE.md allows; features come first until it falls.
- **The interface stack (PR 60).** Jaime asked why not HTML and CSS; M5 now weighs the web client's presentation in a
  native shell against the egui client, and 0001 records it as a measurement. Issue 62 holds the wording left.
- **Focus owned by the toolkit, merged (PR 47).** A fresh fixer closed the review's four items in about 25 minutes
  and 150k tokens; the second review, by the first reviewer resumed, accepted at 170k tokens for 90 seconds' work.
  The Android emulator then failed twice; taken for a focus regression, it was a long press the emulator's slow
  frames (1.2 to 1.4 s) read as a tap, seen on m3-shell before any focus work. `select.py` now lets the app settle and
  holds 2 s, noting a retry. The "Gboard keys" FAIL lines, there in passing runs too, are only notes: issue 57. About
  4 hours from brief to merge, a third of it on the emulator. **Waste:** the lead read the notes as the failure
  without asking which script gates the job; the fixer's brief said to wrap `check:fast` in the lock it takes itself
  (a 25-minute deadlock). **Found in the merge:** GitHub keeps auto-merge on across a push, so the emulator fix merged
  without being marked ready again; the lead had read it, but the tool would have merged anything. Review of the first mend
  found it guarded only pushes made through `pr`, after the push. Now what has been reviewed is owned by a commit's
  `reviewed` status, required by the ruleset and posted by `pr ready SHA` on the head GitHub holds; any later commit
  lacks it. `pr` also makes a ready pull request a draft before it pushes.
- **Layered validation reviewed and mended (PR 55).** The review after PR 48's merge found ways a change planned less
  than it needed: a rename hid the crate a file left, the top lint and format settings planned nothing, a dependent's
  test file was never linted, a plan that failed passed the bakeoff gate and skipped `ci.yml`'s required jobs, and a
  merge cancelled main's full run. A fixer added a table of diffs against plans (27 rows, a fault per guard) and
  mended each; a fresh second reviewer found non-ASCII paths, unlinted dependents and samples unbuilt on a toolchain
  change; a second fixer closed them, and a fresh third reviewer accepted, proving the dependents' lint with a real
  build. Issue 56 holds the rest. **The lesson:** the factory's own tooling decides whether anything else is
  checked, so it is checked as a person's work is: exhaustively.
- **The plan's review mended (m3-plan-fix, PR 55).** The review found four must-fix gaps, each reproduced. Mended:
  `touched.py` reads git's paths NUL-separated (`-z`), so a name outside ASCII, which git quotes, plans its crate and
  is read by the include scan; `layered.sh` lints the crates that changed and their dependents, not the changed alone
  (a cargo shim's log: `-p native-tokens` before, `-p native-tokens -p native-egui -p native-components` after);
  `mise.toml` and the top `.cargo/` build every sample; `.gitattributes` is policy; CI runs the scripts step, and so
  the table, on every pull request. The table grew from 18 to 27 rows (with subtests), one for each guard no row held.
  Eleven faults, one each: ten failed their rows; the one that makes a sample's test file a workspace `testfile`
  survives, because the guard that builds a sample from any of its files gives the same plan.
- **The plan's gaps closed (m3-plan-fix).** A review after PR 48's merge found seven ways a broken change merged green.
  `scripts/check/test_plan.py`, in the scripts step, holds a table of 18 diffs on a fixture repository against
  `touched.py`'s lines and `plan.sh`'s outputs; the rows for findings 1 to 4 failed first. Mended: renames read as a
  deletion and an addition (`--no-renames`); Clippy's and rustfmt's settings check every crate, and every build
  setting reaches the policy job; a dependent's test file keeps its `testfile` line; a deleted test file or one whose
  target has required-features is a change to its crate; `layered.sh` builds each package with the features the
  whole workspace unifies (native-egui's `frame` ran 0 tests, now 3); `plan.sh` refuses a line outside its grammar, the
  bakeoff, android and ios workflows run bash with pipefail, and every gate fails on a failed or empty plan; main's
  runs are no longer cancelled by the next merge, and every job has a time limit; who reads a file outside its package
  is read from the sources' `include_str!`s (an include by other than a literal stops the plan), and which workflow
  builds which sample is held by `touched.py` alone, as `build WORKFLOW SAMPLE` lines. `fast.sh` and `mutants.sh` bound
  the lock wait apart from the run, `mutants.sh`'s copy drops removed files, and keeps the worst exit. Ten faults,
  one per guard, each failed its rows.
- **The factory's pace (PR 48).** Jaime accepted six changes and delegated the pace to the lead; then asked that
  validation run only what a change touches, CI included, and that stress tests stand apart from the suite. Measured
  first (warm check: tests are most of it; two families were 1,510 of 1,830 test-seconds; each app test binary links
  64 to 96 s). Built: `touched.py` (the affected crates from the diff and cargo's graph, one owner for local and CI),
  `check:fast` (44 s for a leaf crate, about 6 min for the router, which reaches nearly everything), `mutants`
  (cargo-mutants on the diff, about 2 min a mutant; it found the router's Escape `&&` to `||` that no native test
  sees), `pr`, a plan job in every workflow with gate jobs so all seven checks are required, and a `stress` category
  (C10): nine tests moved, the drags split into 50 in the suite. CI on the PR itself: 185 to 125 job-minutes with
  everything run. Carried: issues 49 and 50. **Waste:** the brief grew three times mid-run and `check:fast` was
  written three times; and the PR merged without review, because the lead's brief let the builder mark it ready.
  Mended: only the lead marks ready, after review (CLAUDE.md, the builder profiles); a review after the fact is
  running. About 1.6 hours, about 265k tokens.
- **Focus owned by the toolkit (PR 47).** The state keeps no focus; the toolkit's `keep_focus` is the only place it
  moves; the page declares on-focus commands, fallbacks, layers with their first control and return to the opener,
  and generations (the DOM's replaced elements). Four acceptance tests, nine faults seen. Review found four must-fix:
  a late tree answer took focus from a person typing; the 4-round cap yielded instead of stopping; a test held
  neither half of "not at all"; a layer's identity shared its region's generation. A fresh fixer has them (the
  first trial of a fresh fixer against resuming the builder, at about 347k tokens). Issue 51 holds the rest.
- **Step 4, first half: the state's shape.** Settings is a closed module (`mikoshi-state/src/settings/`: private
  fields, its own commands, requests and events, `check`, `apply`, `effects`, `answer` checked against its own turn,
  and an outbox); the other six features keep their shared `impl State` for now, since each reaches into the others'
  fields. Events leave by one outbox, `events()`, in place of four drains; the seven mutators are commands. Streams hold
  a one-shot write until it is acknowledged (`an_end_taken_holds_its_stream_until_it_is_acknowledged_in_every_order`,
  4,096 orders). Review round one found a focus request guarded in three layers and the settings module taking any
  answer as its own; the first led to Jaime's one-owner rule and the decision that the toolkit owns focus, next. Faults
  injected for each new test; the demo side pane's focus acknowledgement goes unseen by its 71 tests (the window
  retires in step 4's second half). About 3.5 hours; builder about 310k tokens over two rounds, reviewer about 140k
  over two. The one change worth making: tell a second-round reviewer which first-round items were fixed in code and
  which were deferred.
- **Jaime, on the review of step 4's first half** (a request to move focus guarded in the state, the screen and the
  demo): every operation has one mechanism that is its source of truth, owns all the state it needs, and brokers it to
  its consumers; more than one layer concerned with an operation shows its owner is missing. Added to C14. Focus is held
  today in the state, the toolkit and the screens; the builder proposes its one owner before building.
- **Step 3 of the foundation corrections: drawing.** `Style` carries a font family (a CSS generic or a stack) and a
  numeric weight in place of `code` and `strong`; `Backend` fills and strokes vector paths (egui through lyon, the
  frozen `native-own` by scanlines), held by contract tests on both. A new layer-2 crate, `native-catalog`, holds the
  bundled OFL faces, resolves each stack as CSS does (the desktop's monospace through the XDG portal, then the font
  folders), states each result, and took the sets' catalog and `Themes` from the tokens and the components; `Themes`
  answers with `Resolved` and an outbox. The client draws its interface in the web client's mono
  (`.state/shots/drawing/`). Fonts resolve on a thread from launch; first frame measured at about 205 ms on main and
  branch alike, portal or none (`.agent/scratch/first-frame.sh`). Rework: item 4 stopped on a layering problem the
  builder named (`Themes` returned a layer-7 `Theme`); decided that it returns `Resolved`. Review round one reproduced
  two stalls that would keep the app from opening: a pipe in a person's fonts folder, and a session bus that accepts and
  never answers; both now end by deadline, with the shipped faces stated. The stricter contract checks then found the
  stroke width and monospace-versus-sans unchecked. The lead added a limit on a folder's total font bytes and named
  files without their path, since a note carried the person's home into capture logs. A text size and a stroke width
  each went unseen by every test until a fault was injected. About 5.5 hours, the longest step; builder about 550k
  tokens over three rounds, reviewer about 190k over two. The one change worth making: a five-minute probe of what the
  reference draws (headless Chrome rendering the stack) before designing font resolution; it cost half an hour.
- **Step 2 of the foundation corrections: the layout.** Two Cargo workspaces, `native/` for the platform and `mikoshi/`
  for the client, each directory named as its package, every version in its workspace's table. A metadata check and a
  grep refuse any platform path, include or link into `mikoshi/`; each workspace's `deny.toml` bans every first-party
  crate to the crates its layer allows, with crossing test edges marked and a second pass over normal edges only.
  The agent's tasks are in `.agent/mise-tasks/` under `MISE_ENV=agent`, tool state in `.state/`, CI runs the check's own
  step scripts, and `mise run crate:new` makes a crate from `templates/crate/`. Settled design moved to `docs/`; the
  session page went from 1,170 words to about 260; STANDARDS cites all 19 principle pages (14 applied, 5 with the
  reason they don't); the records use established terms. 713 tests (one split). Review round one found that the bans
  refused third-party crates only, so every upward edge between our own crates passed (six planted), and that deleting
  `lint-toolkit.sh` had lost the toolkit's narrow set; a platform test read the app's source as files; and plain
  `cargo` in a deep worktree failed seven tests on the Unix socket path limit (a relative `../target`), which also let
  `plant` report a fault seen when every test failed for that reason. All mended with injected faults. Dead ends:
  cargo-deny refuses a banned crate with no parent, so the apps can't be listed; mise's `[env]` doesn't reach a plain
  shell. About 2.5 hours; builder about 280k tokens over two rounds, the records editor about 110k, the reviewer about
  120k. The one change worth making: a five-minute probe of a tool's limits before designing on it (the `wrappers`
  parentless case cost two rounds).
- **Step 1 of the foundation corrections: what protects a person's work.** `Jobs` delivers an answer with a
  delivery tag and holds the request until the state has applied it and acknowledged the tag, as a message queue does,
  so no order of the runner's calls sends a one-shot write twice:
  `an_answer_taken_holds_its_request_until_it_is_acknowledged_in_every_order` runs all 4,096 orders of six steps
  against a model. The settings file owns its format in its envelope (`native-sdk`'s `Format`, with the store's
  migration); `Setting::Format` is gone, so no command can name it; a later or unreadable format and its keys are
  written back unchanged. Twelve faults planted, all seen. Review round one found two must-fixes: a format present but
  unreadable as a number was treated as absent, then migrated and lowered (as before the change), and the SDK's own
  tests didn't hold that a migration comes before the change; round two accepted. Its findings for later steps are in
  0008. The check by use ran the real app over five files (none, earlier, later, unreadable format, already stamped):
  none written at start, every choice kept, the earlier file migrated once, later and unreadable formats and their keys
  written back unchanged (`.agent/scratch/step1/`). It noticed that a save rewrites a person's file sorted and
  re-indented, with mode 0600 where it was 0644, and leaves `settings.lock` beside it; carried in 0008. About 2 hours; builder about 160k tokens over two rounds, reviewer about 125k over two. The one change worth
  making: name in a brief the exact request type at stake; "an upload's create" sent the reviewer down the wrong path,
  since that write was a context's create and uploads go through `Streams`.
- **Jaime accepted all seven decisions of the foundation review** ([0008](../docs/decisions/0008-foundation-corrections.md)).
  The review took two architect reviewers about 13 minutes of work together (about 150k and 200k tokens), read-only,
  each on half the layers and every principle page; both returned "change" and agreed on what matters most without
  seeing each other's work. Both refused to write their report files, as their profile forbids, so the lead saved them;
  the change worth making: a brief names the delivery channel the agent's profile allows.
- **The sixth concept: the page as a person meets it.** About 4.5 hours from brief to merge, the longest yet; the
  builder about 830k tokens over four rounds, the reviewer about 260k over two, the verifier about 180k. The brief held
  three points and was right-sized, but its third point (a dialog drawn alone at 390) diverged from the web client and
  was reversed under 0007. Rework: round one found the tree retold whole on nearly every frame (3,000 rows took 37 s to
  open with a tool listening), a contract rule that had lost its bite, and a fault-planting script that could leave a
  fault behind; all mended, 5,000 rows now open in 154 ms. Round two accepted, after killing the script mid-run. The
  hands-on test found the accent magenta where the web's is cyan, inherited by every later use of the accent. AccessKit's
  AT-SPI adapter maps neither level nor open state, and reads a group's size from its parent row; decided: no patch, for
  M5. The one change worth making: a test about what is told counts the nodes sent, not the final tree.
- **Jaime, mid-morning:** a review of the whole foundation before building more, across design, the code's layout, and
  every principle in `~/architecture/architecture/principles`; STANDARDS.md had cited one page of nineteen. Agent
  separation and context architecture were the two named: agent tasks out of a person's view, one home for each detail,
  and plain established terms where the records had coined their own. Icons: the web client's Octicons drawn natively,
  not Nerd Fonts. A progress brief for a colleague, "Agent R&D: Two Days In", rewritten three times toward the first
  article's plain style.
- **Jaime, on seeing the settings captures:** get the initial layout and elements to parity with the web client;
  the palette shown as the current option between arrows, cycled by arrows and keys; and the web client's default mono
  type is missing. Decided as [0007](../docs/decisions/0007-parity-first.md). Found on looking: `default.toml` names the
  monospace stack for `ui`, but the egui backend loads Inter as the proportional face and draws the interface in it,
  and Settings offers no Type group. The settings concept had built proposal 16 (radio rows) ahead of parity; the
  tree's builder was told the same rule mid-work.
- **The fifth concept: settings a person can use and trust.** Measures: about 3 hours from brief to merge; the
  builder about 690k tokens over five rounds (the build, the baseline, the review's mends, the keyboard's reach, the
  check by use's mends), the reviewer about 160k over two, the verifier about 150k. The brief held three points and was
  the right size; the tree went to a sixth concept. What the work found: shipped zen fails its own check 19 times, by
  design (16 hue-distance warnings and 3 notes; the golden table agrees), so a palette that only extends zen said "19
  warnings" it didn't cause. That was the first check's "16 warnings", and the remedy was the linters' idiom (C16):
  count what a set adds against its baseline. Rework: round one found that any save stamped format 2 over a later
  version's file (latent since the format was written; this slice made a second format real) and that a set naming no
  parent was counted against nothing; seven cheaper items went in with them. Round two found that the warnings' keyboard
  reach, claimed in a commit and a test's name, reached only the top of the list (a twelfth to a third of it): the
  test held the first line, not the claim. The check by use found the place in a group told one too high, since
  AccessKit counts from 0 and its adapter adds one, and the test read the raw value, so it held the error; and a palette
  changed while its notice showed wasn't told. Each was mended with a planted fault. `mise run check`: 696 passed.
  The one change worth making: a test is named for what it asserts, and a report says what each test holds; the
  builder's last two reports did, and the claim-versus-test gap didn't recur.
- **The fourth concept: what the client tells a person.** Measures: about 2.5 hours from brief to merge; the builder
  about 390k tokens over three rounds, the reviewer about 310k over two, the verifier about 150k. The brief held four
  points; the builder did three and moved the fourth (a palette's warnings) to the settings concept, rightly. Rework:
  round one found five must-changes, among them a banner that could stand for good while the service answered, and an
  upload left from before started in read-only (the SDK refused it; nothing was written). Round two found that two of
  the mends were wrong in the order the toolkit really runs, that a new retry hid a failing page behind endless reading,
  and that a launch on a closed port said nothing for 15 s; all three mended with the reviewer's own tests. The reviewer
  corrected its own round-one claim: one fault it said it planted never applied (a mise shim), and it now diffs each
  plant. The check by use passed all four items, and found that a screen reader isn't told read-only at launch (it is in
  the first tree, so no event is sent) and that the reason shown is the transport's own string. The one change worth
  making: a capture before the commit, since a cut-off button at 390 was seen only after every test passed.

- **The third concept: the client's own screen, and the raise on Wayland.** Measures: about 1.5 hours from brief to
  merge; the builder about 300k tokens over two rounds, the reviewer about 145k over two, which also ran the raise by
  use. The brief held five concepts; the builder said so at once, did the two that decided (the crate, then the riskiest,
  xdg-activation), and proposed the split, which stands: the screens' fixes are the next concept. The review found five
  must-changes, two of them a person would meet: a local process could end the app with a NUL in a token, and a window
  on another workspace, the case a raise exists for, wasn't raised while the launch reported success. Also: the app's
  own frame path had no test (a planted fault that stopped every answer from showing passed them all), and the layer
  map's words forbade the new crate. All mended, each with a planted fault; the raise held by use from another
  workspace. The experiment's first `unsafe` (the Wayland connection winit holds) was found sound. The one change worth
  making: before a brief is sent, the lead checks it against "one whole concept" (three sizing misses now), and a
  timing-dependent test's planted fault runs three times, not once (the builder's first live test passed with it once).

- **The second concept: the real app shell.** Measures: about 2 hours from brief to merge (21:50 to about 23:50); the
  builder about 350k tokens over three rounds, the reviewer about 250k over two, the verifier about 150k. Rework: the
  review sent back five must-changes (two launches at once both ran, 299 of 300; a silent copy swallowed launches; three
  exit paths skipped the settings write, and no test saw it; any address got write access; a need declared twice and
  checked once), all mended with planted faults. The check by use found what neither could: on Wayland a second launch
  doesn't raise the window, and an unreachable service shows as a raw transport error. Judged as a whole: yes. It ran
  for the first time on the real service, and the shape every native program will copy was challenged against Jaime's
  composition root. Downstream: [hosts](../docs/hosts.md) (Jaime: each host's standards, open ones first), and the next concept,
  the client's own screens. Accepted pushback: no settings Reactor, as State's write-behind is the debounce. My mistake:
  I told the reviewer to share the worktree's `target/` with its scratch copy, and a binary with a planted fault sat in
  it until the reviewer cleaned it; review copies now get their own `CARGO_TARGET_DIR`. The one change worth making:
  that rule, in the reviewer's and verifier's profiles.
- **The upload flake was the code, not the test: work whose answer had come was started again.** `App::settle` took
  every ended job out of `Jobs` at once, then gave the answers to the state one by one, and `take` called `keep` after
  each. A `keep` between the first and the last found the later answers' requests still wanted and no longer running,
  so it started them again; the next `take` cancelled them. Cancelling doesn't stop work on disk, so a note write ran
  again. The trace of a failing run (`.agent/scratch/race-evidence-n7.log`, uncommitted): `put 0 Arrived` ended, upload
  1's answer was taken first, `put 0 Arrived` began a second time, then `remove 0` ran and ended, then the second put
  ended: the note was back. At the next start that person would have seen "Going on with a.txt." for a file that was
  already in its context. The review measured the rest on the unfixed code (`.agent/review/race.md`): **a command the
  runner must never repeat was sent twice**, a non-repeatable create going out as two POSTs in 12 of 300 rounds under
  load, against N7; a settings write began twice in 88 of 100 rounds alone; and the two writes were unordered, so with
  a planted 30 ms delay the disk ended on the older choice in 30 of 30 rounds (never seen unforced). After the mend,
  none of the three in 300 rounds each. The worst fault the experiment has found in what sends a person's work.
  - Reproduced: 22 busy loops beside `cargo nextest run -p mikoshi-state` in a loop, failing once in 7 runs. The test
    alone failed 0 of 150 under the same load, and 0 of 60 with each note write slowed by up to 40 ms: it needs two
    answers to end between two frames. Running copies of the test at once is no way to load it: they share
    `target/tmp/place-up` and fail for that alone.
  - Mended: `take` no longer keeps; `settle` keeps once, after every answer taken out is in the state.
  - Test: `mikoshi-state::app answers_that_end_together_start_no_work_again`. It counts the wakes, one for each piece
    of work however it ends, against the work the state asked for, with all of it ended before a frame takes any.
    Before the mend it failed (8 wakes for 6 pieces of work). It can pass falsely only if the runtime drops a
    cancelled future later than a whole round of reads takes; the review found none in 799 runs on the unfixed code.
  - Reviewed and accepted. Later: a query of `Jobs::tickets` makes the test an equality, and with it one committed case
    pins a write sent once at the runner.

- **The first concept under Jaime's iterative process: settings drive the theme.** Measures, for the report Jaime asked
  for after a few: about 3.5 hours from brief to merge; the builder about 470k tokens over four rounds, the reviewer
  about 210k over two, the verifier about 150k. Rework: the review sent back six must-changes, its second round found
  two more gaps in a person's choices, and the check by use one (the stored format). Judged as a whole: yes, it could
  be used in the real window and checked by use, which found what tests couldn't (no window persists, notices can't be
  dismissed). Downstream: the next concept is the real app shell, since persistence can't be proven by use without it;
  lengths' owner and the layer map came out of it. The one change worth making: brief a concept with its points that
  each leave a compiling branch, so the builder can report on time (it took 2.5 hours against 90 minutes).
- **F6 from the check by use** (`.agent/review/tokens-use.md`):
  - Every save writes `format`, whatever saves it.
  - The migration now runs once, when the state is made. It no longer depends on which sets are offered: format 0
    predates named sets, so its `regular` and `mono` are always the old words.
  - Settings without a format read as format 0 only if they hold a space or type, so a first start has nothing to
    migrate.
  - Test: `a_choice_saved_before_any_sets_are_offered_is_kept_in_this_format`, which failed on a planted fault. A
    first plant, against an old file, didn't fail, because the start's migration writes the format too. That is why
    the test starts with no file.
  - The rest of that file goes to the app shell's concept.
- **The second review accepted the mend, with three more before merge:**
  - Settings now keep a `format` (C13): an earlier version's words are migrated once, and after that a missing set keeps
    its name (`a_person_s_space_set_named_regular_is_kept_when_missing_once_settings_are_migrated`).
  - The catalog's own notices are told with the look's (`what_is_wrong_with_a_folder_is_told_on_the_screen`).
  - The state remembers the last look text, so opening the settings doesn't tell a dismissed notice again
    (`what_is_wrong_with_the_look_is_one_notice_told_once`).

  Each test failed on a planted fault.

  `mikoshi-state::uploads files_go_up_into_the_context_and_nothing_is_left_noted` failed once under the full check's
  load: a note was left that the test expects gone. It passed five runs alone and the next full check. The flake
  predates this branch.
- **The review of `m3-tokens-rs` mended** (`.agent/review/tokens-theme.md`). Its six must-changes:
  - The earlier words are chosen anew under their own key only, and only when the catalog has no set of that name.
  - The look's notice is formatted once when the sets are resolved again, and told only then, so a dismissal holds.
  - The catalog opens regular files only, so a pipe can't hold it. A planted fault hung its test until the time
    limit: the hazard itself.
  - A file gives 20 notices, then "and N more".
  - A set in an extends cycle is listed with the cycle's notice.
  - `Offered` is empty until the client fills it from the catalog.

  Also done:
  - A person's `default.toml` is passed over with a notice.
  - A file that can't be read says why, with its true size when it is too large.
  - A folder is named by its own name only.
  - The palette list says "Default (Zen)".
  - Type is no longer offered.
  - `Color`'s parts are private outside the toolkit.
  - `paint()` is tested one token at a time.
  - The resolver's wasm build is in `mise run check` and CI.
  - New screen tests: the dark scheme with primary's hue on the focus ring, a missing set's text, and a file added
    while running offered when the settings open.
- **Settings joined to the theme** (M3's first whole concept, branch `m3-tokens-rs`, about two and a half hours by one
  ui-engineer, over the 90 minutes briefed). A palette or space set, or a text size, chosen in `mikoshi-state`
  changes the next frame. A type set is stored but changes nothing on screen, since nothing reads font families yet,
  so the settings don't offer it until the fonts slice (corrected after the review); a file added to the person's data folder shows when the settings open; a damaged one is told
  of in the notices while the default stands in, and its name is kept. Components read only token names: `Theme` has
  no `Colors` and no `scaled`, and `literals.rs` refuses a color named outside the theme. Proof read from the screen:
  `a_chosen_palette_space_or_text_size_shows_in_the_next_frame`,
  `a_damaged_palette_of_a_person_s_is_told_of_and_the_default_stands_in`, each failed on a planted fault. Resolving
  takes up to 0.95 ms in release, so the resolved set is kept and only lengths are worked out per frame. Captures:
  `.state/shots/demo/tokens-{zen,everforest,github,catppuccin,harbor,missing}/`. What slowed it: about 60 call sites
  moved by hand-written replacement scripts, one of which doubled a support file; and a layout test that followed a
  line by its index broke when spacing moved.
- **The palettes under Jaime's rule** (each hue reads as its name, every tone holds to its theme), in four short rounds
  on one script. Nothing is turned any more: only Zen's yellow and purple and Everforest's purple are made, and
  Everforest's cyan and blue are moved into their bands. The middle way for light themes: large text at 3:1 in
  character, body text at 4.5. 21 body tones are out of character by that rule, and are notes; 15 failures are left,
  8 of them Everforest light's solids, which no label can make both readable and in character (its ink is a mid grey).
  That is Jaime's choice, with solids outside the theme as the default. The rounds were small enough to slip: each
  fixed one rule and found the next conflict. Briefing the whole rule at once, with what to do when two rules can't
  both hold, would have taken one round.
- **M3's design:** the interface assessment took 8 minutes of agent time and 175k tokens; the token design two rounds,
  the first sent back because its check tested about half the pairs it listed, and passed on unrounded colors. The
  second round met every must-change. Holding hues 0.07 apart then turned two reds pink, so the lead took a default that
  turns only hues we make (A10). A check generated from the document's own table, and a crop at full size beside a
  sheet, would each have saved the reviewer a step; both are now how the script works.
- **M2 closes.** Its report: [Agent R&D: Milestone 2](reports.md). Looking back on the day: the rounds that went best had
  one outcome and four items or fewer (the second review of 0002 took three minutes); the worst held thirteen and ran
  four hours. Most waste came from test harnesses, not from the code: six CI rounds on the phones and a measured
  screen that hid what it timed. The one change worth making is already made: the checklist in `platform-engineer`'s
  profile, and "a capture is looked at before its numbers count". Joining branches cost two clashes in the records;
  merging each branch soon after it passes keeps them small.
- **0002's check 6 passes:** our screen opens, draws, and takes typed text on CI's iPhone simulator, in 234 lines against
  800, through eframe's own UIKit path. Four rounds of ten minutes: two were the test harness (captures resolved after
  `cd`, no logger installed, so the app died silently). A `cargo check` for the simulator's target on Linux caught the
  clipboard library's break before any CI minute. Android's merge also failed once on its harness: an input method
  selected before the system knew it.
- **0002's check 5 passes:** selection by touch on the Android emulator in 251 lines of ours, against 600. Four CI rounds
  of 18 minutes: three found faults in the test script, one a fault of ours (tapping Copy moved the focus and scrolled
  the view). A host test written first would have found that in seconds; a local emulator would have found the rest in
  minutes. In egui's way: its clipboard is memory only on Android, and its long press is private. Reviewed and
  accepted; two lines changed after the review.
- **Each click acts on what is under it, however soon it follows the one before** (Jaime). A double click on Send that
  also stopped the answer is the person's to avoid, and not the program's to guess at. Two rules that refused such
  clicks were taken out again the same afternoon.
- **0002 is settled again:** egui, beneath our own toolkit layer. The dialog's stall came from hiding what it covers, which
  made Linux's adapter remove and add 28,935 nodes. Covered nodes now stay, under a modal dialog, and the worst frame is
  5.0 ms where it was 90. A gap of three times between two ways of timing came from the test screen: 200 "Save answer"
  buttons that hid the answer being timed. Four limits are still missed, all in our own code, each dated for M3.
- The second review took three minutes against fifteen, with a brief of four items in place of eight.
- **Agents were given too much at once.** One builder's round after the review held 13 items, then 8 more, and ran past
  four hours before its first report. Its scripts plant 91 faults, most of them run through six crates' tests, and older
  ones were run again in code that hadn't changed. Two tests hung for 15 minutes with no limit. The measurement that
  decides 0002 came last. The verifier had meanwhile checked code that the review was about to change. The rules in
  `CLAUDE.md`, "Spending agents well", come from this.
- The whole screen was used by hand and timed at `98273f3`. Without an accessibility tool no frame passed 2.2 ms. With
  one, streaming stays under 3.4 ms, but opening the dialog or the drawer takes up to 54 ms on performance cores and 90
  on efficiency cores, and it grows with the conversation. That misses the limit set the same morning, so 0002 isn't
  settled. A check of the conversation alone could never have shown it.
- Used by hand, `/` sent its command and typed itself too, and a double click on Send also pressed the Stop that took its
  place. Every test had passed: they press keys without the text a window sends along, and click once.
- Jaime asked for a review of the finished whole before the standard is written, to find waste and the conventions worth
  teaching, as commands apart from controls was. It is M5 now, and the standard and the report are M6.
- Jaime asked for the interface itself to be evaluated, the web client and its standards included. It comes twice: the web
  client before M3's first slice, so that weak spots aren't copied, and both clients in M5.
- Jaime will test the client in M5 as its user, with about three variants to compare and combine.
- 0002's first draft was sent back: its new speed limit was too loose to fail. Jaime accepted the stricter one.
- The toolkit layer was checked independently. Pinned to performance cores, no frame of 20,677 passed 4 ms with an
  accessibility tool listening; unpinned, 6 of 18,783 did, so check 2 still fails as written, by less than half a
  millisecond. The same components run on our own text and editor with no change to them.
- **A refactoring had blinded the tests.** When they moved onto the shared driver, they began to read what components
  ask to be painted, and no longer what egui paints. All 94 passed with no text drawn at all. A test that is moved has
  to be seen failing again.
- The core is complete. The resume fault was real: a half-written note was read as a whole one, and a write that
  outlived its client held no lock, so a file could be sent twice. The test had failed 393 of 1,500 runs under load,
  and fails none of 1,000 now. CI had shown it by chance.
- Uploads, item content, stages, and stored settings are built, the last slice of the core. Its review found that an
  unfinished upload went to whichever service the next run talked to: a person's file could have reached a service
  they never picked for it. Found by reading; 390 tests had passed.
- CI failed on a test of resuming uploads that had passed on the laptop. Run 200 times there, it failed 6. Most were the
  test's own race, and one kind was real: the next client began the upload anew, as if its note held no ticket. A test
  that fails now and then is read before it is called shaky.
- An unused import had kept every test from running on Windows, and a run that stops at its first failure had hidden the
  rest. CI now runs them all: 386 of 387 passed on Windows the first time.
- An agent printed the clone's committed `fnox.toml` while finding out whether ingest costs money, so encrypted keys
  were in its output. Nothing was decrypted. Briefs now name the files that hold keys and forbid opening them.
- Chat, tool rules, and events are built, about 10,000 lines with tests. The review found no path that sends a
  message twice or loses streamed text. It did find that "always allow" had no test: a one-time approval could have
  become a standing rule, and 283 tests would have passed. 8 of its 32 planted faults survived.
- **A fault in `capstone-mikoshi`** at `ce3a365`, read in the code by the reviewer: the web client prefixes a
  sub-agent's waiting calls twice (`web/src/sdk/answer.ts:494`), though the service already sends them prefixed
  (`domain/chat/bound.go:406-418`). We had copied the fault, and our test double too, because both followed the web
  client and not the service.
- **A gap in the service,** for the report: a message carries no id from its sender, so a client whose send got no
  answer can only look for the same words. An id minted by the client, and given back in the queue, in
  `message_started`, and in the turn, would settle it.
- The toolkit layer is taken out of the transcript, and the context tree runs on it. Its conditions are still to be
  measured and checked.

## 2026-12-19

- The command layer was sent back by its reviewer, on a sound design. What covers a control was decided in one of
  three places, so a click on an option could pass a dialog that a key couldn't. Undo would have reverted other
  people's changes. 647,360 key presses had missed the drawer, which two planted faults showed: an exhaustive
  sweep is only as good as the rules it asserts.
- Jaime asked which reusable patterns would contain egui's friction. The transcript had solved problems inside
  itself that every list and control will have. [A toolkit layer of our own](../docs/toolkit-layer.md) is proposed, to be
  tried by extraction with a second user. Jaime chose to explore it on both egui and our own SDK. Only one crate
  of our SDK's sample names `masonry_core`, and this layer would take that crate's place.
- M2, the domain layer: contexts, items, and search. The review sent it back over its shape, not its behavior:
  one damaged entry hid its page and every page after it, and two tests could pass on wrong code. A small
  command-line program, the second caller C12 asks for, showed which joins a view would have repeated.
- Two faults in `capstone-mikoshi` at `ce3a365`, found by the builder and confirmed by the reviewer with reads on
  the local stack. They are for its owner; nothing there was changed.
  - A refused search filter is numbered after the server sorts them (go-web-sdk v0.22.0 `query.go:161`,
    `domain/search/service.go:186`), and `web/src/domains/search.ts:168` applies the number to the order in the
    URL. With two filters, the wrong one can be marked. Naming `field[op]` in the answer would fix it.
  - `duration[like]` and `created_at[like]` answer 500 where contexts refuse them
    (`domain/search/service.go:194`, against `domain/contexts/entities.go:215`).
- The permission check stopped one command of the domain's builder: among its probes were a delete and a retry on
  demo data, sent to see the refusals. Nothing ran. Briefs now forbid such probes.
- Jaime proposed that keys and clicks invoke the same commands, instead of keys driving buttons. Adopted as
  candidate N7, and check 3 of the proof now tests it. It would have prevented Enter on Cancel creating a
  context, and Enter on a folder sending a draft, if the router knows where focus is.
- Jaime set a constant aim: structure operations to be as reusable as possible. It is candidate C12, and each
  slice of the client records how it did.
- M2, the transport: the review found no size limit on anything read, and a reconnect loop of 601 requests a
  second. Both are fixed, and became rule C11. A test for a promise about cancelling found a third fault:
  a reader that cancels after each poll never timed out on a silent stream.
- The transport's builder committed two 8 GB crash dumps beside its fixes, and GitHub refused the push. One
  is of the `client` test binary and one of `events`, both aborted, two minutes apart, while the builder was
  breaking code on purpose to test the tests. Broken size limits would explain 8 GB, but nobody confirmed it. The private-details check had passed
  them, because it skips binary files. It now refuses dumps and any file over 1 MiB. The commits were made
  again on a clean branch, and the first ones never left the laptop.
- Started M1. Screened GPUI and Makepad ([frameworks](../docs/frameworks.md)). GPUI has the strongest
  features so far but fails the license gate on three MPL-2.0 crates, now question A2. Makepad drew
  with a third of its window black in headless `sway`.
- Screened Xilem and Dioxus Native. Xilem passes the license gate but has no dialog, Markdown, or
  tree. Dioxus Native fails it on 14 MPL-2.0 crates and drops a screen reader's actions. The scout's
  summary said neither passed the license gate; its own table and a second run say Xilem does.
- Jaime agreed to allow MPL-2.0 for any crate and OFL-1.1 for fonts
  ([0003](../docs/decisions/0003-licenses.md)), which closed question A2. GPUI and Dioxus Native now pass the
  license gate.
- Screened egui, Iced, and Freya, which finishes the screen. Shortlisted GPUI and egui. Iced has no
  accessibility tree. Freya's license rejection was a false alarm: the crate compiles only for
  fuzzing.
- Jaime moved accessibility from a gate to a scored column
  ([0004](../docs/decisions/0004-accessibility-scored.md)). Iced came back into consideration.
- `architect-reviewer` asked for revisions. The lead had said accessibility was all that held Iced
  back, but its buttons and checkboxes can't take focus at all, so it gets a probe before a sample.
  The cuts were also judged unevenly, and their reasons are rewritten.
- Screened libcosmic at Jaime's suggestion. Its buttons take keyboard focus, but its fork of Iced has
  no selectable Markdown and its CI never builds Windows or macOS. Iced's probe uses plain Iced.
- Jaime asked about a client platform of our own. The plan stays with our own components on a
  framework; each sample records what we wrote ourselves, so 0002 can weigh a toolkit too.
- Built the `look` harness. Dead ends: headless `sway` has no pointer device, so clicks sent by
  `swaymsg seat` reach nobody, and `look` drives a virtual pointer itself. The accessibility bus
  fails under `dbus-broker` in a private session, so it runs under `dbus-daemon`.
- Typed Chinese, Japanese, and Korean through real input methods in `look`, in a GTK test program. No
  Rust framework has been tried that way yet.
- `architect-reviewer` broke the harness's isolation by test: a sandboxed program could have files
  outside moved, choose which process was killed, and read the home directory. All are fixed, and
  `mise run look:test` tries them again. The network is still shared, so a program can reach local
  listeners. The review also found the samples' spec too loose to compare by, and it was tightened.
- Built the GPUI sample ([`bakeoff/gpui/README.md`](https://github.com/JaimeStill/spike-rust-clients/tree/bakeoff-samples/bakeoff/gpui/README.md)). Its builder said every row worked; an
  independent check found that Space did nothing in the dialog, Enter on Cancel created the context,
  and the answer was crushed at 720px. Those are fixed. Its tree and list needed most of their keys
  written. `live` and scrolling hold 50 to 60 frames a second.
- The private-details check matched a public crate's name by chance, so it now reads an untracked list
  of allowed lines.
- Built the egui sample (`bakeoff/egui/README.md`). The check found ten faults in two rounds, one made
  by a fix: focus lost, and a kept draft created by the key that opened the dialog. egui also copies
  a paragraph that isn't highlighted, which the sample works around; 1,500 random selections agreed.
- Samples built by one agent and marked "works" held faults in every case. Pressing every key on every
  control, at widths between the two in the spec, is what found them.
- Probed keyboard focus in Iced. It closes through the public API, in about 610 lines, so Iced gets a
  full sample.
- Windows checkouts changed line endings and broke a fixture test, so `.gitattributes` pins them.
- Jaime leans to egui: a base we can build our own opinions on matters more than what comes
  ready-made ([milestones](milestones.md)). The lead had leaned to GPUI for its Markdown and selection.
  Android counts heavily too, so egui runs on an emulator before the decision. Nothing is decided
  until that and the Iced sample are checked.
- Jaime restated the goal: the foundation for a native client platform, and the Rust standards under
  it. Mikoshi is only the subject. The decision now also weighs a client SDK of our own.
- Sizes, in lines without comments or blanks but with tests kept in `src/`: egui, its renderer, and its
  shells come to about 72,000, and GPUI with its components and three platforms to about 377,000.
  Masonry, a toolkit core on the shared libraries, is about 28,500 with its widgets and shell.
- Jaime likes an SDK of our own more and more: the community crates' edges become its layers, each
  behind an interface of ours so that it can be replaced, and its shape starts the Rust Elemental
  principles. It goes into the standard as candidate N6. One small screen on `masonry_core` and
  `parley` is to test it, beside egui, before decision 0002.
- Iced's sample: fastest in the list and long conversations, and the most code of the three frameworks. The check found seven faults, such
  as Enter anywhere sending a draft. All are fixed. The
  architect counts three as traps in Iced's design, and two from its having no owner of focus.
- Our own SDK, on `masonry_core`: [six of seven conditions](../docs/client-sdk.md). It works, at about
  four times egui's code for the same parts. The lead had told Jaime it takes 240 MB; that is a first launch, and later ones take 82.
- Four checks the spec lacked join the list for any component library: Enter in one control never acts in
  another, reaching the end resumes following, text being composed is never lost, and focus is never on
  something hidden or gone.
- Android: the egui sample [runs on an emulator](../bakeoff/egui-android/README.md). Unchanged, it receives
  no typed text and hangs when reopened. 475 lines of our own, with no fork, fix both. Touch selection
  is the hardest part left, and no real phone has been tried.
- No sample but our own SDK's drew anything in CI, so egui gained a test that draws through wgpu.
- Our own sample crashed Windows' software adapter from inside Vello's shaders. egui drew on the same
  adapter. The lead first told Jaime that tests drawing at once were the likely cause, which was wrong.
- Our own sample's drawing tests had passed on Linux in CI by skipping, for want of a driver. A test
  that skips must say so where someone looks.
- `architect-reviewer` challenged decision 0002 and sent it back twice. The choice stood. The proof of its
  riskiest module moved ahead of every view, and each condition got a number it can fail.
- Settled [0002](../docs/decisions/0002-foundation.md): our own client SDK, in layers, on egui. This closes M1.
- Wrote one spec and fixture for every sample.
- wgpu apps draw in headless `sway` here with `WGPU_BACKEND=gl LIBGL_ALWAYS_SOFTWARE=1`: no software
  Vulkan driver is installed. egui and Iced also drew without it, by a path nobody identified.
- Planned with Jaime: scope, licenses, test data, platforms
  ([0001](../docs/decisions/0001-scope-and-licensing.md)). Wrote a synopsis for general readers, which
  Jaime approved, and got the go-ahead.
- Bootstrapped the repository: the workspace, checks, a push guard, CI for three desktop systems,
  six agent profiles, and the parity matrix. `mise run check` passes locally.
- The local Mikoshi answers with all twelve readiness checks. The stack script first left its
  background service holding the caller's output open, so a caller reading it never finished; the
  service's whole subshell is now redirected.
- Loaded the demo dataset into the local Mikoshi: 18 contexts, 46 items, 51 placements.
- Ran the handoff test: a fresh agent, given only the repository, named the next action, the
  boundaries, and the roles. It found the repository's creation unassigned, the step after M0
  implied, merging and milestone approval unstated, and no way named to notify a person. All are
  now written down.
- Created the public repository and pushed. The private-details check caught all three planted
  details, and the pre-push hook refused another remote. CI passed on its first run on Linux,
  macOS, and Windows
  ([run](https://github.com/JaimeStill/spike-rust-clients/actions/runs/50508714741)).
- Closed M0.
