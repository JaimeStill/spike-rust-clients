//! What outlives the frames: the focus, what was drawn where, and what an accessibility tool knows.

use crate::access::content_id;
use crate::control::Told;
use crate::{Backend, Budget, Control, Event, Input, Page, Point, Rect, Ui, Wheel, node_id};
use accesskit::{Action, Node, NodeId, Role as Access};
use native_router::{Key, Place, Press, Role, route};
use std::collections::{HashMap, HashSet};
use std::hash::Hash;

/// A program in a window.
pub trait App {
    /// What names a control.
    type Id: Clone + PartialEq + Hash;
    /// What a person can ask for.
    type Command: Clone;

    /// Called as each frame starts, before anything a person did is looked at.
    fn begin(&mut self, _input: &Input, _backend: &mut dyn Backend) {}
    /// The controls there are now. It's asked for several times a frame, so it must be quick.
    fn page(&self) -> Page<'_, Self::Id, Self::Command>;
    /// Does what was asked for. Nothing else does anything.
    fn run(&mut self, command: Self::Command, backend: &mut dyn Backend);
    /// Shows itself.
    fn show(&mut self, ui: &mut Ui<'_, Self::Id>);

    /// Where the program wants the focus to go, once for each time it does.
    fn take_focus(&mut self) -> Option<Self::Id> {
        None
    }
    /// Told where the focus is, whenever it has moved.
    fn focus_is(&mut self, _id: &Self::Id) {}
}

/// Where a control was drawn, and what a click there does.
pub(crate) struct Drawn<I> {
    pub id: I,
    /// Where it is, and how much of that shows.
    pub rect: Rect,
    pub shown: Rect,
    /// The key that a click stands for, where it isn't the control's own click.
    pub key: Option<Key>,
    /// Whether it follows a drag that begins there, or on something in it.
    pub drags: bool,
}

/// What the pointer does to a control that is shown with [`Ui::place_drag`], while its button is down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drag {
    /// The button went down.
    Began {
        /// Where.
        at: Point,
        /// Whether Shift is held.
        shift: bool,
        /// How many times it did in a row here, up to 3.
        count: u32,
    },
    /// The pointer moved.
    Moved(Point),
    /// The button went up.
    Ended(Point),
}

/// What the pointer, or a finger, went down on.
struct Pressed<I> {
    id: I,
    key: Option<Key>,
    at: Point,
    is_finger: bool,
}

/// A drag that goes on.
struct Held<I> {
    id: I,
    from: Point,
    /// Whether it's more than a click on something in the control.
    has_strayed: bool,
}

/// How far a finger can stray in a tap, and the pointer in a click on what can be dragged. Beyond that a finger
/// scrolls, and the pointer drags.
const STRAY: (f32, f32) = (8.0, 4.0);
/// How long after a press, and how near to it, another is one more of the same.
const AGAIN: (f64, f32) = (0.3, 6.0);

/// What outlives the frames: the focus, and what has been drawn and told.
pub struct Toolkit<I> {
    pub(crate) focus: Option<I>,
    /// Where it stood among the stops, for when it's gone.
    place: usize,
    /// Whether the keyboard took it there, so that it's marked.
    pub(crate) is_marked: bool,
    /// Whether the last thing a person did was on the keyboard.
    is_by_keyboard: bool,
    /// Whether it has just gone somewhere that may be out of view.
    pub(crate) has_gone: bool,
    /// What was drawn last, the topmost last.
    pub(crate) drawn: Vec<Drawn<I>>,
    pressed: Option<Pressed<I>>,
    held: Option<Held<I>>,
    /// What the frame's drags did, to which control.
    pub(crate) drags: Vec<(I, Drag)>,
    /// When and where the pointer last went down, and how often in a row.
    last: Option<(f64, Point, u32)>,
    /// The lists that a press or a turn of the wheel at the pointer is for, or `None` where nothing is drawn.
    pub(crate) reached: Option<Vec<&'static str>>,
    pub(crate) pointer: Option<Point>,
    pub(crate) budget: Budget,
    /// The frame's number, and how often a tool had asked for everything by the last.
    pub(crate) frame: u64,
    listener: Option<u64>,
    pub(crate) told: HashMap<NodeId, Node>,
    /// What the frame's components told of themselves.
    pub(crate) nodes: Vec<(NodeId, Node)>,
    pub(crate) lists: HashSet<&'static str>,
    pub(crate) fields: HashSet<NodeId>,
    /// What an accessibility tool asked of nodes that aren't controls.
    pub(crate) asked: Vec<(Action, NodeId)>,
    /// What happened after something was typed, and waits until the field has it.
    later: Vec<Event>,
    /// Which of the frame's events the control with the focus got while it had it.
    pub(crate) own: usize,
    /// The page's controls in this frame, but for those in lists, without their commands.
    pub(crate) controls: Vec<(I, Control<()>)>,
}

impl<I> Default for Toolkit<I> {
    fn default() -> Self {
        Self {
            focus: None,
            place: 0,
            is_marked: false,
            is_by_keyboard: false,
            has_gone: false,
            drawn: Vec::new(),
            pressed: None,
            held: None,
            drags: Vec::new(),
            last: None,
            reached: None,
            pointer: None,
            budget: Budget::default(),
            frame: 0,
            listener: None,
            told: HashMap::new(),
            nodes: Vec::new(),
            lists: HashSet::new(),
            fields: HashSet::new(),
            asked: Vec::new(),
            later: Vec::new(),
            own: 0,
            controls: Vec::new(),
        }
    }
}

/// What came of an event.
enum Outcome<I, C> {
    Nothing,
    Command(C),
    /// The focus goes somewhere, taken by the keyboard or not.
    Focus(I, bool),
}

/// The node that all others are in.
pub const ROOT: NodeId = NodeId(0);

impl<I: Clone + PartialEq + Hash> Toolkit<I> {
    /// Where the focus is. It's nowhere only where there are no controls.
    pub fn focus(&self) -> Option<&I> {
        self.focus.as_ref()
    }

    /// Shows a frame of `app`: does what a person asked for, in order, and draws what came of it.
    ///
    /// A field takes what was typed while it's shown, so what comes after that and means something outside of
    /// it waits for the next frame, such as the Enter that sends the text.
    pub fn frame<A: App<Id = I>>(
        &mut self,
        app: &mut A,
        mut input: Input,
        backend: &mut dyn Backend,
    ) {
        input.events.splice(0..0, std::mem::take(&mut self.later));
        self.budget.start_frame();
        self.frame += 1;
        self.asked.clear();
        self.drags.clear();
        app.begin(&input, backend);
        self.keep_focus(app);
        self.own = 0;
        let mut is_typed = false;
        // Each event finds the program as the one before left it.
        for (index, event) in input.events.iter().enumerate() {
            if is_typed && ends_typing(event) {
                self.later = input.events.split_off(index);
                backend.wake();
                break;
            }
            let before = self.focus.clone();
            self.is_by_keyboard = match event {
                Event::Key(_) | Event::Tab { .. } | Event::Asked(..) => true,
                Event::Down { .. } => false,
                _ => self.is_by_keyboard,
            };
            if let Event::Key(press) = event {
                self.is_marked |= shows_focus(press);
            }
            let page = app.page();
            let is_for_field = matches!(event, Event::Text(_) | Event::Own(_));
            is_typed |= is_for_field && self.is_in_field(&page);
            let outcome = self.take(event, input.time, &page);
            drop(page);
            match outcome {
                Outcome::Nothing => continue,
                Outcome::Command(command) => app.run(command, backend),
                Outcome::Focus(id, by_keyboard) => {
                    app.focus_is(&id);
                    self.go(id, by_keyboard);
                }
            }
            self.keep_focus(app);
            if self.focus != before {
                self.own = index + 1;
            }
        }
        if !input.held && self.later.is_empty() {
            // It ended where we weren't told.
            self.let_go(None);
        }
        if input.wheel != Wheel::default()
            && let Some(at) = self.pointer
        {
            self.reached = self.hit(at).map(|hit| app.page().reach(&hit.id).1);
        }
        self.drawn.clear();
        self.controls = app.page().plain();
        let before = self.focus.clone();
        app.show(&mut Ui::new(self, &input, backend));
        self.has_gone = false;
        if self.focus != before
            && let Some(focus) = &self.focus
        {
            app.focus_is(focus);
        }
        self.tell(&app.page(), &input, backend);
    }

    fn is_in_field<C: Clone>(&self, page: &Page<'_, I, C>) -> bool {
        let control = self.focus.as_ref().and_then(|id| page.find(id));
        control.is_some_and(|control| is_text(&control.role))
    }

    pub(crate) fn go(&mut self, id: I, by_keyboard: bool) {
        self.focus = Some(id);
        self.is_marked = by_keyboard;
        self.has_gone = by_keyboard;
    }

    /// Goes where the program wants the focus, and from a control that is gone to the one that now stands
    /// where it did.
    fn keep_focus<A: App<Id = I>>(&mut self, app: &mut A) {
        if let Some(id) = app.take_focus() {
            self.focus = Some(id);
            self.is_marked = self.is_by_keyboard;
            self.has_gone = true;
        }
        let page = app.page();
        let place = self.focus.as_ref().and_then(|id| page.place(id));
        if let Some(place) = place {
            self.place = place;
            return;
        }
        let nearest = page.stop(self.place.min(page.stops().saturating_sub(1)));
        drop(page);
        if let Some(id) = &nearest {
            app.focus_is(id);
            self.has_gone = true;
        }
        self.focus = nearest;
    }

    fn take<C: Clone>(&mut self, event: &Event, now: f64, page: &Page<'_, I, C>) -> Outcome<I, C> {
        let found = match *event {
            Event::Key(press) => {
                let id = self.focus.clone();
                id.and_then(|id| press_at(page, &id, &press))
                    .map(Outcome::Command)
            }
            Event::Tab { back } => {
                let id = self.focus.as_ref();
                let next = id.and_then(|id| page.next(id, back));
                next.map(|id| Outcome::Focus(id, true))
            }
            Event::Moved(at) => {
                self.pointer = Some(at);
                if let Some(held) = &mut self.held {
                    held.has_strayed |= away(at, held.from) > STRAY.1;
                    if held.has_strayed {
                        self.pressed = None;
                        self.drags.push((held.id.clone(), Drag::Moved(at)));
                    }
                }
                let strays = |it: &Pressed<I>| it.is_finger && away(at, it.at) > STRAY.0;
                self.pressed = self.pressed.take().filter(|it| !strays(it));
                None
            }
            Event::Left => {
                self.pointer = None;
                None
            }
            Event::Down { at, touch, shift } => self.press(at, (touch, shift), now, page),
            Event::Up(at) => {
                self.pointer = Some(at);
                self.let_go(Some(at));
                let pressed = self.pressed.take().filter(|pressed| {
                    let hit = self.hit(at);
                    hit.is_some_and(|hit| hit.id == pressed.id && hit.key == pressed.key)
                });
                pressed
                    .and_then(|Pressed { id, key, .. }| match key {
                        Some(key) => press_at(page, &id, &Press::from(key)),
                        None => click(page.find(&id)?),
                    })
                    .map(Outcome::Command)
            }
            Event::Asked(action, node) => self.ask(action, node, page),
            // The field takes them when it's shown.
            Event::Text(_) | Event::Own(_) => None,
        };
        found.unwrap_or(Outcome::Nothing)
    }

    /// Decides all that a press is for: what is drawn on top there, and of what that is in, the control that
    /// follows a drag and the lists that scroll. What is drawn beneath and isn't around it gets nothing.
    fn press<C: Clone>(
        &mut self,
        at: Point,
        (is_finger, shift): (bool, bool),
        now: f64,
        page: &Page<'_, I, C>,
    ) -> Option<Outcome<I, C>> {
        self.pointer = Some(at);
        let count = match self.last {
            Some((then, before, count)) if now - then <= AGAIN.0 && away(at, before) <= AGAIN.1 => {
                count % 3 + 1
            }
            _ => 1,
        };
        self.last = Some((now, at, count));
        let hit = self.hit(at).map(|hit| (hit.id.clone(), hit.key));
        let reach = hit.as_ref().map(|(id, _)| page.reach(id));
        let (around, lists) = reach.unzip();
        self.reached = lists;
        let (id, key) = hit?;
        let mut drawn = self.drawn.iter().rev().filter(|it| it.drags && !is_finger);
        let around = around.unwrap_or_default();
        let drags = drawn.find(|it| it.shown.contains(at) && around.contains(&it.id));
        // With Shift, and the second time in a row, it's a drag's alone.
        let is_click = drags.is_none() || !shift && count == 1;
        self.held = drags.map(|it| Held {
            id: it.id.clone(),
            from: at,
            has_strayed: !is_click || it.id == id,
        });
        if let Some(held) = &self.held {
            let began = Drag::Began { at, shift, count };
            self.drags.push((held.id.clone(), began));
        }
        self.pressed = is_click.then(|| Pressed {
            id: id.clone(),
            key,
            at,
            is_finger,
        });
        let takes_focus = page.find(&id).is_some_and(|it| it.takes_focus());
        takes_focus.then(|| Outcome::Focus(id, false))
    }

    /// Ends a drag, at a place or where it was last.
    fn let_go(&mut self, at: Option<Point>) {
        if let Some(held) = self.held.take() {
            let at = at.or(self.pointer).filter(|_| held.has_strayed);
            let ended = Drag::Ended(at.unwrap_or(held.from));
            self.drags.push((held.id, ended));
        }
    }

    fn ask<C: Clone>(
        &mut self,
        action: Action,
        node: NodeId,
        page: &Page<'_, I, C>,
    ) -> Option<Outcome<I, C>> {
        let key = match action {
            Action::Expand => Some(Key::Right),
            Action::Collapse => Some(Key::Left),
            _ => None,
        };
        let id = page.named(node);
        match (action, id) {
            (Action::Focus, Some(id)) => Some(Outcome::Focus(id, true)),
            (Action::Click, Some(id)) => click(page.find(&id)?).map(Outcome::Command),
            (_, Some(id)) if key.is_some() => {
                press_at(page, &id, &Press::from(key?)).map(Outcome::Command)
            }
            _ => {
                self.asked.push((action, node));
                None
            }
        }
    }

    /// What is drawn at a place, on top.
    fn hit(&self, at: Point) -> Option<&Drawn<I>> {
        let mut drawn = self.drawn.iter().rev();
        drawn.find(|it| it.shown.contains(at))
    }

    /// Whether an accessibility tool is listening, and whether it knows nothing yet.
    pub(crate) fn listener(&self, input: &Input) -> Option<bool> {
        input.listener.map(|_| input.listener != self.listener)
    }

    /// Tells an accessibility tool of every control, drawn or not, and of what the components told.
    fn tell<C: Clone>(&mut self, page: &Page<'_, I, C>, input: &Input, backend: &mut dyn Backend) {
        let is_new = self.listener(input);
        self.listener = input.listener;
        let mut nodes = std::mem::take(&mut self.nodes);
        let lists = std::mem::take(&mut self.lists);
        let fields = std::mem::take(&mut self.fields);
        let Some(is_new) = is_new else {
            return;
        };
        if is_new {
            self.told.clear();
        }
        let mut open = vec![(ROOT, Node::new(Access::Window), Vec::new())];
        let mut add = |id, node| {
            if self.told.get(&id) != Some(&node) {
                self.told.insert(id, node.clone());
                nodes.push((id, node));
            }
        };
        let mut focus = None;
        for told in page.told() {
            let Some((_, _, around)) = open.last_mut() else {
                break;
            };
            match told {
                Told::Open(id, control) => {
                    around.push(node_id(id));
                    open.push((node_id(id), node_of(&self.drawn, id, control), Vec::new()));
                }
                Told::One(id, control) => {
                    around.push(node_id(id));
                    // The backend tells of a field itself, with the text in it.
                    if !fields.contains(&node_id(id)) {
                        add(node_id(id), node_of(&self.drawn, id, control));
                    }
                }
                Told::List(list, many) => {
                    if lists.contains(list) {
                        around.push(content_id(list));
                    } else if self
                        .focus
                        .as_ref()
                        .is_some_and(|id| many.index(id).is_some())
                    {
                        // It isn't there to be read.
                        focus = Some(ROOT);
                    }
                }
                Told::Close => {
                    if open.len() > 1
                        && let Some((id, mut node, children)) = open.pop()
                    {
                        node.set_children(children);
                        add(id, node);
                    }
                }
            }
        }
        while let Some((id, mut node, children)) = open.pop() {
            node.set_children(children);
            add(id, node);
        }
        let focus = focus.or(self.focus.as_ref().map(node_id)).unwrap_or(ROOT);
        backend.tell(nodes, focus);
    }
}

fn away(at: Point, from: Point) -> f32 {
    (at.x - from.x).hypot(at.y - from.y)
}

/// What a press means to the control with the focus, then to the regions around it, then to the page.
fn press_at<I, C>(page: &Page<'_, I, C>, id: &I, press: &Press) -> Option<C>
where
    I: Clone + PartialEq + Hash,
    C: Clone,
{
    let control = page.find(id)?;
    let is_text = is_text(&control.role);
    let mut place = Place {
        role: control.role,
        leave: None,
        hears_shortcuts: false,
    };
    let first = Press {
        repeated: false,
        ..*press
    };
    if route(&first, &place, &[]).is_some() {
        // A key that is the control's own means nothing else, also while it's held or can't be used.
        return route(press, &place, &[]).filter(|_| control.refused.is_none());
    }
    if !press.composed
        && !(is_text && is_for_text(press))
        && let Some(command) = page.heard(id, press)
    {
        return Some(command);
    }
    place.leave.clone_from(&page.leave);
    place.hears_shortcuts = true;
    route(press, &place, &page.shortcuts)
}

pub(crate) fn is_text<C>(role: &Role<C>) -> bool {
    matches!(role, Role::Field { .. } | Role::Area { .. })
}

/// Whether a person who presses this uses the keyboard to get about, and has to see where the focus is. Escape and
/// what types a letter or is held with another key are for wherever it is.
fn shows_focus(press: &Press) -> bool {
    let modifiers = press.modifiers;
    let is_held = modifiers.control || modifiers.alt || modifiers.meta;
    !is_held && !matches!(press.key, Key::Char(_) | Key::Escape)
}

/// Whether an event can mean something outside of the field that has the focus.
fn ends_typing(event: &Event) -> bool {
    match event {
        Event::Key(press) => {
            let (modifiers, key) = (press.modifiers, press.key);
            let is_held = modifiers.control || modifiers.alt || modifiers.meta;
            is_held || matches!(key, Key::Enter | Key::Escape)
        }
        Event::Tab { .. } | Event::Down { .. } | Event::Asked(..) => true,
        _ => false,
    }
}

/// Whether a field uses a press itself.
fn is_for_text(press: &Press) -> bool {
    press.key != Key::Escape
}

fn click<C: Clone>(control: Control<C>) -> Option<C> {
    let is_usable = control.refused.is_none();
    control.role.click().filter(|_| is_usable).cloned()
}

fn node_of<I: PartialEq, C>(drawn: &[Drawn<I>], id: &I, control: &Control<C>) -> Node {
    let mut node = control.node();
    let mut own = drawn.iter().filter(|it| it.key.is_none());
    if let Some(own) = own.find(|it| it.id == *id) {
        node.set_bounds(own.rect.into());
    }
    node
}
