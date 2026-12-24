//! The controls there are, declared once: the order of Tab, what a key or a click sends, and what an
//! accessibility tool reads all come from here, and none of it from what is drawn.

use crate::Files;
use native_controls::aria::NodeId;
use native_controls::{Control, Key, Kind, Place, Press, Shortcut, Stop, route};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

/// Many controls in a [`List`](crate::List), each asked for only when it's needed.
pub trait Many<I, C> {
    /// How many there are.
    fn count(&self) -> usize;
    /// The name of one, by its place.
    fn id(&self, index: usize) -> I;
    /// Its place, if it's one of them.
    fn index(&self, id: &I) -> Option<usize>;
    /// What it is.
    fn control(&self, index: usize) -> Control<C>;
    /// Changes whenever one of them may have.
    fn version(&self) -> u64;
    /// The only one where Tab stops, or `None` where it stops at each.
    fn stop(&self) -> Option<usize>;
    /// Whether one is there to be read and not used, such as a line of text between buttons: Tab passes it by, and the
    /// focus can't go there. Only a list where Tab stops at each has such.
    fn is_passed(&self, _: usize) -> bool {
        false
    }
    /// Whether they are the rows of a tree, in order, each with its [`Branch`](crate::Branch): a tool is then told each row's
    /// children in a group inside it, as WAI-ARIA's tree view has them, so that it reads a row's set from there.
    fn nests(&self) -> bool {
        false
    }
}

/// The places of those in a list that Tab stops at, where it stops at more than one.
fn stops_of<I, C>(many: &dyn Many<I, C>) -> impl DoubleEndedIterator<Item = usize> {
    (0..many.count()).filter(|index| !many.is_passed(*index))
}

/// Why what is added can't be reached now, where something covers it.
type Cover = Option<Rc<str>>;

enum Item<'a, I, C> {
    /// Begins a region: a control that others are in, with the keys heard in all of it.
    Open(I, Control<C>, Vec<(Press, C)>),
    Close,
    One(I, Control<C>),
    /// The controls in a list, by the list's name.
    Many(&'static str, Box<dyn Many<I, C> + 'a>),
    /// The region is shown in the list that has this name.
    Scrolls(&'static str),
}

/// Everything a window has for a person to use, in order.
pub struct Page<'a, I, C> {
    items: Vec<(Cover, Item<'a, I, C>)>,
    cover: Cover,
    /// Where Tab goes from a control, where that isn't the next one.
    pub(crate) detours: Vec<(I, I)>,
    /// Keys heard wherever the focus is, but where they are letters.
    keys: Vec<(Press, C)>,
    /// Keys heard in a region where nothing else hears them.
    last: Vec<(I, Press, C)>,
    /// Letters that mean a command.
    pub shortcuts: Vec<Shortcut<C>>,
    /// What Escape does.
    pub leave: Option<C>,
    /// What the system's own ways to go back do, wherever the focus is, a field too: see
    /// [`Event::Travel`](crate::Event::Travel).
    pub back: Option<C>,
    /// What those that go forward do.
    pub forward: Option<C>,
    /// The command that says what is now in a field, whenever a person has changed that.
    pub write: Option<Write<I, C>>,
    /// The command that takes files from outside, dropped or picked. Without it nothing in the window takes them.
    pub files: Option<Take<I, C>>,
    /// What the window is called, which a tool reads as the name of its frame.
    pub title: String,
    /// The command a control sends as the focus lands on it, however it got there, such as a tree's row that
    /// becomes the current one (selection follows focus): once for each landing, a layer's re-opening included, though
    /// that lands on the same name.
    pub on_focus: Option<fn(&I) -> Option<C>>,
    /// Where the focus goes from a control once it is gone or covered, in order: the first of them that can have it,
    /// or the first control in it where one is a region. It is asked of the control that has the focus, in each
    /// frame that has it, so that it may name what stood around it then.
    pub fallback: Option<Fallback<I>>,
    /// The layers that are open over the rest, the outermost first: see [`Page::layer`].
    pub(crate) layers: Vec<(I, u64, Option<I>)>,
    /// The lists whose regions are stops by [`Page::stop_at`].
    stopped_at: Vec<&'static str>,
    /// Regions whose controls are new ones whenever their generation changes: see [`Page::generation`].
    pub(crate) generations: Vec<(I, u64)>,
}

/// Makes the command for the text that is in a field now, or none where the field isn't one.
pub type Write<I, C> = fn(&I, String) -> Option<C>;

/// Makes the command for files from outside, or none where they mean nothing now. Beside them is what they are on, as the
/// pointer would be: the regions around the place, with the control there, none where something covers it, or `None`
/// where the system tells no place, or there is none, as for what was picked.
pub type Take<I, C> = fn(&Files, Option<&[I]>) -> Option<C>;

/// Where the focus goes from a control once it is gone or covered: see [`Page::fallback`].
pub type Fallback<I> = fn(&I) -> Vec<I>;

impl<I, C> Default for Page<'_, I, C> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            cover: None,
            detours: Vec::new(),
            keys: Vec::new(),
            last: Vec::new(),
            shortcuts: Vec::new(),
            leave: None,
            back: None,
            forward: None,
            write: None,
            files: None,
            title: String::new(),
            on_focus: None,
            fallback: None,
            layers: Vec::new(),
            stopped_at: Vec::new(),
            generations: Vec::new(),
        }
    }
}

/// A region, or a control, with the list that shows it.
type Shown<'p, I> = (&'p I, Option<&'static str>);

/// What stands where in the accessibility tree.
pub(crate) enum Entry<'p, I, C> {
    Open(&'p I, &'p Control<C>),
    Close,
    One(&'p I, &'p Control<C>),
    List(&'static str, &'p (dyn Many<I, C> + 'p)),
}

impl<'a, I: Clone + PartialEq + Hash, C: Clone> Page<'a, I, C> {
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

    /// Adds a key that is heard wherever the focus is, but where it's a letter.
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
    /// Tab can't reach its end, the region is a stop, as a browser's scroller is, and what shows it marks it as any other
    /// ([`Ui::is_marked`](crate::Ui::is_marked)). It isn't needed for a list whose rows are controls.
    ///
    /// Whether a stop reaches the end is told by where each was placed in the last frame, so every stop in the region has
    /// to be placed in each frame, by [`Ui::place`](crate::Ui::place), whether or not it shows then.
    pub fn scrolls(&mut self, list: &'static str) {
        self.push(Item::Scrolls(list));
    }

    /// Makes stops of the regions that these lists show: the toolkit's own doing, by [`Self::unreached`].
    pub(crate) fn stop_at(&mut self, lists: &[&'static str]) {
        for list in lists {
            let Some(region) = self.region_of(list) else {
                continue;
            };
            if let (_, Item::Open(_, control, _)) = &mut self.items[region]
                && control.stop != Stop::Tab
            {
                control.stop = Stop::Tab;
                self.stopped_at.push(list);
            }
        }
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

    /// Of the lists that have more than they show, each with how low a stop has to end for a person who goes there to
    /// see the list's end, those whose end no stop reaches. `drawn` is each control that was drawn, with its bottom.
    pub(crate) fn unreached<'d>(
        &self,
        ends: &[(&'static str, f32)],
        drawn: impl Iterator<Item = (&'d I, f32)> + Clone,
    ) -> Vec<&'static str>
    where
        I: 'd,
    {
        let is_unreached = |(list, least): &&(&'static str, f32)| {
            let Some(region) = self.region_of(list) else {
                return false;
            };
            let Item::Open(_, control, _) = &self.items[region].1 else {
                return false;
            };
            if control.stop == Stop::Tab && !self.stopped_at.contains(list) {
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
                Item::Many(own, many) if own == list => Some(many.is_passed(many.count() - 1)),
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
            !drawn
                .clone()
                .any(|(id, bottom)| bottom >= *least && is_stop(id))
        };
        let unreached = ends.iter().filter(is_unreached);
        unreached.map(|(list, _)| *list).collect()
    }

    /// The innermost list that shows a region around a control, itself included.
    pub(crate) fn scroller_of(&self, id: &I) -> Option<&'static str> {
        let (around, _) = self.shown_around(id);
        around.iter().rev().find_map(|(_, list)| *list)
    }

    /// Whether one of these lists shows this region itself, or its rows as the region's own, and so has its scroll bar at
    /// the region's right. A region around that one has none.
    #[cfg(any(test, feature = "contract"))]
    pub(crate) fn is_shown_by(&self, id: &I, lists: &[&'static str]) -> bool {
        let mut open = Vec::new();
        self.items.iter().any(|(_, item)| match item {
            Item::Open(region, ..) => {
                open.push(region);
                false
            }
            Item::Close => {
                open.pop();
                false
            }
            Item::Scrolls(list) | Item::Many(list, _) => {
                lists.contains(list) && open.last() == Some(&id)
            }
            Item::One(..) => false,
        })
    }

    /// Adds a control.
    pub fn add(&mut self, id: I, control: Control<C>) {
        self.push(Item::One(id, control));
    }

    /// Begins a region, which is a control itself. Each of `keys` is heard while the focus is in it, after
    /// the control that has it.
    pub fn open(&mut self, id: I, control: Control<C>, keys: Vec<(Press, C)>) {
        self.push(Item::Open(id, control, keys));
    }

    /// Ends the region that began last.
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
        self.layers.push((id, key, first));
    }

    /// Says that the controls of a region are new ones whenever `generation` changes, as what an outlet shows is
    /// new after a navigation: the focus on a control in it is gone then, even where a control of the same name
    /// stands there.
    pub fn generation(&mut self, region: I, generation: u64) {
        self.generations.push((region, generation));
    }

    /// The keys of the regions around a control.
    pub(crate) fn keys_of(&self, id: &I) -> Vec<(I, u64)> {
        if self.generations.is_empty() {
            return Vec::new();
        }
        let (around, _) = self.reach(id);
        let keyed = self
            .generations
            .iter()
            .filter(|(region, _)| around.contains(region));
        keyed.cloned().collect()
    }

    /// Whether the regions that had these keys still have them.
    pub(crate) fn has_keys(&self, keys: &[(I, u64)]) -> bool {
        keys.iter().all(|kept| self.generations.contains(kept))
    }

    /// Where the focus can go for `id`: there, where it can have it, or else the first control in it that can,
    /// where it's a region.
    pub(crate) fn resolve(&self, id: &I) -> Option<I> {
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
            Item::Close | Item::Scrolls(_) => None,
        }
    }

    /// Takes Tab from one control to another that isn't the next.
    pub fn detour(&mut self, from: I, to: I) {
        self.detours.push((from, to));
    }

    /// What stands where in the accessibility tree, in order.
    pub(crate) fn entries(&self) -> impl Iterator<Item = Entry<'_, I, C>> {
        self.items.iter().filter_map(|(_, item)| {
            Some(match item {
                Item::Open(id, control, _) => Entry::Open(id, control),
                Item::Close => Entry::Close,
                Item::One(id, control) => Entry::One(id, control),
                Item::Many(list, many) => Entry::List(list, &**many),
                Item::Scrolls(_) => return None,
            })
        })
    }

    /// Every control and region, the rows of its lists among them, in the order they were declared in, each with how many
    /// regions it is in.
    #[cfg(feature = "contract")]
    pub fn ids(&self) -> Vec<(usize, I)> {
        let mut deep = 0;
        let mut ids = Vec::new();
        for entry in self.entries() {
            match entry {
                Entry::Open(id, _) => {
                    ids.push((deep, id.clone()));
                    deep += 1;
                }
                Entry::Close => deep -= 1,
                Entry::One(id, _) => ids.push((deep, id.clone())),
                Entry::List(_, many) => {
                    ids.extend((0..many.count()).map(|index| (deep, many.id(index))));
                }
            }
        }
        ids
    }

    /// Every key that is heard around controls.
    #[cfg(feature = "contract")]
    pub(crate) fn around(&self) -> impl Iterator<Item = &Press> {
        let regions = self.items.iter().filter_map(|(_, item)| match item {
            Item::Open(_, _, keys) => Some(keys),
            _ => None,
        });
        let all = regions.flatten().chain(&self.keys);
        all.map(|(known, _)| known)
    }

    fn singles(&self) -> impl Iterator<Item = (&I, &Control<C>, &Cover)> {
        self.items.iter().filter_map(|(cover, item)| match item {
            Item::Open(id, control, _) | Item::One(id, control) => Some((id, control, cover)),
            _ => None,
        })
    }

    /// The controls that aren't in a list, without their commands, as they are but for what covers them, and whether
    /// something does.
    pub(crate) fn plain(&self) -> Vec<(I, Control<()>, bool)> {
        let all = self.singles();
        all.map(|(id, control, cover)| (id.clone(), control.plain(), cover.is_some()))
            .collect()
    }

    fn lists(&self) -> impl Iterator<Item = (&dyn Many<I, C>, &Cover)> {
        self.items.iter().filter_map(|(cover, item)| match item {
            Item::Many(_, many) => Some((&**many, cover)),
            _ => None,
        })
    }

    /// The lists that are covered, and can't scroll.
    pub(crate) fn covered_lists(&self) -> Vec<&'static str> {
        let covered = self.items.iter().filter(|(cover, _)| cover.is_some());
        let lists = covered.filter_map(|(_, item)| match item {
            Item::Many(list, _) | Item::Scrolls(list) => Some(*list),
            _ => None,
        });
        lists.collect()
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
    pub(crate) fn covers(&self, id: &I) -> bool {
        let is_it = |item: &Item<'_, I, C>| match item {
            Item::Open(own, ..) | Item::One(own, _) => own == id,
            Item::Many(_, many) => many.index(id).is_some(),
            _ => false,
        };
        let found = self.items.iter().find(|(_, item)| is_it(item));
        found.is_some_and(|(cover, _)| cover.is_some())
    }

    /// The control an accessibility tool names.
    pub(crate) fn named(&self, node: NodeId) -> Option<I> {
        // The options of a choice or a select name that, which has the focus for each of them.
        let single = self.singles().find(|(id, control, _)| {
            let options = match &control.kind {
                Kind::Choice { options, .. } => options.len(),
                Kind::Select { options, .. } => options.len(),
                _ => 0,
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
    pub(crate) fn picked(&self, node: NodeId) -> Option<C> {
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
            Item::Close | Item::Scrolls(_) => 0,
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
                    Item::Close | Item::Scrolls(_) => None,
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
        let detour = self.detours.iter().find(|(own, _)| !back && own == from);
        if let Some((_, to)) = detour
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

    /// The regions around a control, itself included, and the lists that it's in or that are in it.
    /// The lists are told from the innermost out.
    pub(crate) fn reach(&self, id: &I) -> (Vec<I>, Vec<&'static str>) {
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
                Item::One(one, _) if one == id => {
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
                Item::One(..) => {}
            }
        }
        (around, lists)
    }

    /// What a press means where this control has the focus: to the control, then to the regions around it, then to the page,
    /// and last to what [`Self::hear_last`] said.
    pub(crate) fn pressed(&self, id: &I, press: &Press) -> Option<C> {
        let control = self.find(id)?;
        let is_text = control.kind.takes_text();
        if is_own(&control.kind, press) {
            // A key that is the control's own means nothing else, also while it's held or can't be used.
            return own(control.kind, press).filter(|_| control.refused.is_none());
        }
        // A field uses all but Escape itself.
        if !press.composed
            && (!is_text || press.key == Key::Escape)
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

    /// What the text means that a person has left in a field.
    pub(crate) fn written(&self, id: &I, text: String) -> Option<C> {
        self.write.and_then(|write| write(id, text))
    }

    /// What a click on a control means, where it can be used.
    pub(crate) fn clicked(&self, id: &I) -> Option<C> {
        let control = self.find(id)?;
        let is_usable = control.refused.is_none();
        control.kind.click().filter(|_| is_usable).cloned()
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
        let mut around: Vec<&[(Press, C)]> = vec![&self.keys];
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
                Item::Scrolls(_) => false,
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
        let mut around = around.into_iter().rev();
        let found = around.find_map(|keys| keys.iter().find(is_it));
        found.map(|(_, command)| command.clone())
    }
}

/// Whether a key is one that a control of this kind acts on, which then means nothing else: also while it is held down, or
/// the control can't be used.
pub(crate) fn is_own<C: Clone>(kind: &Kind<C>, press: &Press) -> bool {
    let first = Press {
        repeated: false,
        ..*press
    };
    own(kind.clone(), &first).is_some()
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
pub(crate) fn option_id(id: &impl Hash, index: usize) -> NodeId {
    node_id(&("option", node_id(id).0, index))
}

/// The accessibility node that stands for a name.
pub fn node_id(id: &(impl Hash + ?Sized)) -> NodeId {
    let mut hasher = DefaultHasher::new();
    id.hash(&mut hasher);
    NodeId(hasher.finish())
}
