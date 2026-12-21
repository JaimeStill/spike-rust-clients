//! The coordinator starts in layers, shuts down in reverse, and refuses a wiring mistake at once, naming the fix.

use std::cell::RefCell;
use std::rc::Rc;

use mikoshi_app::lifecycle::{Ended, Failure, Late, Lifecycle, Part, Shutdown, Start, Subsystem};

/// A subsystem that writes down what is done to it, and fails to start when told to.
struct Noted {
    name: &'static str,
    log: Rc<RefCell<Vec<String>>>,
    refuses: bool,
}

impl Start for Noted {
    fn start(&mut self) -> Result<(), Failure> {
        self.log.borrow_mut().push(format!("start {}", self.name));
        if self.refuses {
            return Err(Failure::Failed("refused".to_owned()));
        }
        Ok(())
    }
}

impl Shutdown for Noted {
    fn shutdown(&mut self) -> Result<(), Failure> {
        self.log
            .borrow_mut()
            .push(format!("shutdown {}", self.name));
        Ok(())
    }
}

fn noted(
    log: &Rc<RefCell<Vec<String>>>,
    name: &'static str,
    needs: &[&'static str],
    refuses: bool,
) -> Subsystem<'static> {
    let value = Noted {
        name,
        log: Rc::clone(log),
        refuses,
    };
    Subsystem {
        name,
        needs: needs.to_vec(),
        part: Part::both(value),
    }
}

/// Declared out of order, on purpose: the order comes from the needs alone.
fn app(log: &Rc<RefCell<Vec<String>>>, refusing: Option<&str>) -> Lifecycle<'static> {
    let mut lifecycle = Lifecycle::default();
    for (name, needs) in [
        ("window", &["state", "watcher"][..]),
        ("watcher", &["disk"][..]),
        ("state", &["disk", "runtime"][..]),
        ("disk", &["instance"][..]),
        ("runtime", &[][..]),
        ("instance", &[][..]),
    ] {
        lifecycle.add(noted(log, name, needs, refusing == Some(name)));
    }
    lifecycle
}

#[test]
fn subsystems_start_in_layers_and_shut_down_in_reverse() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let lifecycle = app(&log, None);
    assert_eq!(
        lifecycle.layers(),
        [
            vec!["runtime", "instance"],
            vec!["disk"],
            vec!["watcher", "state"],
            vec!["window"],
        ]
    );
    let seen = Rc::clone(&log);
    let ended = lifecycle.run(move || seen.borrow_mut().push("edge".to_owned()));
    assert_eq!(ended, Ended::Ran((), Vec::new()));
    let log = log.borrow();
    let started: Vec<&str> = log[..6].iter().map(|it| &it["start ".len()..]).collect();
    assert_eq!(log[6], "edge");
    let stopped: Vec<&str> = log[7..].iter().map(|it| &it["shutdown ".len()..]).collect();
    let mut reversed = started.clone();
    reversed.reverse();
    assert_eq!(stopped, reversed);
    assert_eq!(
        started,
        ["runtime", "instance", "disk", "watcher", "state", "window"]
    );
}

#[test]
fn one_that_cannot_start_stops_the_edge_and_those_before_it_shut_down() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let seen = Rc::clone(&log);
    let ended = app(&log, Some("disk")).run(move || seen.borrow_mut().push("edge".to_owned()));
    let refused = Failure::Failed("refused".to_owned());
    assert_eq!(ended, Ended::NotStarted("disk", refused, Vec::new()));
    assert_eq!(
        *log.borrow(),
        [
            "start runtime",
            "start instance",
            "start disk",
            "shutdown instance",
            "shutdown runtime"
        ]
    );
}

fn wiring(subsystems: &[(&'static str, &[&'static str])]) -> String {
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut lifecycle = Lifecycle::default();
    for (name, needs) in subsystems {
        lifecycle.add(noted(&log, name, needs, false));
    }
    let edge_ran = Rc::new(RefCell::new(false));
    let ran = Rc::clone(&edge_ran);
    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        lifecycle.run(move || *ran.borrow_mut() = true)
    }));
    let Err(panic) = panicked else {
        panic!("a wiring mistake ran");
    };
    assert!(
        log.borrow().is_empty(),
        "nothing starts on a wiring mistake"
    );
    assert!(!*edge_ran.borrow());
    panic.downcast_ref::<String>().cloned().unwrap_or_default()
}

#[test]
fn a_wiring_mistake_panics_before_anything_starts_and_names_the_fix() {
    let missing = wiring(&[("state", &["disk"]), ("runtime", &[])]);
    assert!(missing.contains("'state' needs 'disk'"), "{missing}");
    assert!(
        missing.contains("declare 'disk' in the composition root"),
        "{missing}"
    );
    let twice = wiring(&[("disk", &[]), ("disk", &[])]);
    assert!(
        twice.contains("two subsystems are called 'disk'"),
        "{twice}"
    );
    assert!(twice.contains("give each its own name"), "{twice}");
    let circle = wiring(&[("a", &["b"]), ("b", &["a"]), ("c", &[])]);
    assert!(
        circle.contains(r#"["a", "b"] go round in a circle"#),
        "{circle}"
    );
    assert!(circle.contains("take that need away"), "{circle}");
}

/// Makes a value when it starts.
struct Maker(Late<u32>);

impl Start for Maker {
    fn start(&mut self) -> Result<(), Failure> {
        self.0.put(7);
        Ok(())
    }
}

/// Reads it when it starts.
struct Reader(Late<u32>, Rc<RefCell<Option<u32>>>);

impl Start for Reader {
    fn start(&mut self) -> Result<(), Failure> {
        *self.1.borrow_mut() = Some(self.0.with("reader", |it| *it));
        Ok(())
    }
}

fn reading(needs: &[&'static str]) -> std::thread::Result<Option<u32>> {
    let late = Late::new("maker");
    let read = Rc::new(RefCell::new(None));
    let mut lifecycle = Lifecycle::default();
    // The reader is declared first, so that only its needs can put it after the maker.
    lifecycle.add(Subsystem {
        name: "reader",
        needs: needs.to_vec(),
        part: Part::start(Reader(late.clone(), Rc::clone(&read))),
    });
    lifecycle.add(Subsystem {
        name: "maker",
        needs: Vec::new(),
        part: Part::start(Maker(late)),
    });
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        lifecycle.run(|| ());
        *read.borrow()
    }))
}

#[test]
fn a_value_read_without_its_need_declared_panics_and_names_the_fix() {
    assert_eq!(reading(&["maker"]).ok(), Some(Some(7)));
    let panic = reading(&[]).unwrap_err();
    let said = panic.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(
        said.contains(
            "'reader' reads 'maker' before it has started: add 'maker' to the needs of 'reader'"
        ),
        "{said}"
    );
}
