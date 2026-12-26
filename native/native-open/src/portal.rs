//! One ask of the desktop's portal (`org.freedesktop.portal.Desktop`), whose answer comes by a signal, over the zbus that
//! AccessKit brings. `ashpd` does the same and brings a second zbus (decision 0013).
//!
//! Any program on the bus can send a signal to ours. So the portal is known by its owner on the bus, which no other can
//! take, and what says it is an answer or an end is believed of that owner and of the bus alone.

use std::collections::HashMap;
use std::io;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;
use zbus::blocking::connection::Builder;
use zbus::blocking::fdo::DBusProxy;
use zbus::blocking::{Connection, MessageIterator};
use zbus::export::serde::ser::Serialize;
use zbus::message::Type;
use zbus::names::{BusName, OwnedUniqueName, WellKnownName};
use zbus::zvariant::{DynamicType, OwnedObjectPath, OwnedValue, Value};
use zbus::{MatchRule, Message};

/// The portal's name on the bus.
pub const DESKTOP: &str = "org.freedesktop.portal.Desktop";
/// Where it takes what it is asked.
pub const PATH: &str = "/org/freedesktop/portal/desktop";
/// What answers.
pub const REQUEST: &str = "org.freedesktop.portal.Request";
/// The bus's own name, which it gives no program.
pub const BUS: &str = "org.freedesktop.DBus";

/// How long each call may take, which may be what starts the portal: what D-Bus's own library gives a call. A dialog
/// itself has no limit, since a person is at it: it ends by them, by [`Asking`]'s end, or with the portal.
const CALL: Duration = Duration::from_secs(25);

/// What the portal is asked by.
#[derive(Clone, Copy, Debug)]
pub struct Method {
    /// The interface.
    pub interface: &'static str,
    /// Its method, which gives the path of a request.
    pub name: &'static str,
    /// What the ask is called, in the letters that a path on the bus may have: its thread's name, and the start of its
    /// request's.
    pub what: &'static str,
}

/// The options of an ask, the last of its arguments, which hold the name of its request already.
pub type Settings = HashMap<&'static str, Value<'static>>;

/// What the portal answered.
#[derive(Debug)]
pub struct Answer {
    /// 0 where it was done, 1 where the person ended it, and 2 where it ended in some other way.
    pub code: u32,
    /// What it gives.
    pub results: HashMap<String, OwnedValue>,
}

/// Why there is no answer.
#[derive(Debug)]
pub enum Trouble {
    /// The system has no portal, or one that can't do this.
    Missing(zbus::Error),
    /// It failed as it was asked.
    Broke(zbus::Error),
    /// Its answer never came or says nothing, for a person to read.
    Failed(String),
}

/// The connection it goes over, once there is one, and whether it is over.
#[derive(Debug, Default)]
struct At {
    bus: Option<Connection>,
    is_over: bool,
}

fn lock(at: &Mutex<At>) -> MutexGuard<'_, At> {
    at.lock().unwrap_or_else(PoisonError::into_inner)
}

/// An ask that is open, or about to be. Dropped, its dialog closes, and it answers nothing.
#[derive(Debug)]
pub struct Asking(Arc<Mutex<At>>);

impl Drop for Asking {
    /// Closes the connection, which is the dialog's owner: the portal closes the dialogs of whoever leaves the bus, as
    /// it does for a program that ends. It also ends the wait for the answer.
    fn drop(&mut self) {
        let mut at = lock(&self.0);
        at.is_over = true;
        if let Some(bus) = at.bus.take() {
            _ = bus.close();
        }
    }
}

/// Asks by `method`, with the arguments that `arguments` makes around the options it is given, on `builder`'s connection or
/// the session bus's. `tell` is called once, on another thread, unless the [`Asking`] is dropped before. It fails only
/// where no thread can be started.
pub fn ask<B: Serialize + DynamicType>(
    builder: Option<Builder<'static>>,
    method: Method,
    arguments: impl FnOnce(Settings) -> B + Send + 'static,
    tell: impl FnOnce(Result<Answer, Trouble>) + Send + 'static,
) -> io::Result<Asking> {
    let at = Arc::new(Mutex::new(At::default()));
    let own = Arc::clone(&at);
    let wait = move || {
        let answer = wait(builder, method, arguments, &own);
        // An ask that failed leaves the bus too, so that no dialog stays open which nobody hears.
        let mut at = lock(&own);
        if let Some(bus) = at.bus.take() {
            _ = bus.close();
        }
        let is_over = at.is_over;
        drop(at);
        if !is_over {
            tell(answer);
        }
    };
    thread::Builder::new()
        .name(method.what.to_owned())
        .spawn(wait)?;
    Ok(Asking(at))
}

/// Asks, and waits for the answer.
fn wait<B: Serialize + DynamicType>(
    builder: Option<Builder<'static>>,
    method: Method,
    arguments: impl FnOnce(Settings) -> B,
    at: &Mutex<At>,
) -> Result<Answer, Trouble> {
    // zbus has no limit for connecting: a bus that never authenticates holds this thread until the program ends, and
    // nothing else, since the person can cancel.
    let builder = builder.map_or_else(Builder::session, Ok);
    let bus = builder.and_then(|it| it.method_timeout(CALL).build());
    let bus = bus.map_err(Trouble::Missing)?;
    {
        let mut at = lock(at);
        if at.is_over {
            return Err(Trouble::Failed("nobody waits for it".to_owned()));
        }
        at.bus = Some(bus.clone());
    }
    let name = bus.unique_name().map(|it| it.as_str().to_owned());
    let name = name.unwrap_or_else(|| "none".to_owned());
    let name = name.trim_start_matches(':').replace('.', "_");
    // Known before the dialog opens, so that no answer is missed, and by nobody else.
    let token = token(method.what).map_err(Trouble::Failed)?;
    let request = format!("{PATH}/request/{name}/{token}");
    let heard = MessageIterator::from(&bus);
    listen(&bus, &request).map_err(Trouble::Broke)?;
    let owner = owner(&bus).map_err(Trouble::Missing)?;
    let asked = arguments(HashMap::from([("handle_token", Value::from(token))]));
    let to = (owner.as_str(), method.interface);
    let opened = bus.call_method(Some(to.0), PATH, Some(to.1), method.name, &asked);
    let opened = opened.map_err(|why| {
        if is_missing(&why) {
            Trouble::Missing(why)
        } else {
            Trouble::Broke(why)
        }
    })?;
    let own: OwnedObjectPath = opened.body().deserialize().map_err(Trouble::Broke)?;
    if own.as_str() != request {
        // A portal before 0.9 names it by itself, and its answer may be gone already.
        let why = "the portal answers to another name";
        return Err(Trouble::Failed(why.to_owned()));
    }
    for message in heard {
        let message = message.map_err(Trouble::Broke)?;
        if let Some(answer) = answer(&message, &request, &owner) {
            return answer;
        }
    }
    Err(Trouble::Failed("the session bus is gone".to_owned()))
}

/// A name for one ask that no other program can guess, in the letters that a path on the bus may have.
fn token(what: &str) -> Result<String, String> {
    let half = || getrandom::u64().map_err(|why| why.to_string());
    Ok(format!("{what}_{:016x}{:016x}", half()?, half()?))
}

/// Whether a system lacks what was called, and not that it failed.
fn is_missing(why: &zbus::Error) -> bool {
    let zbus::Error::MethodError(name, ..) = why else {
        return false;
    };
    let known = name.strip_prefix("org.freedesktop.DBus.Error.");
    known.is_some_and(|it| matches!(it, "UnknownMethod" | "UnknownInterface" | "UnknownObject"))
}

/// The portal's own name on the bus, which starts it where it doesn't run yet.
fn owner(bus: &Connection) -> zbus::Result<OwnedUniqueName> {
    let names = DBusProxy::new(bus)?;
    let desktop = || BusName::try_from(DESKTOP);
    if let Ok(owner) = names.get_name_owner(desktop()?) {
        return Ok(owner);
    }
    names.start_service_by_name(WellKnownName::try_from(DESKTOP)?, 0)?;
    Ok(names.get_name_owner(desktop()?)?)
}

/// Asks the bus for the request's answer, and for word that the portal is gone, whose dialog never answers then.
fn listen(bus: &Connection, request: &str) -> zbus::Result<()> {
    let signal = || MatchRule::builder().msg_type(Type::Signal);
    let response = signal()
        .sender(DESKTOP)?
        .interface(REQUEST)?
        .path(request)?;
    let gone = signal()
        .sender(BUS)?
        .member("NameOwnerChanged")?
        .arg(0, DESKTOP)?;
    let names = DBusProxy::new(bus)?;
    for rule in [response.build(), gone.build()] {
        names.add_match_rule(rule)?;
    }
    Ok(())
}

/// What a message says of the ask, where it ends it. The sender is what the bus says it is, and never what the message's
/// own program does.
fn answer(
    message: &Message,
    request: &str,
    owner: &OwnedUniqueName,
) -> Option<Result<Answer, Trouble>> {
    let failed = |why: &str| Err(Trouble::Failed(why.to_owned()));
    let header = message.header();
    if message.message_type() != Type::Signal {
        return None;
    }
    let sender = header.sender()?.as_str();
    match (header.interface()?.as_str(), header.member()?.as_str()) {
        (BUS, "NameOwnerChanged") if sender == BUS => {
            let (name, old, _): (String, String, String) = message.body().deserialize().ok()?;
            // Where another takes its place, that one knows nothing of the ask.
            let is_gone = name == DESKTOP && old == owner.as_str();
            is_gone.then(|| failed("the desktop's portal is gone"))
        }
        (REQUEST, "Response")
            if sender == owner.as_str() && header.path().is_some_and(|path| path == request) =>
        {
            let answer = message.body().deserialize();
            Some(answer.map_or_else(
                |_| failed("the portal's answer can't be read"),
                |(code, results)| Ok(Answer { code, results }),
            ))
        }
        _ => None,
    }
}
