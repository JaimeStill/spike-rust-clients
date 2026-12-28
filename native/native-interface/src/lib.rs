//! What a window has for a person to use, as plain data: its controls, their order, what they mean to an accessibility
//! tool, and what a key means at each.
//!
//! # Purpose
//!
//! It is to a native window what HTML is to a page of the web: the document, and nothing of how it looks. A program declares
//! a [`Page`] anew for each frame, and what drives the window reads it. It stands in layer 1 (`docs/layers.md`), on the
//! standard library alone, so a page can be declared and read with no window: by a test, a tool, or another kind of host.
//!
//! - A [`Control`] is one thing to use: its name, its [`Kind`], the command that each way of using it sends, and whether it
//!   can be used now. [`Control::node`] is what a tool reads of it.
//! - A [`Page`] holds controls in the order that Tab, a reader and a tool all take, in regions that nest, with layers that
//!   lie over the rest. [`Many`] are the controls of a long list, asked for one by one.
//! - A [`Text`] is what a page says, shared and never copied, since a page is asked for several times in a frame. One that a
//!   person sees in parts and a tool hears whole is a [`Page::text`], as HTML's paragraph with a `span` around each part.
//! - [`route`] is the one place that decides what a key means. It sees a [`Press`], the [`Place`] the focus is in, and the
//!   page's [`Shortcut`]s, and gives at most one command.
//! - [`Selecting`] is a select's list while it is open, and what the keys mean there.
//! - [`aria`] holds what an accessibility tool reads, in WAI-ARIA's names: roles, states, and properties. A [`node_id`] is
//!   the name of a control as such a tool is given it.
//!
//! The idiom is the web's: HTML's controls and `inert`, WAI-ARIA's vocabulary, and the keys of its authoring practices. What
//! is added is that a command is data, declared with the control and not a function that is called, so that a key, a click,
//! a tool and a test all send the same.
//!
//! # Owns, derives, keeps
//!
//! It owns the words: what a control can be, what a key means at one, and how a page is put together. A page derives all that
//! it is asked from what was declared: the stops of Tab, what is covered, what a press sends. It keeps nothing: a page is
//! dropped with its frame. So where the focus is, whether a select's list is open, what was typed, and where anything was drawn
//! are somebody else's to know.
//!
//! # Queries, commands, events, reactors
//!
//! - **Commands** put a page together: [`Page::add`], [`Page::text`], [`Page::open`] and [`Page::close`], [`Page::add_many`],
//!   [`Page::layer`], [`Page::cover`], [`Page::generation`], [`Page::detour`], [`Page::hear`], [`Page::hear_last`],
//!   [`Page::scrolls`], and its public fields.
//! - **For what drives the window alone:** [`Page::used`] gives the page as a person uses it, with a stop at each region
//!   whose end no stop reaches. Which those are has one owner, who saw where all was drawn. That is another type, [`Used`],
//!   so what needs a person's order can say so, and a page as the program declares it stays so.
//! - **Queries** that anyone may have a use for, a test and a tool among them: [`Page::entries`] tells all that was declared,
//!   in order; [`Page::find`], [`Page::covers`], [`Page::layers`], [`Page::ids`] and [`Page::keys`] what there is;
//!   [`Page::stops`], [`Page::stop`], [`Page::place`], [`Page::next`] and [`Page::detour_from`] where Tab goes;
//!   [`Page::pressed`], [`Page::clicked`], [`Page::picked`] and [`Page::slid`] what a person's act sends, and [`Kind::acts_on`]
//!   whether a key acts at a control itself.
//! - **Queries** for what drives a window, which knows where the focus is and what was drawn: [`Page::resolve`],
//!   [`Page::reach`], [`Page::scroller_of`], [`Page::is_end_unreached`], [`Page::generations`],
//!   [`Page::which`], [`Page::is_same`], [`Page::has_regions_of`], [`Page::is_as_on`] and [`Page::named`].
//! - **Events and reactors:** none.
//!
//! # Lets through
//!
//! Nothing: it has no dependencies. A page's own type parameters name the program's: what a control is called, what a
//! command is, and what comes from outside. It hands them back, and looks into none but to compare names.
//!
//! # Limits
//!
//! - It names no rectangle, no color and no width of a window, and reads no clock. The one measure in it is
//!   [`aria::Bounds`], in logical pixels, for whoever tells a tool where a node was drawn. Nothing here sets one.
//! - A page holds five functions of the program's yet, which say what no control does by itself: [`Page::write`],
//!   [`Page::slide`], [`Page::files`], [`Page::on_focus`] and [`Page::fallback`]. They become data once one makes a mistake that data
//!   would prevent (decision 0015, step 6).
//! - That each [`Page::open`] has its [`Page::close`] isn't checked. A close too many ends nothing, and a region that is
//!   never closed holds all that follows.
//! - Names are compared, never checked: of two controls by one name the first is found, and the other is no stop. The
//!   contract refuses a page that has two.
//! - What a page is asked walks its entries, and a list is asked for the places of its controls: [`Page::named`] and the
//!   count of its stops go through every row of a list that Tab stops at each of.

pub mod aria;
mod control;
mod key;
mod kind;
mod many;
mod page;
mod route;
mod select;
mod slider;
mod text;

pub use control::{Branch, Control, Stop};
pub use key::{Key, Modifiers, Press};
pub use kind::{Kind, STEERS, steers};
pub use many::Many;
pub use page::{
    Entry, Fallback, Layer, OnFocus, Page, Slide, Take, Used, Which, Write, focus_node, node_id,
    option_id,
};
pub use route::{Place, Shortcut, route};
pub use select::{SelectOption, Selected, Selecting, Short, opens};
pub use slider::{Slider, Tells};
pub use text::Text;
