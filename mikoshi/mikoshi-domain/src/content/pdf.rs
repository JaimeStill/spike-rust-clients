//! A PDF's pages, as one view of it shows them.
//!
//! What draws them is `native-pdf`'s, in a process of its own for each piece of work. Here is which file and which pages:
//! [`Pdf`] is plain data, and [`Items::draw`] does the one piece of work that it [wants](Pdf::wanted).

use std::fs::File;
use std::ops::Range;
use std::sync::Arc;
use std::time::Instant;

use native_http::runtime::Bench;
use native_pdf::{Ask, Drawn, Error, Pages, Size};

use crate::items::Items;

/// Why a page, or a whole PDF, can't be shown.
pub use native_pdf::Error as PageError;
/// What draws them.
pub use native_pdf::Program;

/// What draws PDFs: a program, on a bench of its own, so that a page that takes long holds up no picture and no text.
#[derive(Debug, Clone)]
pub struct Pdfs {
    pub(crate) program: Program,
    pub(crate) bench: Bench,
}

impl Pdfs {
    /// By this program, whose `main` calls [`native_pdf::answer`] before all else.
    pub fn new(program: Program) -> Self {
        let bench = Bench::default();
        Self { program, bench }
    }
}

/// What a window shows of a PDF.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sight {
    /// The pages in view.
    pub seen: Range<usize>,
    /// The one that is read, where one is.
    pub read: Option<usize>,
    /// How many of the display's own pixels each is wide.
    pub wide: u32,
}

/// A PDF as it shows: its file, how large its pages are, and those that are drawn.
#[derive(Debug, Clone)]
pub struct Pdf {
    /// It is held open, so that it stays whatever becomes of the cache.
    file: Arc<File>,
    shapes: Arc<[f32]>,
    pages: Pages,
    sight: Sight,
}

/// The same file, with the same of it to see.
impl PartialEq for Pdf {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.file, &other.file)
            && self.pages == other.pages
            && self.sight == other.sight
    }
}

impl Pdf {
    /// The one in this file, whose pages are this large.
    pub fn new(file: File, sizes: Vec<Size>) -> Self {
        Self {
            file: Arc::new(file),
            shapes: sizes.iter().map(|it| it.high() / it.wide()).collect(),
            pages: Pages::new(sizes),
            sight: Sight::default(),
        }
    }

    /// How high each page is for its width, one and the same for as long as it is this PDF.
    pub fn shapes(&self) -> &Arc<[f32]> {
        &self.shapes
    }

    /// What was said last to show of it.
    pub fn sight(&self) -> &Sight {
        &self.sight
    }

    /// Takes what shows of it as of `now`, as [`Pages::show`] does.
    pub fn see(&mut self, sight: Sight, now: Instant) {
        self.pages.show(sight.seen.clone(), sight.wide, now);
        self.sight = sight;
    }

    /// When to say [what shows](Self::see) again though it is the same: the width has settled then, and until it is said
    /// the pages stay stretched.
    pub fn settles(&self) -> Option<Instant> {
        self.pages.settles()
    }

    /// A page as it was drawn last, which may be for another width.
    pub fn drawn(&self, index: usize) -> Option<&Drawn> {
        self.pages.drawn(index)
    }

    /// Why nothing shows of a page, where nothing will.
    pub fn failed(&self, index: usize) -> Option<&Error> {
        let has_none = self.pages.drawn(index).is_none();
        self.pages.failed(index).filter(|_| has_none)
    }

    /// Tries a page again that failed.
    pub fn try_again(&mut self, index: usize) {
        self.pages.try_again(index);
    }

    /// The one page to draw now, if any. When it is another, nobody waits for the one before.
    pub fn wanted(&self) -> Option<Page> {
        let ask = self.pages.wanted()?;
        let file = Arc::clone(&self.file);
        Some(Page { file, ask })
    }

    /// Takes what came of drawing one.
    pub fn take(&mut self, came: Came) {
        self.pages.take(came.ask, came.what);
    }
}

/// A page to draw.
#[derive(Debug, Clone)]
pub struct Page {
    file: Arc<File>,
    ask: Ask,
}

/// The same page of the same file, as large.
impl PartialEq for Page {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.file, &other.file) && self.ask == other.ask
    }
}

impl Page {
    /// Which, and how large.
    pub fn ask(&self) -> Ask {
        self.ask
    }

    /// What came of it.
    pub fn came(&self, what: Result<Drawn, Error>) -> Came {
        Came {
            ask: self.ask,
            what,
        }
    }
}

/// What came of drawing a page.
#[derive(Debug, Clone, PartialEq)]
pub struct Came {
    ask: Ask,
    what: Result<Drawn, Error>,
}

impl Items {
    /// Draws a page. Dropping this ends the work, and the process that does it.
    pub async fn draw(&self, page: &Page) -> Came {
        let failed = |why: String| page.came(Err(Error::Failed(why)));
        let Some(Pdfs { program, bench }) = self.pdfs().cloned() else {
            return failed("this program draws none".to_owned());
        };
        let (file, ask) = (Arc::clone(&page.file), page.ask);
        let drawn = bench.run(move |wanted| {
            Ok(match file.try_clone() {
                Ok(file) => program.draw(file, ask, || wanted.is_so()),
                Err(error) => Err(Error::Failed(error.to_string())),
            })
        });
        match drawn.await {
            Ok(what) => page.came(what),
            Err(error) => failed(error.to_string()),
        }
    }
}
