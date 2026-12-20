//! The parts of code, found by its language's grammar.

use std::cell::OnceCell;
use std::ops::Range;
use syntect::parsing::{ParseState, Scope, ScopeStack, SyntaxSet};

/// A letter's part in code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Token {
    /// A word of the language.
    Keyword,
    /// A number, or another fixed value.
    Constant,
    /// Quoted text.
    Quoted,
    /// A remark for the reader.
    Comment,
    /// The name of a function.
    Function,
    /// The name of a type.
    Type,
}

/// The grammars, loaded when the first code appears.
#[derive(Default)]
pub struct Highlighter {
    grammars: OnceCell<SyntaxSet>,
}

type Spans = Vec<(Range<usize>, Token)>;

/// The lines of the last code highlighted, and the grammar's state after them, so that code that
/// grows is not read again from its start.
#[derive(Default)]
pub struct Cache {
    language: String,
    lines: Vec<(String, Spans)>,
    state: Option<(ParseState, ScopeStack)>,
}

impl Highlighter {
    /// The parts in each line of code. Code in an unknown language has none.
    pub(crate) fn spans(&self, cache: &mut Cache, language: &str, code: &str) -> Vec<Spans> {
        let grammars = self.grammars.get_or_init(SyntaxSet::load_defaults_newlines);
        let Some(grammar) = grammars.find_syntax_by_token(language) else {
            return Vec::new();
        };
        let lines: Vec<&str> = code.split_inclusive('\n').collect();
        let grows = cache.language == language
            && cache.lines.len() <= lines.len()
            && cache
                .lines
                .iter()
                .zip(&lines)
                .all(|((old, _), new)| old == new);
        if !grows {
            *cache = Cache::default();
            language.clone_into(&mut cache.language);
        }
        let mut now = cache
            .state
            .take()
            .unwrap_or_else(|| (ParseState::new(grammar), ScopeStack::new()));
        for line in &lines[cache.lines.len()..] {
            if !line.ends_with('\n') {
                let (mut state, mut stack) = now.clone();
                cache.state = Some(now);
                let mut spans: Vec<Spans> =
                    cache.lines.iter().map(|(_, spans)| spans.clone()).collect();
                spans.push(read(&mut state, &mut stack, grammars, line));
                return spans;
            }
            let spans = read(&mut now.0, &mut now.1, grammars, line);
            cache.lines.push(((*line).to_owned(), spans));
        }
        cache.state = Some(now);
        cache.lines.iter().map(|(_, spans)| spans.clone()).collect()
    }
}

fn read(state: &mut ParseState, stack: &mut ScopeStack, set: &SyntaxSet, line: &str) -> Spans {
    let mut spans = Spans::new();
    // A grammar that fails on a line leaves it plain.
    let changes = state.parse_line(line, set).unwrap_or_default();
    let mut start = 0;
    for (offset, change) in changes {
        add(&mut spans, start..offset, stack);
        start = offset;
        if stack.apply(&change).is_err() {
            return spans;
        }
    }
    add(&mut spans, start..line.len(), stack);
    spans
}

fn add(spans: &mut Spans, range: Range<usize>, stack: &ScopeStack) {
    if let Some(token) = stack.scopes.iter().rev().find_map(|scope| token(*scope))
        && !range.is_empty()
    {
        spans.push((range, token));
    }
}

fn token(scope: Scope) -> Option<Token> {
    let name = scope.build_string();
    let starts = |prefixes: &[&str]| prefixes.iter().any(|prefix| name.starts_with(prefix));
    if starts(&["comment"]) {
        Some(Token::Comment)
    } else if starts(&["string", "constant.character"]) {
        Some(Token::Quoted)
    } else if starts(&["constant"]) {
        Some(Token::Constant)
    } else if starts(&["entity.name.function", "support.function"]) {
        Some(Token::Function)
    } else if starts(&["entity.name", "support.type", "support.class"]) {
        Some(Token::Type)
    } else if starts(&["keyword", "storage"]) {
        Some(Token::Keyword)
    } else {
        None
    }
}
