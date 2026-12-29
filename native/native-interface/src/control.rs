//! A control declared as plain data: its name, its kind and the commands it sends, whether it can be used, and what
//! an accessibility tool reads of it.

use crate::aria::{Action, Node, Range, Role};
use crate::{Kind, SelectOption, Text};

/// A control as it is now.
#[derive(Clone, Debug, PartialEq)]
pub struct Control<C> {
    /// Its name, for an accessibility tool, and for its text where it has no other.
    pub name: Text,
    /// The texts that it is made of, where it is a text of [several parts](crate::Page::text), which are told instead of its
    /// name.
    ///
    /// Only the page sets them. The field is open since a control is written as `Control { .., ..Control::inert(..) }`, which
    /// Rust refuses for a type with a closed one.
    pub texts: Vec<Text>,
    /// What it is, and the command each way of using it sends.
    pub kind: Kind<C>,
    /// Why it can't be used now, which a tool is told as its being disabled. Of a field that is why nothing can be typed
    /// in it; that what Enter does there can't be done now is for that command to say, and for its button.
    pub refused: Option<String>,
    /// What can take the focus there.
    pub stop: Stop,
    /// Its WAI-ARIA role, where `kind` doesn't say it.
    pub role: Option<Role>,
    /// Its place, where it's a row of a tree.
    pub branch: Option<Branch>,
    /// What more a tool reads of it, after its name and after why it can't be used: a live region's detail,
    /// which may change without its being told again.
    pub about: Option<String>,
    /// Whether what is in it was refused, which `about` says why: `aria-invalid`.
    pub is_invalid: bool,
    /// Whether it leads to the page that shows, among those that lead to others: `aria-current="page"`.
    pub is_current: bool,
    /// Whether it is a button that stays pressed, until it is pressed again or another is, and is so now: `aria-pressed`. None is no
    /// such button. Its name stays the same.
    pub is_pressed: Option<bool>,
    /// Whether a press on it starts what goes on outside the app, or by itself, as a download. The second press of a double click
    /// on it is then for nothing, also where what the first started is over by then, and it stands there as it did. What a press
    /// does at once says no, as a check box, a step, a page or a row does: there each click counts. A key has no double click.
    pub starts: bool,
    /// Whether it stops what the same control [started](Self::starts). The second press of a double click that started it
    /// is no wish to stop it, nor is one that stopped it a wish to start it again. And for a
    /// moment after a frame has shown that a control became a stop, or was one and [means](Self::meaning) something else now, a
    /// press on it does nothing, by a key either. Not for a row of a list, of which that isn't seen: the contract refuses it.
    pub is_stop: bool,
    /// Whether what a press on it asks for acts for the person and can't be taken back, as an approval. Then a press does nothing
    /// until it has stood where it is for as long as it takes to see it: one that comes sooner was for what stood there before.
    /// A box that the person turned stands on: they saw it turn, and may turn it back at once.
    pub is_final: bool,
    /// What a person means by a press on it, as a number, where the same name may come to mean something else by itself, as a
    /// stop that becomes its start. With another number it is another control, and a press that was meant for the one before
    /// isn't for this one. It is `None` where that can't be, and while there is nothing to press for. What else is asked of a
    /// press is at the top of `native-interaction`.
    pub meaning: Option<u64>,
    /// Whether it is told to an accessibility tool and drawn nowhere, as what is said of something that has just happened.
    /// Of all else that a tool is told, it is told where that stands, and the contract holds a page to it.
    pub is_only_told: bool,
}

/// What can take the focus to a control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// Tab, a click, and the program.
    Tab,
    /// The program alone, as to a heading where reading starts. Tab goes on from there.
    Program,
    /// Nothing.
    Never,
}

/// Where a row stands in its tree: WAI-ARIA's `aria-level`, `aria-posinset`, `aria-setsize`, `aria-expanded`, and
/// `aria-selected`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Branch {
    /// How deep it is, counted from 1.
    pub level: usize,
    /// Its place among its siblings, counted from 1.
    pub position: usize,
    /// How many siblings there are, itself included.
    pub siblings: usize,
    /// Whether it is open, where there is something to open.
    pub is_open: Option<bool>,
    /// Whether it is the chosen one.
    pub is_chosen: bool,
}

impl<C> Control<C> {
    /// A control where Tab stops.
    pub fn new(name: impl Into<Text>, kind: Kind<C>) -> Self {
        Self {
            name: name.into(),
            texts: Vec::new(),
            kind,
            refused: None,
            stop: Stop::Tab,
            role: None,
            branch: None,
            about: None,
            is_invalid: false,
            is_current: false,
            is_pressed: None,
            starts: false,
            is_stop: false,
            is_final: false,
            meaning: None,
            is_only_told: false,
        }
    }

    /// A button.
    pub fn button(name: impl Into<Text>, command: C) -> Self {
        Self::new(name, Kind::Button(command))
    }

    /// Something to read, or a region around others, which Tab passes by.
    pub fn inert(name: impl Into<Text>, role: Role) -> Self {
        Self {
            stop: Stop::Never,
            role: Some(role),
            ..Self::new(name, Kind::Inert)
        }
    }

    /// All that is said of it: its name, and what more there is to say.
    pub fn said(&self) -> String {
        let more = self.about.iter().map(String::as_str);
        let all: Vec<&str> = [&*self.name].into_iter().chain(more).collect();
        all.join(" \u{b7} ")
    }

    /// Whether a click gives it the focus.
    pub fn takes_focus(&self) -> bool {
        self.stop == Stop::Tab
    }

    /// Its WAI-ARIA role: the one it is given, or its kind's.
    pub fn aria_role(&self) -> Role {
        self.role.unwrap_or(match &self.kind {
            Kind::Inert => Role::Group,
            Kind::Button(_) | Kind::Menu { .. } => Role::Button,
            Kind::Link(_) => Role::Link,
            Kind::Check { .. } => Role::Checkbox,
            Kind::Field { .. } | Kind::Area { .. } | Kind::Lines => Role::Textbox,
            Kind::Choice { .. } => Role::RadioGroup,
            Kind::Select { .. } => Role::Combobox,
            Kind::Slider(_) => Role::Slider,
            Kind::Row { .. } => Role::TreeItem,
        })
    }

    /// What an accessibility tool is told of it.
    pub fn node(&self) -> Node {
        let role = self.aria_role();
        let mut node = Node::new(role);
        if !self.texts.is_empty() {
            node.texts.clone_from(&self.texts);
        } else if role == Role::Text {
            node.value = Some(self.name.clone());
        } else if !self.name.is_empty() {
            node.label = Some(self.name.clone());
        }
        node.multiline = self.kind.has_lines();
        node.checked = match self.kind {
            Kind::Check { checked, .. } => Some(checked),
            _ => self.is_pressed,
        };
        if let Kind::Choice { options, .. } = &self.kind {
            node.size = Some(options.len());
        }
        if let Kind::Select { chosen, options } = &self.kind {
            let chosen = chosen.and_then(|chosen| options.get(chosen));
            node.value = chosen.map(SelectOption::value).map(Text::from);
            // Whether its list is open is for what drives the window to say.
            node.expanded = Some(false);
            if self.refused.is_none() {
                node.actions.extend([Action::Click, Action::Expand]);
            }
        }
        if let Kind::Menu { .. } = &self.kind {
            node.opens_menu = true;
            node.expanded = Some(false);
            if self.refused.is_none() {
                node.actions.extend([Action::Click, Action::Expand]);
            }
        }
        if let Kind::Slider(slider) = &self.kind {
            node.value = Some(slider.said.as_str().into());
            node.range = Some(Range {
                now: slider.now,
                ends: slider.ends,
                step: slider.step,
                leap: slider.leap,
            });
            if self.refused.is_none() {
                node.actions.extend([Action::Increment, Action::Decrement]);
            }
        }
        node.modal = role == Role::Dialog;
        node.current = self.is_current;
        node.invalid = self.is_invalid;
        if self.stop != Stop::Never {
            node.actions.push(Action::Focus);
        }
        node.description = match (&self.refused, &self.about) {
            (Some(reason), Some(about)) => Some(format!("{reason} {about}")),
            (Some(said), None) | (None, Some(said)) => Some(said.clone()),
            (None, None) => None,
        };
        if self.refused.is_some() {
            node.disabled = true;
        } else if self.kind.click().is_some() {
            node.actions.push(Action::Click);
        }
        if let Some(branch) = self.branch {
            node.level = Some(branch.level);
            node.position = Some(branch.position);
            node.size = Some(branch.siblings);
            node.selected = Some(branch.is_chosen);
            if let Some(is_open) = branch.is_open {
                node.expanded = Some(is_open);
                node.actions.push(if is_open {
                    Action::Collapse
                } else {
                    Action::Expand
                });
            }
        }
        node
    }
}

impl<C: Clone> Control<C> {
    /// The same without its commands.
    pub fn plain(&self) -> Control<()> {
        Control {
            name: self.name.clone(),
            texts: self.texts.clone(),
            kind: self.kind.clone().map(|_| ()),
            refused: self.refused.clone(),
            stop: self.stop,
            role: self.role,
            branch: self.branch,
            about: self.about.clone(),
            is_invalid: self.is_invalid,
            is_current: self.is_current,
            is_pressed: self.is_pressed,
            starts: self.starts,
            is_stop: self.is_stop,
            is_final: self.is_final,
            meaning: self.meaning,
            is_only_told: self.is_only_told,
        }
    }
}
