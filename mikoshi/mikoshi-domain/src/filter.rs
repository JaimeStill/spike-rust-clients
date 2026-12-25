//! Conditions that narrow what a query context selects or what a search covers.
//!
//! The two take different fields, each a list of [`Field`]s, and one editor serves both. A
//! [`Condition`] always fits the field it was made for.

use std::fmt;
use std::hash::{Hash, Hasher};

use serde::ser::SerializeStruct;
use serde::{Deserialize, Serialize, Serializer};

use crate::error::Error;
use crate::time::Timestamp;

/// How a condition compares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Op {
    /// Equal.
    Eq,
    /// Not equal.
    Ne,
    /// Greater, or later.
    Gt,
    /// Greater or equal.
    Ge,
    /// Less, or earlier.
    Lt,
    /// Less or equal.
    Le,
    /// Matches a pattern, in which `%` stands for any text and `_` for any one character.
    Like,
    /// Equal to one of a list.
    In,
    /// Has no value.
    Null,
    /// Has a value.
    NotNull,
}

/// How many values an [`Op`] takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arity {
    /// None.
    None,
    /// Exactly one.
    One,
    /// One or more.
    List,
}

impl Op {
    /// Every operator, in the order an editor offers them.
    pub const ALL: [Self; 10] = [
        Self::Eq,
        Self::Ne,
        Self::Gt,
        Self::Ge,
        Self::Lt,
        Self::Le,
        Self::Like,
        Self::In,
        Self::Null,
        Self::NotNull,
    ];

    /// The service's word for it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Eq => "eq",
            Self::Ne => "ne",
            Self::Gt => "gt",
            Self::Ge => "ge",
            Self::Lt => "lt",
            Self::Le => "le",
            Self::Like => "like",
            Self::In => "in",
            Self::Null => "null",
            Self::NotNull => "notnull",
        }
    }

    /// How many values it takes.
    pub fn arity(self) -> Arity {
        match self {
            Self::Null | Self::NotNull => Arity::None,
            Self::In => Arity::List,
            _ => Arity::One,
        }
    }

    fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|op| op.as_str() == word)
    }
}

/// What kind of value a field holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    /// Any text.
    Text,
    /// One of a few words, all of which are listed.
    Word(&'static [&'static str]),
    /// A number.
    Number,
    /// A moment in time.
    Time,
}

/// A field a condition may name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Field {
    /// The service's name for it.
    pub name: &'static str,
    /// What it holds.
    pub kind: FieldKind,
    /// The operators it takes, in the order an editor offers them.
    pub ops: &'static [Op],
}

/// A value a condition compares with.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Value {
    /// Text, or a word.
    Text(String),
    /// A number.
    Number(f64),
    /// A moment in time.
    #[serde(serialize_with = "as_text")]
    Time(Timestamp),
}

fn as_text<S: Serializer>(value: &Timestamp, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(value)
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) => f.write_str(text),
            Self::Number(number) => number.fmt(f),
            Self::Time(time) => time.fmt(f),
        }
    }
}

/// One thing that has to hold, such as `route eq vision`.
#[derive(Debug, Clone, PartialEq)]
pub struct Condition {
    field: String,
    op: Op,
    values: Vec<Value>,
}

/// A number in it is [finite](Self::new), so each condition equals itself.
impl Eq for Condition {}

impl Hash for Condition {
    fn hash<H: Hasher>(&self, state: &mut H) {
        let Self { field, op, values } = self;
        (field, op, values.len()).hash(state);
        for value in values {
            std::mem::discriminant(value).hash(state);
            match value {
                Value::Text(text) => text.hash(state),
                // The two zeros are equal, and adding one makes them the same.
                Value::Number(number) => (number + 0.0).to_bits().hash(state),
                Value::Time(time) => time.hash(state),
            }
        }
    }
}

impl Condition {
    /// Makes a condition on `field`. It is refused when the field doesn't take `op`, or `op` that many
    /// values, or the field one of them. A list's entry can't hold a comma, which a search sends
    /// between entries.
    pub fn new(field: &Field, op: Op, values: Vec<Value>) -> Result<Self, Error> {
        let name = field.name;
        let invalid = |detail: String| Err(Error::Invalid(format!("{name} {detail}")));
        if !field.ops.contains(&op) {
            return invalid(format!("doesn't take {:?}", op.as_str()));
        }
        let fits = match op.arity() {
            Arity::None => values.is_empty(),
            Arity::One => values.len() == 1,
            Arity::List => !values.is_empty(),
        };
        if !fits {
            return invalid(format!(
                "{} takes {}",
                op.as_str(),
                match op.arity() {
                    Arity::None => "no value",
                    Arity::One => "one value",
                    Arity::List => "at least one value",
                }
            ));
        }
        for value in &values {
            let fits = match (field.kind, value) {
                (FieldKind::Text, Value::Text(text)) => !text.trim().is_empty(),
                (FieldKind::Word(words), Value::Text(text)) => words.contains(&text.as_str()),
                (FieldKind::Number, Value::Number(number)) => number.is_finite(),
                (FieldKind::Time, Value::Time(_)) => true,
                _ => false,
            };
            let listed = op == Op::In && matches!(value, Value::Text(text) if text.contains(','));
            if !fits || listed {
                return invalid(format!("doesn't take {:?}", value.to_string()));
            }
        }
        Ok(Self {
            field: name.to_owned(),
            op,
            values,
        })
    }

    /// Reads a condition as a person types it: a list's entries apart by commas, a time in RFC 3339,
    /// and nothing where `op` takes no value.
    pub fn parse(field: &Field, op: Op, text: &str) -> Result<Self, Error> {
        let value = |text: &str| match field.kind {
            FieldKind::Text | FieldKind::Word(_) => Ok(Value::Text(text.to_owned())),
            // One that is too large is read as no number at all, and is refused in the words it was typed in.
            FieldKind::Number => match text.trim().parse::<f64>() {
                Ok(number) if number.is_finite() => Ok(Value::Number(number)),
                _ => Err(Error::Invalid(format!(
                    "{} takes a number, not {text:?}",
                    field.name
                ))),
            },
            FieldKind::Time => text.trim().parse().map(Value::Time),
        };
        let values = match op.arity() {
            Arity::None => Ok(Vec::new()),
            Arity::One => value(text).map(|value| vec![value]),
            Arity::List => text
                .split(',')
                .map(str::trim)
                .filter(|entry| !entry.is_empty())
                .map(value)
                .collect(),
        };
        Self::new(field, op, values?)
    }

    /// Reads a condition on one of `fields` from a parameter named `field[op]`, the form a search and
    /// a saved location write it in.
    pub fn from_param(fields: &[Field], name: &str, text: &str) -> Result<Self, Error> {
        let parts = name
            .strip_suffix(']')
            .and_then(|name| name.split_once('['))
            .and_then(|(field, op)| {
                let field = fields.iter().find(|known| known.name == field)?;
                Some((field, Op::named(op)?))
            });
        match parts {
            Some((field, op)) => Self::parse(field, op, text),
            None => Err(Error::Invalid(format!("{name:?} isn't a filter"))),
        }
    }

    /// The parameter [`from_param`](Self::from_param) reads: its name and its text.
    pub fn to_param(&self) -> (String, String) {
        let name = format!("{}[{}]", self.field, self.op.as_str());
        let values: Vec<String> = self.values.iter().map(Value::to_string).collect();
        (name, values.join(","))
    }

    /// The field's name.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The operator.
    pub fn op(&self) -> Op {
        self.op
    }

    /// The values, as many as the operator takes.
    pub fn values(&self) -> &[Value] {
        &self.values
    }
}

impl Serialize for Condition {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut condition = serializer.serialize_struct("Condition", 3)?;
        condition.serialize_field("field", &self.field)?;
        condition.serialize_field("op", self.op.as_str())?;
        match (self.op.arity(), self.values.as_slice()) {
            (Arity::One, [value]) => condition.serialize_field("value", value)?,
            (Arity::List, values) => condition.serialize_field("value", values)?,
            _ => condition.skip_field("value")?,
        }
        condition.end()
    }
}

/// A query context's filter: at least one condition, every one of which an item has to meet.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct Filter(Vec<Condition>);

impl Filter {
    /// Makes a filter, which no conditions can't be.
    pub fn new(conditions: Vec<Condition>) -> Result<Self, Error> {
        if conditions.is_empty() {
            return Err(Error::Invalid("a filter needs a condition".to_owned()));
        }
        Ok(Self(conditions))
    }

    /// Its conditions, in order.
    pub fn conditions(&self) -> &[Condition] {
        &self.0
    }

    pub(crate) fn stored(json: serde_json::Value, fields: &[Field]) -> Option<Self> {
        let stored: Vec<Stored> = serde_json::from_value(json).ok()?;
        let conditions: Option<Vec<Condition>> = stored
            .into_iter()
            .map(|stored| stored.read(fields))
            .collect();
        Self::new(conditions?).ok()
    }
}

#[derive(Deserialize)]
struct Stored {
    field: String,
    op: String,
    #[serde(default)]
    value: serde_json::Value,
}

impl Stored {
    fn read(self, fields: &[Field]) -> Option<Condition> {
        let field = fields.iter().find(|known| known.name == self.field)?;
        let op = Op::named(&self.op)?;
        let values = match (op.arity(), self.value) {
            (Arity::None, serde_json::Value::Null) => Vec::new(),
            (Arity::List, serde_json::Value::Array(list)) => {
                list.into_iter().map(scalar).collect::<Option<_>>()?
            }
            (Arity::One, value) => vec![scalar(value)?],
            _ => return None,
        };
        Condition::new(field, op, values).ok()
    }
}

fn scalar(json: serde_json::Value) -> Option<Value> {
    match json {
        serde_json::Value::String(text) => Some(Value::Text(text)),
        serde_json::Value::Number(number) => number.as_f64().map(Value::Number),
        _ => None,
    }
}
