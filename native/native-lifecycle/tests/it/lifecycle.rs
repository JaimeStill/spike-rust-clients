//! The coordinator starts in layers, shuts down in reverse, and refuses a wiring mistake at once, naming the fix.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use native_lifecycle::lifecycle::{
    Ended, Failure, LIMIT, Late, Lifecycle, Need, Part, Shutdown, Start, Subsystem,
};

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
    fn shutdown(&mut self, _by: Instant) -> Result<(), Failure> {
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
        lifecycle.layers("edge"),
        [
            vec!["runtime", "instance"],
            vec!["disk"],
            vec!["watcher", "state"],
            vec!["window"],
        ]
    );
    let seen = Rc::clone(&log);
    let ended = lifecycle.run("edge", move || seen.borrow_mut().push("edge".to_owned()));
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
    let ended =
        app(&log, Some("disk")).run("edge", move || seen.borrow_mut().push("edge".to_owned()));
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
        lifecycle.run("edge", move || *ran.borrow_mut() = true)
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
    assert!(twice.contains("are called 'disk'"), "{twice}");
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
struct Reader(Need<u32>, Rc<RefCell<Option<u32>>>);

impl Start for Reader {
    fn start(&mut self) -> Result<(), Failure> {
        *self.1.borrow_mut() = Some(self.0.get());
        Ok(())
    }
}

/// Declares a maker and a reader, in the order given, with no need named: the reader's handle is its need.
fn reading(reader_first: bool, reader: &'static str) -> (Vec<Vec<&'static str>>, Option<u32>) {
    let mut lifecycle = Lifecycle::default();
    let late = lifecycle.late("maker");
    let read = Rc::new(RefCell::new(None));
    let reads = Subsystem {
        name: "reader",
        needs: Vec::new(),
        part: Part::start(Reader(late.for_(reader), Rc::clone(&read))),
    };
    let makes = Subsystem {
        name: "maker",
        needs: Vec::new(),
        part: Part::start(Maker(late)),
    };
    let (first, second) = if reader_first {
        (reads, makes)
    } else {
        (makes, reads)
    };
    lifecycle.add(first);
    lifecycle.add(second);
    let layers = lifecycle.layers("edge");
    lifecycle.run("edge", || ());
    let read = *read.borrow();
    (layers, read)
}

#[test]
fn a_reader_starts_after_the_maker_of_what_it_reads_whatever_the_order_of_declaring() {
    for reader_first in [true, false] {
        let (layers, read) = reading(reader_first, "reader");
        assert_eq!(layers, [vec!["maker"], vec!["reader"]], "{reader_first}");
        assert_eq!(read, Some(7));
    }
}

#[test]
fn a_value_read_by_a_name_that_is_not_declared_panics_and_names_the_fix() {
    let panic = std::panic::catch_unwind(|| reading(false, "nobody")).unwrap_err();
    let said = panic.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(
        said.contains("'nobody' reads 'maker', and is neither a subsystem nor the edge"),
        "{said}"
    );
    let made = std::panic::catch_unwind(|| {
        let mut lifecycle = Lifecycle::default();
        let _: Late<u32> = lifecycle.late("ghost");
        lifecycle.run("edge", || ());
    });
    let said = made
        .unwrap_err()
        .downcast_ref::<String>()
        .cloned()
        .unwrap_or_default();
    assert!(said.contains("declare a subsystem 'ghost'"), "{said}");
}

/// One that notes the time it is given to shut down, says whether it is late, and notes when it is dropped.
struct Timed {
    name: &'static str,
    log: Rc<RefCell<Vec<String>>>,
    given: Rc<RefCell<Vec<(Instant, Instant)>>>,
    states: Option<Duration>,
    is_late: bool,
}

impl Shutdown for Timed {
    fn shutdown(&mut self, by: Instant) -> Result<(), Failure> {
        self.log
            .borrow_mut()
            .push(format!("shutdown {}", self.name));
        self.given.borrow_mut().push((Instant::now(), by));
        if self.is_late {
            return Err(Failure::Late("still at it".to_owned()));
        }
        Ok(())
    }

    fn limit(&self) -> Duration {
        self.states.unwrap_or(LIMIT)
    }
}

impl Drop for Timed {
    fn drop(&mut self) {
        self.log.borrow_mut().push(format!("drop {}", self.name));
    }
}

#[test]
fn a_late_one_is_named_and_only_what_it_needs_stays() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut lifecycle = Lifecycle::default();
    for (name, needs) in [
        ("lock", &[][..]),
        ("other", &[][..]),
        ("disk", &["lock"][..]),
        ("saver", &["disk"][..]),
        ("watcher", &["lock"][..]),
    ] {
        let value = Timed {
            name,
            log: Rc::clone(&log),
            given: Rc::default(),
            states: None,
            is_late: name == "saver",
        };
        lifecycle.add(Subsystem {
            name,
            needs: needs.to_vec(),
            part: Part::shutdown(value),
        });
    }
    let ended = lifecycle.run("edge", || ());
    let late = Failure::Late("still at it".to_owned());
    assert_eq!(ended, Ended::Ran((), vec![("saver", late)]));
    // The disk needs the lock, and the saver the disk: neither is shut down nor dropped, nor is the saver dropped.
    assert_eq!(
        *log.borrow(),
        [
            "shutdown saver",
            "shutdown watcher",
            "shutdown other",
            "drop other",
            "drop watcher",
        ]
    );
}

#[test]
fn each_has_the_common_time_or_the_one_it_states() {
    let given = Rc::new(RefCell::new(Vec::new()));
    let long = LIMIT * 10;
    let mut lifecycle = Lifecycle::default();
    for (name, states) in [("saver", Some(long)), ("other", None)] {
        let value = Timed {
            name,
            log: Rc::default(),
            given: Rc::clone(&given),
            states,
            is_late: false,
        };
        lifecycle.add(Subsystem {
            name,
            needs: Vec::new(),
            part: Part::shutdown(value),
        });
    }
    let before = Instant::now();
    assert_eq!(lifecycle.run("edge", || ()), Ended::Ran((), Vec::new()));
    // In reverse. Each moment is counted from when that one was asked, so between the run's start and its own call.
    for ((asked, by), limit) in given.borrow().iter().zip([LIMIT, long]) {
        assert!(*by >= before + limit && *by <= *asked + limit, "{limit:?}");
    }
    assert_eq!(given.borrow().len(), 2);
}
