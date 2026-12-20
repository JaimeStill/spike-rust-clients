//! Lists a Mikoshi's context tree, and searches it, through the operations a view uses:
//!
//! ```sh
//! cargo run -p mikoshi-domain --example explore
//! cargo run -p mikoshi-domain --example explore -- 'quiet harbor' 'route[in]=audio,video'
//! ```
//!
//! `MIKOSHI_API` names another service's base URL. It only ever reads.

use std::process::ExitCode;

use mikoshi_domain::contexts::{Contents, Contexts};
use mikoshi_domain::error::Error;
use mikoshi_domain::filter::Condition;
use mikoshi_domain::id::ContextId;
use mikoshi_domain::items::Items;
use mikoshi_domain::search::{Conditions, Query, SEARCH_FIELDS, Search, Searches, Semantic};
use native_sdk::client::{Access, Client, Options};
use native_sdk::runtime::Runtime;

const OWN: &str = "http://127.0.0.1:18080/api";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match run(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("explore: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: &[String]) -> Result<(), Error> {
    let base = std::env::var("MIKOSHI_API").unwrap_or_else(|_| OWN.to_owned());
    let client = Client::new(&base, Access::ReadOnly, Options::default())?;
    let runtime = Runtime::new()?;
    match arguments.split_first() {
        None => runtime.block_on(tree(&Contexts::new(client))),
        Some((text, filters)) => {
            let search = search(text, filters)?;
            runtime.block_on(results(&client, &search))
        }
    }
}

async fn tree(contexts: &Contexts) -> Result<(), Error> {
    let mut waiting = vec![(0, contexts.find(ContextId::ROOT).await?)];
    while let Some((depth, context)) = waiting.pop() {
        let mark = match &context.contents {
            Contents::Explicit => "",
            Contents::Query(_) => "  (query)",
            Contents::Unknown(_) => "  (unknown kind)",
        };
        println!("{:indent$}{}{mark}", "", context.name, indent = depth * 2);
        let mut pages = contexts.children_pages(context.id, None);
        let mut children = Vec::new();
        while let Some(page) = pages.next().await? {
            children.extend(page.items.into_iter().map(|child| (depth + 1, child)));
        }
        waiting.extend(children.into_iter().rev());
    }
    Ok(())
}

fn search(text: &str, filters: &[String]) -> Result<Search, Error> {
    let conditions: Result<Vec<Condition>, Error> = filters
        .iter()
        .map(|filter| {
            let (name, text) = filter.split_once('=').unwrap_or((filter, ""));
            Condition::from_param(SEARCH_FIELDS, name, text)
        })
        .collect();
    Ok(Search {
        context: ContextId::ROOT,
        query: Query::new(text)?,
        conditions: Conditions::new(conditions?)?,
        size: None,
    })
}

async fn results(client: &Client, search: &Search) -> Result<(), Error> {
    let answer = Searches::new(client.clone()).run(search).await?;
    if let Semantic::LexicalOnly(reason) = &answer.semantic {
        println!("Lexical only: {reason}");
    }
    let ids = answer.items();
    let found = Items::new(client.clone()).find_each(&ids).await;
    for result in answer.matches(&search.query) {
        let named = ids.iter().zip(&found).find(|(id, _)| **id == result.item);
        match named {
            Some((_, Ok(found))) => println!("{}", found.item.name),
            _ => println!("{}", result.item),
        }
        println!("    {}", result.snippet);
    }
    Ok(())
}
