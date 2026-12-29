//! The client's own screen, [`mikoshi_screens::Screen`], on a made-up service, for `mise run look`, for the bench,
//! and for the tests that hold it to the parity matrix and the toolkit's contract.
//!
//! It composes what `mikoshi-app` composes, but for the feed: in place of the service and the disk, the
//! [`client::Fixture`] answers at once from made-up contexts and a made-up conversation.
//!
//! `LOOK_SCREEN` names what is open or how the service is, a long text's states among them (`beginning`,
//! `reading`, `unread-rest` and `too-long`), a PDF's (`pdf`, `pdf-letters`, `pdf-slow`, `pdf-failed`, `pdf-damaged`, `pdf-awaited`, `pdf-most`,
//! `pdf-locked` and `pdf-large`), a recording's (`tape`, `tape-coming`, `tape-lost`, `tape-playing`, `tape-waiting`, `tape-paused`,
//! `tape-ended`, `tape-unheard`, `tape-damaged`, `tape-too-large`, `tape-spoken`, `tape-clicked`, `tape-hissing`, `tape-uneven`, `tape-half-read` and
//! `tape-unread`), none of which is ever heard, a video's (the same with `film`,
//! `film-tall`, `film-tiny`, `film-doubted` and all else that `tape::Reel::of` reads), a copy's
//! for another program (`copy-coming` and all else that `copying::Copy::of` reads, which nothing is ever opened by), and a search's
//! (`results`, `most`, `prompt`, `none`, `searching`,
//! `refused-search`, `filters` and `refused-filters`), or `chats`, those of a context, or `cut-off`, a message whose context is gone, or `not-updating`,
//! what shows as the service goes away, or `refused-session`, one that is refused since a message was begun in it, or `kept`, a
//! new context whose place is, or `no-answer`, an answer that ended without a word, or calls that wait for a decision (`asking`, `chosen`, `doubted`, `asking-side`,
//! `strange`, `reaching` and `huge`), or sub-agents (`agents`, `eight-agents`, `eight-agents-long` with a long name's side,
//! `eight-agents-summer` and `eight-agents-winter` with those of two called alike but for a word, `agent-ended`,
//! `agent-unread`, `agent-lost` and `agent-nobody`), or the answers to save (`answers`, `saving-answer`, `saved-answers`, `six-saved`,
//! `refused-answer` and `lost-answer`), or an analysis by where it came from (`analysis`, `extraction`, `bound`, `gone-origin` and
//! `unread-origin`), or the stages of a file's ingest (`untold`, `queued`, `processing`, `committing`, `attempt-2`, `worked`,
//! `failed-ingest`, `cancelled`, `completed`, `retried-same`, `retried-other`, `retried-new`, `lost-stages`, `unkept`,
//! `half-kept` and `half-kept-failed`), or the signal
//! flow (`signals`, `signals-over`, `signals-retried`, `signals-cancelled`, `signals-connecting`, `signals-quiet`, `signals-lost`, `signals-ended`,
//! `signals-many`) and its events (`events` and `no-events`), or the upload dialog (`upload`, `dropped`, `uploads`, `stuck-files`
//! and `most-files`), or the chats of every context (`all-chats`, `no-chats`, `found-chats`, `no-chat-found` and `chats-within`), `LOOK_THEME` the scheme, `PREVIEW_PALETTE` the palette set, `PREVIEW_TEXT` the text
//! size, `PREVIEW_THEMES` the folder of a person's sets, `PREVIEW_ROWS` how many contexts there are, and
//! `PREVIEW_AT` where it opens: `talk`, the conversation, by default; `home`; or `deep`, a context three pages
//! down its parent's children. `BENCH_COPIES` puts that many answers, which differ from each other, before the
//! last, and `BENCH_CALLS` has that many calls wait for a decision. `PREVIEW_BOXES` shows the boxes of the layouts, with their names,
//! and `PREVIEW_STILL` has a person want less motion.
//!
//! `BENCH` measures: `live` while an answer streams beside the tree, `scroll` from the first message to the last,
//! `changes` around each change of width, text size, and scheme while an answer streams, `tree`, `dialog`, and, in a
//! narrow window, `drawer`, and `items`, a page of a hundred of them that opens. `connect` measures an accessibility tool that comes while the app runs.

/// Makes a test on egui, which is what ships, of a function that takes a backend.
#[cfg(test)]
macro_rules! on_egui {
    ($($(#[$meta:meta])* $test:ident),* $(,)?) => {
        mod on_egui {
            $(#[test]
            $(#[$meta])*
            fn $test() {
                super::$test::<native_egui::testing::Contract<_>>();
            })*
        }
    };
}

mod bench;
pub mod client;
mod contexts;
#[cfg(test)]
mod contract;
mod copying;
mod item;
mod keeping;
#[cfg(test)]
mod keys;
#[cfg(test)]
mod looks;
#[cfg(test)]
mod overlay;
#[cfg(test)]
mod page;
mod paper;
#[cfg(test)]
mod parity;
#[cfg(test)]
mod places;
mod rules;
mod search;
mod session;
mod signals;
mod stages;
mod tape;
#[cfg(test)]
mod told;
mod upload;

use bench::Measure;
use client::{Finding, Open, Options, Shown, Since};
use contexts::{DEEP, Stock, name_of};
use copying::Copy;
use item::{Held, Shows};
use keeping::{Keeping, Made};
use mikoshi_screens::scheme_named;
use mikoshi_state::location::Location;
use mikoshi_state::settings::{Layout, SetName, Setting, TextSize};
use native_catalog::Themes;
use paper::Paper;
use rules::Ruling;
use search::{Texts, Went};
use session::Talk;
use signals::Relay;
use stages::Ingest;
use std::env;
use std::process::ExitCode;
use tape::Reel;
use upload::Adding;

/// Shows what the environment names, and says how that went.
pub fn main() -> ExitCode {
    let outcome = themes().and_then(|themes| {
        let options = options()?;
        native_egui::open(window(&themes), move |adapter, _| {
            client::Client::new(options, themes, adapter)
        })
        .map(|_| ())
        .map_err(|fault| fault.to_string())
    });
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(fault) => {
            eprintln!("mikoshi-preview: {fault}");
            ExitCode::FAILURE
        }
    }
}

/// What is open over the screen, or how the service is, as `LOOK_SCREEN` names it.
fn options() -> Result<Options, String> {
    let mut options = Options {
        system: scheme_named(env::var("LOOK_THEME").ok().as_deref())?.unwrap_or_default(),
        wants_less_motion: env::var_os("PREVIEW_STILL").is_some(),
        shows_boxes: env::var_os("PREVIEW_BOXES").is_some(),
        measure: measure()?,
        ..Options::default()
    };
    if let Ok(palette) = env::var("PREVIEW_PALETTE") {
        let palette = Setting::Palette(SetName::new(palette));
        options.settings = options.settings.with(palette);
    }
    if let Ok(size) = env::var("PREVIEW_TEXT") {
        let size = TextSize::ALL
            .iter()
            .find(|it| it.label().eq_ignore_ascii_case(&size));
        let size = size.ok_or_else(|| format!("no text size '{size:?}'"))?;
        options.settings = options.settings.with(Setting::TextSize(*size));
    }
    if let Ok(name) = env::var("PREVIEW_LAYOUT") {
        let layout = Layout::ALL.iter();
        let named = |it: &Layout| it.label().eq_ignore_ascii_case(&name);
        let layout = layout.copied().find(named);
        let layout = layout.ok_or_else(|| format!("no layout '{name}'"))?;
        options.settings = options.settings.with(Setting::Layout(layout));
    }
    if let Some(rows) = number("PREVIEW_ROWS")? {
        options.stock = Stock::Many(rows as u64);
    }
    if let Some(copies) = number("BENCH_COPIES")? {
        options.talk = Talk::Many(copies);
    }
    if let Some(calls) = number("BENCH_CALLS")? {
        options.talk = Talk::Waiting(calls);
    }
    match env::var("PREVIEW_AT").as_deref() {
        Err(_) | Ok("talk") => {}
        Ok("home") => options.location = Location::HOME,
        Ok("deep") => {
            options.stock = Stock::Deep;
            options.location = name_of(DEEP).map_or(Location::HOME, Location::Context);
        }
        Ok(name) => return Err(format!("no place '{name}'")),
    }
    let screen = env::var("LOOK_SCREEN").unwrap_or_default();
    match screen.as_str() {
        "" | "main" => {}
        "drawer" => (options.open, options.is_wide) = (Open::Drawer, false),
        "dialog" => options.open = Open::Dialog,
        "query" => options.open = Open::Query,
        "refused" => options.open = Open::Refused,
        "rename" => options.open = Open::Rename,
        "renamed" => options.open = Open::Renamed(Since::Nothing),
        "undone" => options.open = Open::Renamed(Since::Undone),
        "unanswered" => options.open = Open::Renamed(Since::Failed),
        "overtaken" => options.open = Open::Renamed(Since::Overtaken),
        "move" => options.open = Open::Move,
        "delete" => options.open = Open::Delete,
        "notices" => options.open = Open::Notices,
        "settings" => options.open = Open::Settings,
        "help" => options.open = Open::Help,
        "item" => options.open = Open::Item(Held::Markdown),
        "details" => options.open = Open::Item(Held::Details),
        "json" => options.open = Open::Item(Held::Json),
        "beginning" => options.open = Open::Item(Held::Long(Shows::Beginning)),
        "reading" => options.open = Open::Item(Held::Long(Shows::Reading)),
        "unread-rest" => options.open = Open::Item(Held::Long(Shows::Failed)),
        "too-long" => options.open = Open::Item(Held::Long(Shows::TooLong)),
        "picture" => options.open = Open::Item(Held::Picture),
        "pdf" => options.open = Open::Item(Held::Pdf(Paper::Drawn)),
        "pdf-letters" => options.open = Open::Item(Held::Pdf(Paper::Lacking)),
        "pdf-slow" => options.open = Open::Item(Held::Pdf(Paper::Slow)),
        "pdf-failed" => options.open = Open::Item(Held::Pdf(Paper::Failed)),
        "pdf-damaged" => options.open = Open::Item(Held::Pdf(Paper::Damaged)),
        "pdf-awaited" => options.open = Open::Item(Held::Pdf(Paper::Awaited)),
        "pdf-most" => options.open = Open::Item(Held::Pdf(Paper::Most)),
        "pdf-locked" => options.open = Open::Item(Held::Pdf(Paper::Locked)),
        "pdf-large" => options.open = Open::Item(Held::Pdf(Paper::Large)),
        name if let Some(reel) = Reel::of(name) => options.open = Open::Item(reel.held()),
        name if let Some(copy) = Copy::of(name) => {
            options.open = Open::Item(Held::Copied(copy));
        }
        "unshown" => options.open = Open::Item(Held::Unshown),
        "word" => options.open = Open::Item(Held::Word(None)),
        "word-found" => options.open = Open::Found(Texts::Passage),
        "record-found" => options.open = Open::Found(Texts::Record),
        "word-reading" => options.open = Open::Item(Held::Word(Some(Ingest::Processing))),
        "word-unread" => options.open = Open::Item(Held::Word(Some(Ingest::Failed))),
        "word-cancelled" => options.open = Open::Item(Held::Word(Some(Ingest::Cancelled))),
        "unknown-kind" => options.open = Open::Item(Held::Strange),
        "old-item" => options.open = Open::OldItem(Held::Markdown),
        "old-beginning" => options.open = Open::OldItem(Held::Long(Shows::Beginning)),
        "old-word" => options.open = Open::OldItem(Held::Word(None)),
        "trying-item" => options.open = Open::TryingItem(Held::Word(None)),
        "old-pdf" => options.open = Open::OldItem(Held::Pdf(Paper::Drawn)),
        "unread" => options.open = Open::Item(Held::Unread),
        "results" => options.open = Open::Search(Went::Found(Texts::Dozen)),
        "most" => options.open = Open::Search(Went::Found(Texts::Most)),
        "prompt" => options.open = Open::Search(Went::Unasked),
        "none" => options.open = Open::Search(Went::Nothing),
        "searching" => options.open = Open::Search(Went::Reading),
        "refused-search" => options.open = Open::Search(Went::Refused),
        "filters" => options.open = Open::Filters(Went::Found(Texts::Dozen)),
        "refused-filters" => options.open = Open::Filters(Went::Refused),
        "upload" => options.open = Open::Upload(Adding::Nothing),
        "dropped" => options.open = Open::Upload(Adding::Listed),
        "uploads" => options.open = Open::Upload(Adding::Going),
        "stuck-files" => options.open = Open::Upload(Adding::Stuck),
        "most-files" => options.open = Open::Upload(Adding::Most),
        "rules" => options.open = Open::Rules(Ruling::Some),
        "no-rules" => options.open = Open::Rules(Ruling::Nothing),
        "reading-rules" => options.open = Open::Rules(Ruling::Reading),
        "unread-rules" => options.open = Open::Rules(Ruling::Failed),
        "old-rules" => options.open = Open::Rules(Ruling::Old),
        "old-rule" => options.open = Open::Rules(Ruling::OldWritten),
        "trying-rules" => options.open = Open::Rules(Ruling::Trying),
        "removed-rule" => options.open = Open::Rules(Ruling::Removed),
        "new-rule" => options.open = Open::Rules(Ruling::Written),
        "outdone-rule" => options.open = Open::Rules(Ruling::Outdone),
        "refused-rule" => options.open = Open::Rules(Ruling::Refused),
        "answers" => (options.open, options.talk) = (Open::Answers(Keeping::Nothing), Talk::Long),
        "saving-answer" => {
            (options.open, options.talk) = (Open::Answers(Keeping::Saving), Talk::Long)
        }
        "saved-answers" => {
            (options.open, options.talk) = (Open::Answers(Keeping::Saved), Talk::Long)
        }
        "six-saved" => (options.open, options.talk) = (Open::Answers(Keeping::Six), Talk::Many(6)),
        "refused-answer" => {
            (options.open, options.talk) = (Open::Answers(Keeping::Refused), Talk::Long)
        }
        "lost-answer" => (options.open, options.talk) = (Open::Answers(Keeping::Doubt), Talk::Long),
        "analysis" => options.open = Open::Item(Held::Analysis(Made::Answer)),
        "extraction" => options.open = Open::Item(Held::Analysis(Made::Extraction)),
        "bound" => options.open = Open::Item(Held::Analysis(Made::Bound)),
        "gone-origin" => options.open = Open::Item(Held::Analysis(Made::Gone)),
        "unread-origin" => options.open = Open::Item(Held::Analysis(Made::Unreadable)),
        "untold" => options.open = Open::Item(Held::Ingest(Ingest::Untold)),
        "queued" => options.open = Open::Item(Held::Ingest(Ingest::Queued)),
        "processing" => options.open = Open::Item(Held::Ingest(Ingest::Processing)),
        "committing" => options.open = Open::Item(Held::Ingest(Ingest::Committing)),
        "attempt-2" => options.open = Open::Item(Held::Ingest(Ingest::Again)),
        "worked" => options.open = Open::Item(Held::Ingest(Ingest::Worked)),
        "failed-ingest" => options.open = Open::Item(Held::Ingest(Ingest::Failed)),
        "cancelled" => options.open = Open::Item(Held::Ingest(Ingest::Cancelled)),
        "completed" => options.open = Open::Item(Held::Ingest(Ingest::Completed)),
        "retried-same" => options.open = Open::Item(Held::Ingest(Ingest::RetriedSame)),
        "retried-other" => options.open = Open::Item(Held::Ingest(Ingest::RetriedOther)),
        "retried-new" => options.open = Open::Item(Held::Ingest(Ingest::RetriedNew)),
        "lost-stages" => options.open = Open::Item(Held::Ingest(Ingest::Lost)),
        "unkept" => options.open = Open::Item(Held::Ingest(Ingest::Unkept)),
        "half-kept" => options.open = Open::Item(Held::Ingest(Ingest::HalfKept)),
        "half-kept-failed" => options.open = Open::Item(Held::Ingest(Ingest::HalfKeptFailed)),
        "signals" => options.open = Open::Signals(Relay::Busy),
        "signals-over" => options.open = Open::Signals(Relay::Over),
        "signals-retried" => options.open = Open::Signals(Relay::Retried),
        "signals-cancelled" => options.open = Open::Signals(Relay::Cancelled),
        "signals-connecting" => options.open = Open::Signals(Relay::Unread),
        "signals-quiet" => options.open = Open::Signals(Relay::Quiet),
        "signals-lost" => options.open = Open::Signals(Relay::Lost),
        "signals-ended" => options.open = Open::Signals(Relay::Ended),
        "signals-many" => options.open = Open::Signals(Relay::Many),
        "events" => options.open = Open::Events(Relay::Busy),
        "no-events" => options.open = Open::Events(Relay::Quiet),
        "cut-off" => options.open = Open::CutOff,
        "chats" => options.open = Open::Chats,
        "all-chats" => options.open = Open::AllChats,
        "found-chats" => options.open = Open::SomeChats(Finding::Some),
        "no-chat-found" => options.open = Open::SomeChats(Finding::Nothing),
        "chats-within" => options.open = Open::SomeChats(Finding::Within),
        "no-chats" => (options.open, options.stock) = (Open::AllChats, Stock::Empty),
        "not-updating" => options.open = Open::Away,
        "unsent" => options.open = Open::Unsent,
        "gone" => options.open = Open::Gone,
        "refused-session" => options.open = Open::Barred,
        "kept" => options.open = Open::Kept,
        "long" => options.talk = Talk::Long,
        "working" => options.talk = Talk::Working,
        "failing" => options.talk = Talk::Failing,
        "asking" => options.talk = Talk::Asking,
        "eight-calls" => options.talk = Talk::Waiting(8),
        "passed" => (options.talk, options.open) = (Talk::Waiting(3), Open::Passed),
        "chosen" => (options.talk, options.open) = (Talk::Asking, Open::Chosen),
        "checking" => (options.talk, options.open) = (Talk::Asking, Open::Checking),
        "doubted" => (options.talk, options.open) = (Talk::Asking, Open::Doubted),
        "asking-side" => (options.talk, options.open) = (Talk::Asking, Open::Side),
        "agents" => options.talk = Talk::Agents,
        "eight-agents" => options.talk = Talk::EightAgents,
        "eight-agents-long" => {
            (options.talk, options.open) = (Talk::EightAgents, Open::Agent(Shown::Failed));
        }
        "eight-agents-summer" => {
            (options.talk, options.open) = (Talk::EightAgents, Open::Agent(Shown::Summer));
        }
        "eight-agents-winter" => {
            (options.talk, options.open) = (Talk::EightAgents, Open::Agent(Shown::Winter));
        }
        "agent-ended" => (options.talk, options.open) = (Talk::Agents, Open::Agent(Shown::Ended)),
        "agent-unread" => (options.talk, options.open) = (Talk::Agents, Open::Agent(Shown::Unread)),
        "agent-lost" => (options.talk, options.open) = (Talk::Agents, Open::Agent(Shown::Lost)),
        "agent-nobody" => (options.talk, options.open) = (Talk::Agents, Open::Agent(Shown::Nobody)),
        "no-answer" => options.talk = Talk::Unanswered,
        "strange" => options.talk = Talk::Strange,
        "reaching" => options.talk = Talk::Reaching,
        "huge" => options.talk = Talk::Huge,
        "empty" => (options.stock, options.talk) = (Stock::Empty, Talk::Empty),
        "loading" => (options.stock, options.talk) = (Stock::Silent, Talk::Silent),
        "failed" => (options.stock, options.talk) = (Stock::Broken, Talk::Broken),
        _ => return Err(format!("no screen '{screen}'")),
    }
    Ok(options)
}

fn window(themes: &Themes) -> native_egui::Options<'static> {
    native_egui::Options {
        title: "Mikoshi",
        size: (1280.0, 720.0),
        is_still: true,
        fonts: fonts(themes),
    }
}

/// The faces for every family stack the sets state, each resolved along its stack on a thread of its own, and
/// stated on the standard error.
fn fonts(themes: &Themes) -> native_catalog::Resolving {
    let mut folders: Vec<_> = native_http::folders::system_data("mikoshi")
        .into_iter()
        .map(|it| it.join("fonts"))
        .collect();
    folders.extend(native_http::folders::Folders::of("mikoshi").map(|it| it.data.join("fonts")));
    native_catalog::Resolving::start("mikoshi-preview", folders, themes.stacks())
}

/// The sets shipped, the system's, and the person's.
fn themes() -> Result<Themes, String> {
    Themes::read(client::folders()).map_err(|notice| notice.to_string())
}

fn measure() -> Result<Option<Measure>, String> {
    let measure = match env::var("BENCH").as_deref() {
        Ok("live") => Measure::Live,
        Ok("scroll") => Measure::Scroll,
        Ok("tree") => Measure::Tree,
        Ok("changes") => Measure::Changes,
        Ok("dialog") => Measure::Dialog,
        Ok("drawer") => Measure::Drawer,
        Ok("items") => Measure::Items,
        Ok("back") => Measure::Back,
        Ok("sizes") => Measure::Sizes,
        Ok("connect") => Measure::Connect,
        Ok(name) => return Err(format!("nothing to measure called '{name}'")),
        Err(_) => return Ok(None),
    };
    if !bench::CAN_MEASURE {
        return Err("this system has no clock that says what a program used".to_owned());
    }
    Ok(Some(measure))
}

fn number(name: &str) -> Result<Option<usize>, String> {
    let Ok(count) = env::var(name) else {
        return Ok(None);
    };
    let count = count.parse();
    count.map_or_else(
        |_| Err(format!("{name} is no number")),
        |count| Ok(Some(count)),
    )
}
