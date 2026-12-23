//! Lists a Mikoshi's context tree, and searches it, through the operations a view uses:
//!
//! ```sh
//! cargo run -p mikoshi-domain --example explore
//! cargo run -p mikoshi-domain --example explore -- 'quiet harbor' 'route[in]=audio,video'
//! ```
//!
//! `MIKOSHI_API` names another service's base URL. It only ever reads.

use std::iter;
use std::process::ExitCode;

use mikoshi_domain::contexts::{Contents, Contexts};
use mikoshi_domain::error::Error;
use mikoshi_domain::id::ContextId;
use mikoshi_domain::items::Items;
use mikoshi_domain::search::{Search, Searches, Semantic};
use native_core::page::PageRequest;
use native_core::request::Access;
use native_http::client::{Client, Options};
use native_http::runtime::Runtime;

const OWN: &str = "http://127.0.0.1:18080/api";
const MOST_CONTEXTS: usize = 1000;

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
    let mut left = MOST_CONTEXTS;
    let mut waiting = vec![(0, contexts.find(ContextId::ROOT).await?)];
    while let Some((depth, context)) = waiting.pop() {
        let mark = match context.contents() {
            Contents::Explicit => "",
            Contents::Query(_) => "  (query)",
            Contents::Unknown(_) => "  (unknown kind)",
        };
        println!("{:indent$}{}{mark}", "", context.name(), indent = depth * 2);
        let mut children = Vec::new();
        let mut next = Some(PageRequest::default());
        while let Some(request) = next.filter(|_| left > 0) {
            let page = contexts.children(context.id(), &request).await?;
            next = request.following(&page)?;
            for child in page.items.into_iter().take(left) {
                left -= 1;
                match child {
                    Ok(child) => children.push((depth + 1, child)),
                    Err(unreadable) => eprintln!("explore: {unreadable}"),
                }
            }
        }
        waiting.extend(children.into_iter().rev());
    }
    if left == 0 {
        println!("(only the first {MOST_CONTEXTS} were read)");
    }
    Ok(())
}

fn search(text: &str, filters: &[String]) -> Result<Search, Error> {
    let filters = filters
        .iter()
        .map(|filter| filter.split_once('=').unwrap_or((filter, "")));
    Search::from_params(ContextId::ROOT, iter::once(("q", text)).chain(filters))
}

async fn results(client: &Client, search: &Search) -> Result<(), Error> {
    let answer = Searches::new(client.clone()).run(search).await?;
    if let Semantic::LexicalOnly(reason) = &answer.semantic {
        println!("Lexical only: {reason}");
    }
    let names = Items::new(client.clone())
        .names(&answer.items(), std::time::Duration::from_secs(20))
        .await;
    let matches = answer.matches(&search.query, &names);
    for unreadable in &matches.unreadable {
        eprintln!("explore: {unreadable}");
    }
    for found in matches.found {
        match found.name {
            Some(name) => println!("{name}"),
            None => println!("{}", found.item),
        }
        println!("    {}", found.snippet);
    }
    Ok(())
}
