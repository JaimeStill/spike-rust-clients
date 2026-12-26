//! A PDF of the made-up service's: pages that no file holds and no process draws, so that each state of one can be shown, as
//! often as one likes and alike each time.

use mikoshi_domain::content::kind::Kind;
use mikoshi_domain::content::pdf::{Came, Drawn, Page, PageError, Pdf, Size};
use mikoshi_domain::content::{FETCHED_BY_ITSELF, Preview};
use std::cell::RefCell;
use std::env;
use std::fs::File;
use std::sync::Arc;

/// How a PDF stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Paper {
    /// Its pages show: 41, one of them on its side.
    Drawn,
    /// The same, and letters may be missing from the first.
    Lacking,
    /// The same, but for the first, which takes too long.
    Slow,
    /// The same, but for the first, whose program failed.
    Failed,
    /// The file is cut off, and nothing of the second page can be read.
    Damaged,
    /// No page has come yet.
    Awaited,
    /// It has as many pages as are shown, 10,000.
    Most,
    /// It opens with a password.
    Locked,
    /// It is read once a person asks for it.
    Large,
}

impl Paper {
    /// How large its file is.
    pub fn size(self) -> u64 {
        match self {
            Self::Large => FETCHED_BY_ITSELF + (8 << 20),
            _ => 745_800,
        }
    }

    pub fn preview(self) -> Option<Preview> {
        let count = match self {
            Self::Locked => {
                let why = PageError::Locked.to_string();
                return Some(Preview::Unshown(Some(why)));
            }
            Self::Large => return Some(Preview::Large(Kind::Pdf)),
            Self::Most => 10_000,
            Self::Drawn
            | Self::Lacking
            | Self::Slow
            | Self::Failed
            | Self::Damaged
            | Self::Awaited => 41,
        };
        let size = |index| match index {
            2 => Size::new(792.0, 612.0),
            _ => Size::new(612.0, 792.0),
        };
        let sizes = (0..count).map(size).collect::<Option<_>>()?;
        // It has to be some file. Nothing here reads it.
        let file = File::open(env::current_exe().ok()?).ok()?;
        let pdf = Pdf::new(file, sizes);
        let pdf = if self == Self::Damaged {
            pdf.damaged()
        } else {
            pdf
        };
        Some(Preview::Pdf(Box::new(pdf)))
    }

    /// What comes of drawing this page of it, if anything yet.
    pub fn draw(self, page: &Page) -> Option<Came> {
        let is_first = page.ask().index() == 0;
        Some(match self {
            Self::Awaited => return None,
            Self::Slow if is_first => page.came(Err(PageError::TooSlow)),
            Self::Damaged if page.ask().index() == 1 => page.came(Err(PageError::Unreadable)),
            Self::Failed if is_first => {
                let why = "No such file or directory (os error 2)";
                page.came(Err(PageError::Failed(why.to_owned())))
            }
            _ => {
                let drawn = drawn(page.ask().pixels());
                let lacks_letters = self == Self::Lacking && is_first;
                let drawn = Drawn::new(page.ask().pixels(), drawn, lacks_letters);
                page.came(drawn.ok_or(PageError::Damaged))
            }
        })
    }
}

/// How large a page is, and its pixels.
type Sheet = ((u32, u32), Arc<[u8]>);

thread_local! {
    /// The last pages that were drawn, each by how large it is, so that a bench counts what showing them takes.
    static DRAWN: RefCell<Vec<Sheet>> = const { RefCell::new(Vec::new()) };
}

/// The page of this size, as it was drawn before where it was.
fn drawn(size: (u32, u32)) -> Arc<[u8]> {
    DRAWN.with_borrow_mut(|all| {
        if let Some((_, pixels)) = all.iter().find(|it| it.0 == size) {
            return Arc::clone(pixels);
        }
        all.truncate(3);
        let pixels: Arc<[u8]> = lines(size).into();
        all.insert(0, (size, Arc::clone(&pixels)));
        pixels
    })
}

/// A page of what might be lines of words, as gray bars, so that how sharp and how large it is can be seen.
fn lines((wide, high): (u32, u32)) -> Vec<u8> {
    let (wide, high) = (wide as usize, high as usize);
    let pitch = (high / 48).max(2);
    let margin = wide / 10;
    let row = |ends: usize| -> Vec<u8> {
        let shade = |x| if x >= margin && x < ends { 90 } else { 255 };
        (0..wide)
            .flat_map(|x| [shade(x), shade(x), shade(x), 255])
            .collect()
    };
    let (blank, whole, half) = (row(0), row(wide - margin), row(wide / 2));
    let mut pixels = Vec::with_capacity(blank.len() * high);
    for y in 0..high {
        let (line, within) = (y / pitch, y % pitch);
        let is_ink = (4..44).contains(&line) && within * 5 < pitch * 2;
        pixels.extend_from_slice(match line % 7 {
            _ if !is_ink || line % 7 == 6 => &blank,
            5 => &half,
            _ => &whole,
        });
    }
    pixels
}
