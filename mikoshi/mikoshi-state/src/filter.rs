//! A list of conditions while a person edits it.

use mikoshi_domain::contexts::FILTER_FIELDS;
use mikoshi_domain::error::Error;
use mikoshi_domain::filter::{Arity, Condition, Field, FieldKind, Op, Value};
use mikoshi_domain::items::ROUTES;
use mikoshi_domain::search::{Conditions, REPEATED, SEARCH_FIELDS, repeated};
use mikoshi_domain::time::{LocalTime, Zone};

use crate::command::{FilterEdit, Refusal};

/// What the conditions are for, which decides the fields and how many there may be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// A query context, which needs at least one.
    Context,
    /// A search, which needs none, and takes one for each field and operator.
    Search,
}

impl Purpose {
    /// The fields a condition may be on.
    pub fn fields(self) -> &'static [Field] {
        match self {
            Self::Context => FILTER_FIELDS,
            Self::Search => SEARCH_FIELDS,
        }
    }

    fn least(self) -> usize {
        match self {
            Self::Context => 1,
            Self::Search => 0,
        }
    }
}

/// The conditions as a person has them so far.
#[derive(Debug, Clone, PartialEq)]
pub struct FilterDraft {
    purpose: Purpose,
    drafts: Vec<Draft>,
}

/// One condition as a person has it so far. Its field always takes its operator.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    field: &'static Field,
    op: Op,
    text: String,
    is_refused: bool,
    /// Whether the person has been at its value and gone on, so that what is wrong with it is said.
    was_left: bool,
}

impl Draft {
    /// The field it is on.
    pub fn field(&self) -> &'static Field {
        self.field
    }

    /// How it compares.
    pub fn op(&self) -> Op {
        self.op
    }

    /// What it compares with, as typed: a list's entries apart by commas, and a time as the person's own
    /// clock shows it.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether the service refused it, and it wasn't changed since.
    pub fn is_refused(&self) -> bool {
        self.is_refused
    }

    /// How its value is typed, and which values there are, where that can't be guessed.
    pub fn hint(&self) -> Option<String> {
        let is_typed = !matches!(self.field.kind, FieldKind::Word(_));
        let is_list = is_typed && self.op.arity() == Arity::List;
        let list = is_list.then(|| "One value or more, with commas between them.".to_owned());
        let routes = || format!("The routes are {}.", ROUTES.join(", "));
        let routes = (self.field.name == "route").then(routes);
        let said: Vec<String> = list.into_iter().chain(routes).collect();
        (!said.is_empty()).then(|| said.join(" "))
    }

    /// Whether its value is a time, typed in the person's zone.
    pub fn is_time(&self) -> bool {
        matches!(self.field.kind, FieldKind::Time) && self.op.arity() != Arity::None
    }

    /// Whether `word` is in its list.
    pub fn has(&self, word: &str) -> bool {
        self.words().any(|chosen| chosen == word)
    }

    fn words(&self) -> impl Iterator<Item = &str> {
        self.text.split(',').filter(|word| !word.is_empty())
    }

    fn new(field: &'static Field, op: Op, text: &str) -> Self {
        let mut draft = Self {
            field,
            op,
            text: text.to_owned(),
            is_refused: false,
            was_left: false,
        };
        draft.fit();
        draft
    }

    /// Goes on to another field. A word picked from a list says nothing about a field with other words.
    fn set_field(&mut self, field: &'static Field) {
        if matches!(self.field.kind, FieldKind::Word(_)) && field.name != self.field.name {
            self.text.clear();
        }
        self.field = field;
        if !field.ops.contains(&self.op) {
            self.op = field.ops.first().copied().unwrap_or(Op::Eq);
        }
        self.fit();
    }

    /// Keeps of the text what the field and operator can take.
    fn fit(&mut self) {
        match (self.field.kind, self.op.arity()) {
            (FieldKind::Word(words), Arity::One) if !words.contains(&self.text.as_str()) => {
                self.text = words.first().copied().unwrap_or_default().to_owned();
            }
            (FieldKind::Word(words), Arity::List) => {
                let kept: Vec<&str> = words
                    .iter()
                    .copied()
                    .filter(|word| self.has(word))
                    .collect();
                self.text = kept.join(",");
            }
            (FieldKind::Time, _) if self.text.parse::<LocalTime>().is_err() => self.text.clear(),
            _ => {}
        }
    }

    fn toggle(&mut self, word: &str) {
        let FieldKind::Word(words) = self.field.kind else {
            return;
        };
        let chosen = |known: &&str| self.has(known) != (*known == word);
        let chosen: Vec<&str> = words.iter().copied().filter(chosen).collect();
        self.text = chosen.join(",");
    }

    fn read(&self, zone: &Zone) -> Result<Condition, Error> {
        if self.op.arity() != Arity::None && self.words().all(|word| word.trim().is_empty()) {
            return Err(Error::Invalid(format!("{} needs a value", self.field.name)));
        }
        if self.op.arity() == Arity::None {
            return Condition::new(self.field, self.op, Vec::new());
        }
        match self.field.kind {
            FieldKind::Time => {
                let moment = self.text.parse::<LocalTime>()?.in_zone(zone)?;
                Condition::new(self.field, self.op, vec![Value::Time(moment)])
            }
            _ => Condition::parse(self.field, self.op, &self.text),
        }
    }
}

impl FilterDraft {
    /// A draft with as few conditions as `purpose` allows.
    pub fn new(purpose: Purpose) -> Self {
        let mut draft = Self {
            purpose,
            drafts: Vec::new(),
        };
        for _ in 0..purpose.least() {
            draft.add();
        }
        draft
    }

    /// A draft of a search's conditions, with those at `refused` marked.
    pub fn of(conditions: &Conditions, refused: &[usize], zone: &Zone) -> Self {
        let mut draft = Self::new(Purpose::Search);
        for condition in conditions.as_slice() {
            let known = |field: &&Field| field.name == condition.field();
            if let Some(field) = Purpose::Search.fields().iter().find(known) {
                let text = match condition.values() {
                    [Value::Time(moment)] => moment.local(zone).to_string(),
                    _ => condition.to_param().1,
                };
                draft.drafts.push(Draft::new(field, condition.op(), &text));
            }
        }
        draft.refuse(refused);
        draft
    }

    /// What the conditions are for.
    pub fn purpose(&self) -> Purpose {
        self.purpose
    }

    /// The conditions, in order.
    pub fn drafts(&self) -> &[Draft] {
        &self.drafts
    }

    /// Whether a condition can be removed, which the last one a query context needs can't.
    pub fn can_remove(&self) -> bool {
        self.drafts.len() > self.purpose.least()
    }

    /// What is wrong, by the condition's place. With nothing wrong, [`read`](Self::read) gives them.
    pub fn problems(&self, zone: &Zone) -> Vec<(usize, String)> {
        let repeats = self.repeats();
        let drafts = self.drafts.iter().enumerate();
        let problem = |(index, draft): (usize, &Draft)| {
            if repeats.contains(&index) {
                return Some((index, REPEATED.to_owned()));
            }
            let error = draft.read(zone).err()?;
            Some((index, error.to_string()))
        };
        drafts.filter_map(problem).collect()
    }

    /// The places of those that repeat another, whatever their values are so far.
    fn repeats(&self) -> Vec<usize> {
        match self.purpose {
            Purpose::Search => repeated(self.drafts.iter().map(|it| (it.field.name, it.op))),
            Purpose::Context => Vec::new(),
        }
    }

    /// What is wrong with the condition at `index`: that it repeats another at once, as in the web client, and what is
    /// wrong with its value once the person has been at that.
    pub fn problem(&self, index: usize, zone: &Zone) -> Option<String> {
        if self.repeats().contains(&index) {
            return Some(REPEATED.to_owned());
        }
        let draft = self.drafts.get(index).filter(|it| it.was_left)?;
        draft.read(zone).err().map(|error| error.to_string())
    }

    /// Notes that the person has been at a condition's value.
    pub(crate) fn leave(&mut self, index: usize) {
        if let Some(draft) = self.drafts.get_mut(index) {
            draft.was_left = true;
        }
    }

    /// The conditions, or why they can't be sent.
    pub fn read(&self, zone: &Zone) -> Result<Vec<Condition>, Error> {
        let read = self.drafts.iter().map(|draft| draft.read(zone));
        let read: Vec<Condition> = read.collect::<Result<_, _>>()?;
        if self.purpose == Purpose::Search {
            Conditions::new(read.clone())?;
        }
        Ok(read)
    }

    pub(crate) fn check(&self, edit: &FilterEdit) -> Result<(), Refusal> {
        let draft = |index: &usize| self.drafts.get(*index);
        let takes = |index: &usize, word: &String| {
            let kind = draft(index).map(|draft| draft.field.kind);
            matches!(kind, Some(FieldKind::Word(words)) if words.contains(&word.as_str()))
        };
        let is_there = match edit {
            FilterEdit::Add => true,
            // It is there, and is all the filter has.
            FilterEdit::Remove(index) if draft(index).is_some() && !self.can_remove() => {
                return Err(Refusal::OnlyCondition);
            }
            FilterEdit::Remove(index) => draft(index).is_some(),
            FilterEdit::Field(index, name) => draft(index).is_some() && self.field(name).is_some(),
            FilterEdit::Op(index, op) => draft(index).is_some_and(|it| it.field.ops.contains(op)),
            FilterEdit::Word(index, word) | FilterEdit::Toggle(index, word) => takes(index, word),
        };
        is_there.then_some(()).ok_or(Refusal::NotThere)
    }

    /// Makes an edit that [`check`](Self::check) let through.
    pub(crate) fn edit(&mut self, edit: FilterEdit) {
        match edit {
            FilterEdit::Add => self.add(),
            FilterEdit::Remove(index) => {
                self.drafts.remove(index);
            }
            FilterEdit::Field(index, name) => {
                if let Some(field) = self.field(&name) {
                    self.change(index, |draft| draft.set_field(field));
                }
            }
            FilterEdit::Op(index, op) => self.change(index, |draft| draft.op = op),
            FilterEdit::Word(index, word) => self.change(index, |draft| draft.text = word),
            FilterEdit::Toggle(index, word) => self.change(index, |draft| draft.toggle(&word)),
        }
    }

    /// Takes text as it is typed, which may be no value yet.
    pub(crate) fn write(&mut self, index: usize, text: String) {
        if let Some(draft) = self.drafts.get_mut(index) {
            draft.text = text;
            draft.is_refused = false;
        }
    }

    fn change(&mut self, index: usize, change: impl FnOnce(&mut Draft)) {
        if let Some(draft) = self.drafts.get_mut(index) {
            change(draft);
            draft.fit();
            draft.is_refused = false;
        }
    }

    fn field(&self, name: &str) -> Option<&'static Field> {
        self.purpose
            .fields()
            .iter()
            .find(|field| field.name == name)
    }

    pub(crate) fn refuse(&mut self, refused: &[usize]) {
        for (index, draft) in self.drafts.iter_mut().enumerate() {
            draft.is_refused = refused.contains(&index);
        }
    }

    fn add(&mut self) {
        if let Some(field) = self.purpose.fields().first() {
            let op = field.ops.first().copied().unwrap_or(Op::Eq);
            self.drafts.push(Draft::new(field, op, ""));
        }
    }
}
