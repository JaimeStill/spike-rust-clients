//! The controls there are, declared once: the order of Tab, what a key or a click sends, and what an
//! accessibility tool reads all come from here, and none of it from what is drawn.

use crate::aria::{NodeId, Role};
use crate::many::stops_of;
use crate::{Control, Key, Kind, Many, Place, Press, Shortcut, Stop, Text, route, steers};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Deref;
use std::rc::Rc;

/// Why what is added can't be reached now, where something covers it.
type Cover = Option<Rc<str>>;

enum Item<'a, I, C> {
    /// Begins a region: a control that others are in, with the keys heard in all of it.
    Open(I, Control<C>, Vec<(Press, C)>),
    Close,
    One(I, Control<C>),
    /// A part of the text before it: see [`Page::text`].
    Part(I, Control<C>),
    /// The controls in a list, by the list's name.
    Many(&'static str, Box<dyn Many<I, C> + 'a>),
    /// The region is shown in the list that has this name.
    Scrolls(&'static str),
}

/// Everything a window has for a person to use, in order.
///
/// `I` names a control, `C` is a command, and `F` is what comes to a program from outside, files that are dropped on it. All
/// three are the program's own: a page hands them back, and never looks into one.
pub struct Page<'a, I, C, F> {
    items: Vec<(Cover, Item<'a, I, C>)>,
    cover: Cover,
    /// Where Tab goes from a control, where that isn't the next one.
    detours: Vec<(I, I)>,
    /// Keys heard wherever the focus is, but where they are letters.
    keys: Vec<(Press, C)>,
    /// Keys heard in a region where nothing else hears them.
    last: Vec<(I, Press, C)>,
    /// Letters that mean a command. While letters [steer](Self::steers), none of these may be H, J, K or L without Shift.
    pub shortcuts: Vec<Shortcut<C>>,
    /// Whether H, J, K and L stand for the arrows wherever [a control's kind](Kind::steered) lets them, under a layer too. A
    /// program that has this has a setting for it, since who speaks to their machine may press letters without meaning to (WCAG
    /// 2.1.4).
    pub steers: bool,
    /// What Escape does.
    pub leave: Option<C>,
    /// What the system's own ways to go back do, wherever the focus is, a field too: Alt
    /// with an arrow, or a mouse's button made for that.
    pub back: Option<C>,
    /// What those that go forward do.
    pub forward: Option<C>,
    /// The command that says what is now in a field, whenever a person has changed that.
    pub write: Option<Write<I, C>>,
    /// The command for a slider that a person moved, with its new value. A page that has a slider which can be used, and no
    /// command for it here, is a mistake in the program, for which [`Self::used`] ends a debug build, or [`Self::slid`] for one in a list's row.
    pub slide: Option<Slide<I, C>>,
    /// The command that takes files from outside, dropped or picked. Without it nothing in the window takes them.
    pub files: Option<Take<I, C, F>>,
    /// What the window is called, which a tool reads as the name of its frame.
    pub title: String,
    /// The command a control sends as the focus lands on it, however it got there, such as a tree's row that
    /// becomes the current one (selection follows focus): once for each landing, a layer's re-opening included, though
    /// that lands on the same name. Beside it is what the focus fell from, where nobody moved it: a control that is gone, or
    /// covered.
    pub on_focus: Option<OnFocus<I, C>>,
    /// Where the focus goes from a control once it is gone or covered, in order: the first of them that can have it,
    /// or the first control in it where one is a region. It is asked of the control that has the focus, in each
    /// frame that has it, so that it may name what stood around it then.
    pub fallback: Option<Fallback<I>>,
    /// Groups of controls that take each other's place: see [`Page::alternate`].
    alternates: Vec<Vec<I>>,
    /// The layers that are open over the rest, the outermost first: see [`Page::layer`].
    layers: Vec<Layer<I>>,
    /// Regions that give the focus back as they go: see [`Page::give_back`].
    givers: Vec<I>,
    /// Regions whose controls are new ones whenever their generation changes: see [`Page::generation`].
    generations: Vec<(I, u64)>,
}

/// What a debug build ends with.
const NO_SLIDE: &str =
    "a slider that can be used sends nothing: `Page::slide` has no command for it";

const NOT_FREE: &str = "a letter that stands for an arrow is a shortcut too: see `Page::steers`";

/// A [`Page`] as a person uses it: what is declared, and a stop at each region that scrolls and whose end no other stop
/// reaches. [`Page::used`] makes one, and nothing changes it after. What a page is asked of the order of Tab tells a person's
/// order here, and the declared one on the page itself.
pub struct Used<'a, I, C, F>(Page<'a, I, C, F>);

impl<'a, I, C, F> Deref for Used<'a, I, C, F> {
    type Target = Page<'a, I, C, F>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// Which control of its name one is, for what outlives a page to tell it from another: [`Page::which`] says it, and
/// [`Page::is_same`] asks for it. The default is any of that name.
#[derive(Clone, Debug, PartialEq)]
pub struct Which<I> {
    /// The generation of each region around it that has one.
    regions: Vec<(I, u64)>,
    /// What a press on it [means](Control::meaning).
    meaning: Option<u64>,
}

impl<I> Default for Which<I> {
    fn default() -> Self {
        Self {
            regions: Vec::new(),
            meaning: None,
        }
    }
}

/// What the program does as the focus lands on a control, or falls there from one that is gone: [`Page::on_focus`].
pub type OnFocus<I, C> = fn(&I, Option<&I>) -> Option<C>;

/// Makes the command for the text that is in a field now, or none where the field isn't one.
pub type Write<I, C> = fn(&I, String) -> Option<C>;

/// Makes the command for the value that a slider was moved to, or none where the control isn't one.
pub type Slide<I, C> = fn(&I, f64) -> Option<C>;

/// Makes the command for files from outside, or none where they mean nothing now. Beside them is what they are on, as the
/// pointer would be: the regions around the place, with the control there, none where something covers it, or `None`
/// where the system tells no place, or there is none, as for what was picked.
pub type Take<I, C, F> = fn(&F, Option<&[I]>) -> Option<C>;

/// Where the focus goes from a control once it is gone or covered: see [`Page::fallback`].
pub type Fallback<I> = fn(&I) -> Vec<I>;

impl<I, C, F> Default for Page<'_, I, C, F> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            cover: None,
            detours: Vec::new(),
            keys: Vec::new(),
            last: Vec::new(),
            shortcuts: Vec::new(),
            steers: false,
            leave: None,
            back: None,
            forward: None,
            write: None,
            slide: None,
            files: None,
            title: String::new(),
            on_focus: None,
            fallback: None,
            alternates: Vec::new(),
            layers: Vec::new(),
            givers: Vec::new(),
            generations: Vec::new(),
        }
    }
}

/// A region, or a control, with the list that shows it.
type Shown<'p, I> = (&'p I, Option<&'static str>);

/// A layer that is open over the rest: see [`Page::layer`].
#[derive(Clone, Debug, PartialEq)]
pub struct Layer<I> {
    /// Its region.
    pub id: I,
    /// Which layer it is. With another key it is another, by the same name too.
    pub key: u64,
    /// The control that has the focus as it opens.
    pub first: Option<I>,
}

/// One thing that a page declares, as [`Page::entries`] tells them in order.
pub enum Entry<'p, I, C> {
    /// A region begins, a control that others are in.
    Open(&'p I, &'p Control<C>),
    /// The region that began last ends.
    Close,
    /// A control.
    One(&'p I, &'p Control<C>),
    /// A part of the text before it, which has a name to be laid out by and is told with that: see [`Page::text`].
    Part(&'p I, &'p Control<C>),
    /// The controls in the list that has this name.
    List(&'static str, &'p (dyn Many<I, C> + 'p)),
    /// The region that is open is shown in the list that has this name.
    Scrolls(&'static str),
}

impl<'a, I: Clone + PartialEq + Hash, C: Clone, F> Page<'a, I, C, F> {
    /// Says that something covers all that is added from here on, and why it can't be used then, or with `None`
    /// that nothing does. A list is covered with a region around it. What is covered is drawn as before. Tab passes it
    /// by, and no press, click, key, or wheel reaches it, nor what an accessibility tool asks for. A tool is told it is
    /// hidden, as HTML's `inert` hides what is beneath a modal dialog, so what covers it has to be a dialog, which says
    /// that it's modal.
    pub fn cover(&mut self, reason: Option<String>) {
        self.cover = reason.map(Rc::from);
    }

    fn push(&mut self, item: Item<'a, I, C>) {
        self.items.push((self.cover.clone(), item));
    }

    /// Adds a key that is heard wherever the focus is, but where it's a letter. One held with Control, but for a letter, and
    /// Alt with Home are heard before a field that has the focus, which they type nothing in: the field never gets them.
    pub fn hear(&mut self, press: Press, command: C) {
        if self.cover.is_none() {
            self.keys.push((press, command));
        }
    }

    /// Adds a key that is heard in a region where nothing else hears it, not even what Escape does on the page.
    pub fn hear_last(&mut self, region: I, press: Press, command: C) {
        if self.cover.is_none() {
            self.last.push((region, press, command));
        }
    }

    /// Says that the list with this name shows the open region, so that the wheel over a control in it is that
    /// list's, and so are the keys that scroll, where nothing else hears them. While the list has more than it shows and
    /// Tab can't reach its end, the region is a stop, as a browser's scroller is, and what shows it marks it as any other.
    /// It isn't needed for a list whose rows are controls.
    ///
    /// Whether a stop reaches the end is told by where each was placed in the last frame, so what shows the region
    /// has to say in each frame where every stop in it is, whether or not it shows then.
    pub fn scrolls(&mut self, list: &'static str) {
        self.push(Item::Scrolls(list));
    }

    /// The page as a person uses it, with a stop at each of the regions that these lists show, those whose [end no stop
    /// reaches](Self::is_end_unreached). It is for the one place in what drives a window that finds those lists, by where the last
    /// frame was drawn, and hands every other the page that comes of it. Nobody else calls it: a program says
    /// [`Self::scrolls`], and a component is shown a page and makes none.
    #[must_use]
    pub fn used(mut self, unreached: &[&str]) -> Used<'a, I, C, F> {
        for list in unreached {
            let region = self.region_of(list);
            if let Some((_, Item::Open(_, control, _))) = region.map(|it| &mut self.items[it]) {
                control.stop = Stop::Tab;
            }
        }
        debug_assert!(self.sliders_answer(), "{NO_SLIDE}");
        debug_assert!(self.letters_are_free(), "{NOT_FREE}");
        Used(self)
    }

    /// Whether no letter that stands for an arrow is a shortcut too, which would be heard on some controls and not on others.
    fn letters_are_free(&self) -> bool {
        let mut letters = self.shortcuts.iter().map(|it| it.character);
        !self.steers || !letters.any(|it| it.is_lowercase() && steers(Key::Char(it)).is_some())
    }

    /// Whether each slider that can be used sends something. Those in a list's rows aren't asked, since that would
    /// make all rows: [`Self::slid`] finds one as it is moved.
    fn sliders_answer(&self) -> bool {
        let mut all = self.singles();
        all.all(|(id, control, _)| match &control.kind {
            Kind::Slider(slider) if control.refused.is_none() => {
                let slide = self.slide;
                slide.is_some_and(|slide| slide(id, slider.within(slider.now)).is_some())
            }
            _ => true,
        })
    }

    /// Adds a group of controls that take each other's place, as a Send and its Stop do, or what starts something and the controls
    /// that then come there. For a moment after a frame has shown that one has, a press on any of its group does nothing: it is
    /// likely for the one before. So it is where one comes to [mean](Control::meaning) something else, as Pause that becomes Play
    /// where a sound ends. What [stops](Control::is_stop) what it started by itself needs no group for that. Nor is the second press of a double click on one of them for another of its group. One group is nothing
    /// to the next. One that isn't on the page is named all the same, and so is one that was there until now.
    pub fn alternate(&mut self, group: impl IntoIterator<Item = I>) {
        self.alternates.push(group.into_iter().collect());
    }

    /// Each group that was [added](Self::alternate).
    pub fn alternates(&self) -> &[Vec<I>] {
        &self.alternates
    }

    /// Whether a control is in a group of [`Self::alternate`].
    pub fn takes_turns(&self, id: &I) -> bool {
        self.alternates.iter().any(|group| group.contains(id))
    }

    /// Whether two controls are in one group of [`Self::alternate`].
    pub fn take_turns(&self, one: &I, other: &I) -> bool {
        let mut groups = self.alternates.iter();
        groups.any(|group| group.contains(one) && group.contains(other))
    }

    /// Where the region begins that a list shows: the last of them, where one that it shows is in another.
    fn region_of(&self, list: &str) -> Option<usize> {
        let mut open = Vec::new();
        let mut found = None;
        for (index, (_, item)) in self.items.iter().enumerate() {
            match item {
                Item::Open(..) => open.push(index),
                Item::Close => _ = open.pop(),
                Item::Scrolls(own) if *own == list => found = open.last().copied(),
                _ => {}
            }
        }
        found
    }

    /// Whether no stop reaches the end of what a list shows, so that Tab alone never brings a person there. `low` are the
    /// controls that were drawn so low that the list's end shows with them, which is for what drives the window to say.
    ///
    /// It is asked of the page as it was declared. On a [`Used`] one the answer is no for each region that has its stop by a yes
    /// before, so whoever keeps the answers takes the page by value, which a `Used` can't be handed for.
    pub fn is_end_unreached<'d>(&self, list: &str, mut low: impl Iterator<Item = &'d I>) -> bool
    where
        I: 'd,
    {
        let Some(region) = self.region_of(list) else {
            return false;
        };
        let Item::Open(_, control, _) = &self.items[region].1 else {
            return false;
        };
        if control.stop == Stop::Tab {
            // It is a stop of its own, and has its own keys.
            return false;
        }
        let mut depth = 1;
        let inside = self.items[region + 1..].iter().take_while(|(_, item)| {
            match item {
                Item::Open(..) => depth += 1,
                Item::Close => depth -= 1,
                _ => {}
            }
            depth > 0
        });
        let stops: Vec<_> = inside.filter(|item| self.stops_in(item) > 0).collect();
        // A list of controls places only those in view, so it is told by its last, whether or not that shows.
        let last = stops.iter().find_map(|(_, item)| match item {
            Item::Many(own, many) if *own == list => Some(many.is_passed(many.count() - 1)),
            _ => None,
        });
        if let Some(is_passed) = last {
            return is_passed;
        }
        let is_stop = |id: &I| {
            stops.iter().any(|(_, item)| match item {
                Item::Open(own, ..) | Item::One(own, _) => own == id,
                Item::Many(_, many) => many.index(id).is_some(),
                _ => false,
            })
        };
        !low.any(is_stop)
    }

    /// The innermost list that shows a region around a control, itself included: what the keys that scroll are for, where the
    /// focus is on it.
    pub fn scroller_of(&self, id: &I) -> Option<&'static str> {
        let (around, _) = self.shown_around(id);
        around.iter().rev().find_map(|(_, list)| *list)
    }

    /// Adds a control.
    pub fn add(&mut self, id: I, control: Control<C>) {
        self.push(Item::One(id, control));
    }

    /// Adds a text that a person sees in several parts, such as a warning in a color of its own over what it warns of, and
    /// that a tool is told as one, each part on a line of its own: as in HTML a paragraph with a `span` around each part. A
    /// part has a name to be laid out by, and is nothing on its own to a tool, to Tab, or to a click.
    pub fn text(&mut self, id: I, parts: impl IntoIterator<Item = (I, Text)>) {
        let parts: Vec<_> = parts.into_iter().collect();
        let whole = Control {
            texts: parts.iter().map(|(_, text)| text.clone()).collect(),
            ..Control::inert("", Role::Text)
        };
        self.add(id, whole);
        for (id, text) in parts {
            self.push(Item::Part(id, Control::inert(text, Role::Text)));
        }
    }

    /// Begins a region, which is a control itself. Each of `keys` is heard while the focus is in it, after
    /// the control that has it.
    pub fn open(&mut self, id: I, control: Control<C>, keys: Vec<(Press, C)>) {
        self.push(Item::Open(id, control, keys));
    }

    /// Ends the region that began last, or nothing where none is open.
    pub fn close(&mut self) {
        self.push(Item::Close);
    }

    /// Adds the controls of the list that has this name, which shows them.
    pub fn add_many(&mut self, list: &'static str, many: impl Many<I, C> + 'a) {
        self.push(Item::Many(list, Box::new(many)));
    }

    /// Says that a layer is open over the rest, over those declared before it, and the control it focuses as it
    /// opens. As HTML's modal dialog does, a layer that opens takes the focus there, and gives it back to what had it
    /// before as it closes, where the focus was inside it. `key` says which layer it is: one whose key changes is
    /// another that takes the first one's place, as a dialog that follows another, even where its `id` is the same.
    pub fn layer(&mut self, id: I, key: u64, first: Option<I>) {
        self.layers.push(Layer { id, key, first });
    }

    /// Says that a region gives the focus back as it goes, as a [layer](Self::layer) does, though it covers nothing: to what had it
    /// before it came in, wherever in the region it is by then. That is for what a person opens beside the rest and closes again.
    pub fn give_back(&mut self, region: I) {
        self.givers.push(region);
    }

    /// Which of the regions that [give the focus back](Self::give_back) a control is in.
    pub fn giver_of(&self, id: &I) -> Option<&I> {
        if self.givers.is_empty() {
            return None;
        }
        let (around, _) = self.reach(id);
        self.givers.iter().find(|region| around.contains(region))
    }

    /// Whether a region [gives the focus back](Self::give_back) still, or has gone.
    pub fn is_giver(&self, region: &I) -> bool {
        self.givers.contains(region)
    }

    /// The layers that are open over the rest, the outermost first.
    pub fn layers(&self) -> &[Layer<I>] {
        &self.layers
    }

    /// Says that the controls of a region are new ones whenever `generation` changes, as what an outlet shows is
    /// new after a navigation: the focus on a control in it is gone then, even where a control of the same name
    /// stands there, and neither a click that began on the one before nor what a tool asks of that is for this one. One
    /// control that comes to mean something else says so by its [meaning](Control::meaning), and keeps the focus. What else is
    /// asked of a press is at the top of `native-interaction`.
    pub fn generation(&mut self, region: I, generation: u64) {
        self.generations.push((region, generation));
    }

    /// The generation of each region that has one, for what keeps a page as it was shown, and asks [`Self::is_as_on`].
    pub fn generations(&self) -> &[(I, u64)] {
        &self.generations
    }

    /// Which control of its name this is.
    pub fn which(&self, id: &I) -> Which<I> {
        let mut regions = Vec::new();
        if !self.generations.is_empty() {
            let (around, _) = self.reach(id);
            let keyed = self.generations.iter();
            let keyed = keyed.filter(|(region, _)| around.contains(region));
            regions.extend(keyed.cloned());
        }
        Which {
            regions,
            meaning: self.meaning(id),
        }
    }

    /// Whether the control of this name is still that one.
    pub fn is_same(&self, id: &I, which: &Which<I>) -> bool {
        self.has_regions_of(which) && is_one_meaning(self.meaning(id), which.meaning)
    }

    /// Whether the regions around that one are still the ones they were, whatever a press on it means by now.
    pub fn has_regions_of(&self, which: &Which<I>) -> bool {
        let mut regions = which.regions.iter();
        regions.all(|kept| self.generations.contains(kept))
    }

    /// Whether the control of this name is one that stood on a page of these [generations](Self::generations), with this
    /// meaning.
    pub fn is_as_on(&self, id: &I, generations: &[(I, u64)], meaning: Option<u64>) -> bool {
        let now = self.which(id);
        let mut regions = now.regions.iter();
        regions.all(|it| generations.contains(it)) && is_one_meaning(now.meaning, meaning)
    }

    fn meaning(&self, id: &I) -> Option<u64> {
        if let Some((_, control, _)) = self.singles().find(|(own, ..)| *own == id) {
            return control.meaning;
        }
        let mut lists = self.lists();
        let row = lists.find_map(|(many, _)| Some(many.control(many.index(id)?)))?;
        row.meaning
    }

    /// Where the focus can go for `id`: there, where it can have it, or else the first control in it that can,
    /// where it's a region.
    pub fn resolve(&self, id: &I) -> Option<I> {
        if self.place(id).is_some() {
            return Some(id.clone());
        }
        let mut depth = None;
        for item in &self.items {
            match (&item.1, depth) {
                (Item::Open(own, ..), None) if own == id => depth = Some(0),
                (_, None) => {}
                (Item::Close, Some(0)) => return None,
                (Item::Close, Some(at)) => depth = Some(at - 1),
                (Item::Open(..), Some(at)) => {
                    if self.stops_in(item) > 0 {
                        return self.first_of(item);
                    }
                    depth = Some(at + 1);
                }
                (_, Some(_)) if self.stops_in(item) > 0 => return self.first_of(item),
                _ => {}
            }
        }
        None
    }

    fn first_of(&self, item: &(Cover, Item<'_, I, C>)) -> Option<I> {
        match &item.1 {
            Item::Open(id, ..) | Item::One(id, _) => Some(id.clone()),
            Item::Many(_, many) => {
                let first = many.stop().or_else(|| stops_of(&**many).next())?;
                Some(many.id(first))
            }
            Item::Close | Item::Scrolls(_) | Item::Part(..) => None,
        }
    }

    /// Takes Tab from one control to another that isn't the next.
    pub fn detour(&mut self, from: I, to: I) {
        self.detours.push((from, to));
    }

    /// Where Tab goes from a control, where that isn't the next one.
    pub fn detour_from(&self, id: &I) -> Option<&I> {
        let detour = self.detours.iter().find(|(from, _)| from == id);
        detour.map(|(_, to)| to)
    }

    /// All that it declares, in order, each with why it can't be reached now, where something covers it.
    pub fn entries(&self) -> impl Iterator<Item = (Entry<'_, I, C>, Option<&str>)> {
        self.items.iter().map(|(cover, item)| {
            let entry = match item {
                Item::Open(id, control, _) => Entry::Open(id, control),
                Item::Close => Entry::Close,
                Item::One(id, control) => Entry::One(id, control),
                Item::Part(id, control) => Entry::Part(id, control),
                Item::Many(list, many) => Entry::List(list, &**many),
                Item::Scrolls(list) => Entry::Scrolls(list),
            };
            (entry, cover.as_deref())
        })
    }

    /// Every control and region, the rows of its lists among them, but not the parts of a [text](Self::text), in the order
    /// they were declared in, each with how many regions it is in.
    pub fn ids(&self) -> Vec<(usize, I)> {
        let mut deep: usize = 0;
        let mut ids = Vec::new();
        for (entry, _) in self.entries() {
            match entry {
                Entry::Scrolls(_) | Entry::Part(..) => {}
                Entry::Open(id, _) => {
                    ids.push((deep, id.clone()));
                    deep += 1;
                }
                Entry::Close => deep = deep.saturating_sub(1),
                Entry::One(id, _) => ids.push((deep, id.clone())),
                Entry::List(_, many) => {
                    ids.extend((0..many.count()).map(|index| (deep, many.id(index))));
                }
            }
        }
        ids
    }

    /// Every key that is heard around controls, in a region or wherever the focus is.
    pub fn keys(&self) -> impl Iterator<Item = &Press> {
        let regions = self.items.iter().filter_map(|(_, item)| match item {
            Item::Open(_, _, keys) => Some(keys),
            _ => None,
        });
        let all = regions.flatten().chain(&self.keys);
        all.map(|(known, _)| known)
    }

    fn singles(&self) -> impl Iterator<Item = (&I, &Control<C>, &Cover)> {
        self.items.iter().filter_map(|(cover, item)| match item {
            Item::Open(id, control, _) | Item::One(id, control) | Item::Part(id, control) => {
                Some((id, control, cover))
            }
            _ => None,
        })
    }

    fn lists(&self) -> impl Iterator<Item = (&dyn Many<I, C>, &Cover)> {
        self.items.iter().filter_map(|(cover, item)| match item {
            Item::Many(_, many) => Some((&**many, cover)),
            _ => None,
        })
    }

    /// The control with this name, if there is one now. One that is covered is refused, and Tab doesn't stop there.
    pub fn find(&self, id: &I) -> Option<Control<C>> {
        let single = self.singles().find(|(own, ..)| *own == id);
        let single = single.map(|(_, control, cover)| (control.clone(), cover));
        let (control, cover) = single.or_else(|| {
            self.lists()
                .find_map(|(many, cover)| Some((many.control(many.index(id)?), cover)))
        })?;
        Some(match cover {
            Some(reason) => Control {
                refused: Some(reason.to_string()),
                stop: Stop::Never,
                ..control
            },
            None => control,
        })
    }

    /// Whether something covers a control.
    pub fn covers(&self, id: &I) -> bool {
        let is_it = |item: &Item<'_, I, C>| match item {
            Item::Open(own, ..) | Item::One(own, _) | Item::Part(own, _) => own == id,
            Item::Many(_, many) => many.index(id).is_some(),
            _ => false,
        };
        let found = self.items.iter().find(|(_, item)| is_it(item));
        found.is_some_and(|(cover, _)| cover.is_some())
    }

    /// The control whose node this is, or one of whose options, as an accessibility tool names what it acts on.
    pub fn named(&self, node: NodeId) -> Option<I> {
        // The options of a choice, a select or a menu name that, which has the focus for each of them.
        let single = self.singles().find(|(id, control, _)| {
            let options = match &control.kind {
                Kind::Choice { options, .. } => options.len(),
                kind => kind.opens().map_or(0, |(options, _)| options.len()),
            };
            node_id(*id) == node || (0..options).any(|index| option_id(id, index) == node)
        });
        single.map(|(id, ..)| id.clone()).or_else(|| {
            self.lists().find_map(|(many, _)| {
                let mut ids = (0..many.count()).map(|index| many.id(index));
                ids.find(|id| node_id(id) == node)
            })
        })
    }

    /// The command that an accessibility tool means by a click on one of a choice's options.
    pub fn picked(&self, node: NodeId) -> Option<C> {
        self.singles().find_map(|(id, control, cover)| {
            let Kind::Choice { options, .. } = &control.kind else {
                return None;
            };
            let is_usable = cover.is_none() && control.refused.is_none();
            let index = (0..options.len()).find(|index| option_id(id, *index) == node)?;
            control.kind.pick(index).filter(|_| is_usable).cloned()
        })
    }

    /// How many stops there are for Tab.
    pub fn stops(&self) -> usize {
        self.items.iter().map(|it| self.stops_in(it)).sum()
    }

    fn stops_in(&self, (cover, item): &(Cover, Item<'_, I, C>)) -> usize {
        if cover.is_some() {
            return 0;
        }
        match item {
            Item::Open(_, control, _) | Item::One(_, control) => {
                usize::from(control.stop == Stop::Tab)
            }
            Item::Close | Item::Scrolls(_) | Item::Part(..) => 0,
            Item::Many(_, many) => match many.stop() {
                Some(_) => many.count().min(1),
                None => stops_of(&**many).count(),
            },
        }
    }

    /// One of them, by its place.
    pub fn stop(&self, mut place: usize) -> Option<I> {
        for item in &self.items {
            let stops = self.stops_in(item);
            if place < stops {
                return match &item.1 {
                    Item::Open(id, ..) | Item::One(id, _) => Some(id.clone()),
                    Item::Many(_, many) => {
                        let own = many.stop().or_else(|| stops_of(&**many).nth(place))?;
                        Some(many.id(own))
                    }
                    Item::Close | Item::Scrolls(_) | Item::Part(..) => None,
                };
            }
            place -= stops;
        }
        None
    }

    /// Where a control that can have the focus stands among the stops. A row stands where its tree's one stop does,
    /// and what Tab passes by where the next one does.
    pub fn place(&self, id: &I) -> Option<usize> {
        let mut before = 0;
        for item in &self.items {
            let is_covered = item.0.is_some();
            match &item.1 {
                Item::Open(own, control, _) | Item::One(own, control) if own == id => {
                    return (control.stop != Stop::Never && !is_covered).then_some(before);
                }
                Item::Many(_, many) => {
                    if let Some(index) = many.index(id) {
                        let within = if many.stop().is_some() {
                            0
                        } else if many.is_passed(index) {
                            return None;
                        } else {
                            stops_of(&**many).take_while(|own| *own < index).count()
                        };
                        return (!is_covered).then_some(before + within);
                    }
                }
                _ => {}
            }
            before += self.stops_in(item);
        }
        None
    }

    /// Where Tab goes from a control.
    pub fn next(&self, from: &I, back: bool) -> Option<I> {
        if let Some(to) = self.detour_from(from).filter(|_| !back)
            && self.place(to).is_some()
        {
            return Some(to.clone());
        }
        let count = self.stops().max(1);
        let place = self.place(from)?;
        let is_passed = self.find(from)?.stop != Stop::Tab;
        let step = match (back, is_passed) {
            (true, _) => count - 1,
            (false, true) => 0,
            (false, false) => 1,
        };
        // Of what was added twice under one name only the first is a stop. The focus can't be on the second, and would
        // go from there to what follows the first, again and again.
        (0..count).find_map(|more| {
            let way = if back { count - more } else { more };
            let at = (place + step + way) % count;
            self.stop(at).filter(|id| self.place(id) == Some(at))
        })
    }

    /// The regions around a control, itself included, the outermost first, and the lists that it's in or that are in it: all
    /// that a press there may scroll.
    /// The lists are told from the innermost out.
    pub fn reach(&self, id: &I) -> (Vec<I>, Vec<&'static str>) {
        let (around, mut lists) = self.shown_around(id);
        lists.extend(around.iter().rev().filter_map(|(_, list)| *list));
        (
            around.into_iter().map(|(id, _)| id.clone()).collect(),
            lists,
        )
    }

    /// The regions around a control, itself included, each with the list that shows it, and the lists of controls that
    /// it's in or that are in it.
    fn shown_around(&self, id: &I) -> (Vec<Shown<'_, I>>, Vec<&'static str>) {
        let mut around: Vec<Shown<'_, I>> = Vec::new();
        let mut lists = Vec::new();
        // How deep the control itself is, where it's a region.
        let mut own = None;
        for (_, item) in &self.items {
            match item {
                Item::Open(region, ..) => {
                    around.push((region, None));
                    if region == id {
                        own = Some(around.len());
                    }
                }
                Item::Close if own == Some(around.len()) => break,
                Item::Close => _ = around.pop(),
                // The pointer rests on a part of a text too, and the wheel turns what shows that.
                Item::One(one, _) | Item::Part(one, _) if one == id => {
                    around.push((one, None));
                    break;
                }
                Item::Many(list, many) => {
                    let is_in = many.index(id).is_some();
                    if is_in || own.is_some() {
                        lists.push(*list);
                    }
                    if is_in {
                        break;
                    }
                }
                Item::Scrolls(list) => {
                    if let Some((_, shown_by)) = around.last_mut() {
                        *shown_by = Some(list);
                    }
                }
                Item::One(..) | Item::Part(..) => {}
            }
        }
        (around, lists)
    }

    /// What a press means where this control has the focus: to the control, then to the regions around it, then to the page,
    /// and last to what [`Self::hear_last`] said. A field keeps for itself all but Escape, what is held with Control
    /// and is no letter, such as Control with plus, and Alt with Home.
    pub fn pressed(&self, id: &I, press: &Press) -> Option<C> {
        let control = self.find(id)?;
        let is_text = control.kind.takes_text();
        if let Kind::Slider(slider) = &control.kind
            && let Some(value) = slider.after(press)
        {
            // At an end it goes nowhere, and the key means nothing else for that.
            return (value != slider.now).then(|| self.slid(id, value))?;
        }
        if control.kind.acts_on(press) {
            // A key that is the control's own means nothing else, also while it's held or can't be used.
            return own(control.kind, press).filter(|_| control.refused.is_none());
        }
        // A field uses all but Escape itself, and a sign that is held with the key of a command, which types nothing, and Alt
        // with Home, which leads home in a browser from a field too.
        let held = press.modifiers;
        let is_sign = matches!(press.key, Key::Char(it) if !it.is_alphabetic());
        let is_home =
            press.key == Key::Home && held.alt && !held.control && !held.meta && !held.shift;
        let is_command = is_sign && held.control && !held.alt || is_home;
        if !press.composed
            && (!is_text || press.key == Key::Escape || is_command)
            && let Some(command) = self.heard(id, press)
        {
            return Some(command);
        }
        let place = Place {
            kind: control.kind,
            leave: self.leave.clone(),
            hears_shortcuts: true,
        };
        let last = || self.heard_last(id, press).filter(|_| !press.composed);
        route(press, &place, &self.shortcuts).or_else(last)
    }

    /// The press that this one stands for on a control: an arrow for a letter that [steers](Self::steers) there, and any other
    /// as it is. What takes a person's keys asks it first, and goes on with what it gives, so that the letter is that arrow
    /// in all that comes of it.
    #[must_use]
    pub fn steered(&self, id: &I, press: Press) -> Press {
        match self.find(id) {
            Some(control) if self.steers => control.kind.steered(press),
            _ => press,
        }
    }

    /// What a click on a control means, where it can be used.
    pub fn clicked(&self, id: &I) -> Option<C> {
        let control = self.find(id)?;
        let is_usable = control.refused.is_none();
        control.kind.click().filter(|_| is_usable).cloned()
    }

    /// What a slider sends that is moved to this value, or as near as its ends let it, where it can be used.
    pub fn slid(&self, id: &I, value: f64) -> Option<C> {
        let control = self.find(id).filter(|it| it.refused.is_none())?;
        let Kind::Slider(slider) = control.kind else {
            return None;
        };
        let command = (self.slide).and_then(|slide| slide(id, slider.within(value)));
        debug_assert!(command.is_some(), "{NO_SLIDE}");
        command
    }

    /// What a press that nothing else hears means to a region that a control is, or is in.
    fn heard_last(&self, id: &I, press: &Press) -> Option<C> {
        let is_it = |known: &Press| {
            (known.key, known.modifiers) == (press.key, press.modifiers) && !press.repeated
        };
        let (_, _, command) = self.last.iter().find(|(region, known, _)| {
            is_it(known) && (region == id || self.reach(id).0.contains(region))
        })?;
        Some(command.clone())
    }

    /// What a press means to the regions around a control, from the innermost out.
    fn heard(&self, id: &I, press: &Press) -> Option<C> {
        let mut around: Vec<&[(Press, C)]> = Vec::new();
        for (_, item) in &self.items {
            let is_here = match item {
                Item::Open(own, _, keys) => {
                    around.push(keys);
                    own == id
                }
                Item::Close => {
                    around.pop();
                    false
                }
                Item::One(own, _) => own == id,
                Item::Many(_, many) => many.index(id).is_some(),
                Item::Scrolls(_) | Item::Part(..) => false,
            };
            if is_here {
                break;
            }
        }
        let is_it = |(known, _): &&(Press, C)| {
            (known.key, known.modifiers) == (press.key, press.modifiers)
                // `repeated` in a declared key says that holding it goes on.
                && (known.repeated || !press.repeated)
        };
        // The page's own keys are around every region, and no close ends them.
        let mut around = around.into_iter().rev().chain([self.keys.as_slice()]);
        let found = around.find_map(|keys| keys.iter().find(is_it));
        found.map(|(_, command)| command.clone())
    }
}

/// Whether a press means what it meant before. While there is nothing to press for, that is no other.
fn is_one_meaning(now: Option<u64>, before: Option<u64>) -> bool {
    now.zip(before).is_none_or(|(now, before)| now == before)
}

impl<C: Clone> Kind<C> {
    /// Whether a key is one that a control of this kind acts on, which then means nothing else: also while it is held down,
    /// or the control can't be used.
    pub fn acts_on(&self, press: &Press) -> bool {
        let first = Press {
            repeated: false,
            ..*press
        };
        if let Self::Slider(slider) = self {
            return slider.after(press).is_some();
        }
        own(self.clone(), &first).is_some()
    }
}

/// What a press means to a control of this kind alone.
fn own<C: Clone>(kind: Kind<C>, press: &Press) -> Option<C> {
    let place = Place {
        kind,
        leave: None,
        hears_shortcuts: false,
    };
    route(press, &place, &[])
}

/// The accessibility node a tool is told has the focus when the control of this name has it: a choice's
/// chosen option, as a radio group's focus is on its checked radio (WAI-ARIA APG), so that a tool reads the group's
/// value with its name; otherwise its own.
pub fn focus_node<C>(id: &impl Hash, control: Option<&Control<C>>) -> NodeId {
    match control.map(|control| &control.kind) {
        Some(Kind::Choice {
            chosen: Some(index),
            ..
        }) => option_id(id, *index),
        _ => node_id(id),
    }
}

/// The accessibility node of one of a choice's options.
pub fn option_id(id: &impl Hash, index: usize) -> NodeId {
    node_id(&("option", node_id(id).0, index))
}

/// The accessibility node that stands for a name.
pub fn node_id(id: &(impl Hash + ?Sized)) -> NodeId {
    let mut hasher = DefaultHasher::new();
    id.hash(&mut hasher);
    NodeId(hasher.finish())
}
