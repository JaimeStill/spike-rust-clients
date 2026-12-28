//! How wide a table's columns are, as CSS's automatic table layout has them, read from what is painted.

use crate::reading::usual;
use native_components::{Cap, Cell, Table, TableLaid, Theme};
use native_contract::{Driver, Mark, Watched};
use native_frame::App;
use native_interface::Control;
use native_surface::{Backend, Point, Rect};
use native_view::{Page, Ui};

on_each_backend!(
    a_table_s_columns_are_as_wide_as_their_words_or_as_the_room_has_it,
    keys_stand_beside_each_other_or_below_and_are_parted_only_where_one_has_no_room,
);

/// A table laid out within two bounds, and what came of it.
struct Sheet {
    theme: Theme,
    table: Table,
    least: f32,
    most: f32,
    laid: Option<TableLaid>,
}

impl App for Sheet {
    type Id = u8;
    type Command = u8;

    fn page(&self) -> Page<'_, u8, u8> {
        let mut page = Page::default();
        page.add(0, Control::button("Close", 0));
        page
    }

    fn run(&mut self, _command: u8, _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        ui.backend.fill(ui.window(), 0.0, self.theme.bg.base);
        let laid = self.table.lay(ui, &self.theme, self.least, self.most);
        self.table.show(ui, &self.theme, &laid, Point::ZERO);
        self.laid = Some(laid);
    }
}

const ROWS: [[&str; 2]; 3] = [
    ["Name", "What it does"],
    ["Contexts", "Shows or hides the contexts beside the page"],
    ["Help", "Lists the keys"],
];

/// A text of a cell as it is painted: how wide it is, and where each of its lines after the first starts.
struct Written {
    width: f32,
    starts: Vec<usize>,
}

/// How wide each column is, and what is painted in each cell, by its row and then its column.
fn columns<D: Driver<Sheet>>(least: f32, most: f32) -> (Vec<f32>, Vec<Vec<Written>>) {
    let words = |row: &[&str; 2]| row.map(str::to_owned).to_vec();
    let cells = |row| words(row).into_iter().map(Cell::Words).collect();
    let sheet = Sheet {
        theme: usual(false),
        table: Table {
            head: words(&ROWS[0]),
            rows: ROWS[1..].iter().map(cells).collect(),
            is_striped: false,
        },
        least,
        most,
        laid: None,
    };
    let mut window = D::open((900.0, 600.0), Watched::new(sheet));
    window.frame();
    let app = window.app();
    let written = |text: &str| {
        let mut texts = app.marks().iter().filter_map(|mark| match mark {
            Mark::Text(it) if it.text == text => Some(it),
            _ => None,
        });
        let it = texts.next().unwrap_or_else(|| panic!("no {text:?}"));
        let after = it.lines.iter().skip(1);
        Written {
            width: it.rect.width(),
            starts: after
                .filter_map(|line| Some(line.stops.first()?.0))
                .collect(),
        }
    };
    let rows = ROWS.iter().map(|row| row.map(written).into());
    let laid = app.app.laid.as_ref().unwrap_or_else(|| panic!("not shown"));
    let cells = laid.cells(Point::ZERO);
    (
        cells[0].iter().map(|it| it.width()).collect(),
        rows.collect(),
    )
}

fn a_table_s_columns_are_as_wide_as_their_words_or_as_the_room_has_it<D: Driver<Sheet>>() {
    let theme = usual(false);
    let around = 2.0 * theme.space.xs + theme.width.thin;
    let is_near = |one: f32, other: f32| (one - other).abs() < 0.1;
    // With room, each is as wide as the widest of its words, on one line.
    let (own, written) = columns::<D>(0.0, 900.0);
    for (at, width) in own.iter().enumerate() {
        let widest = written.iter().map(|row| row[at].width).fold(0.0, f32::max);
        assert!(is_near(*width, widest.ceil() + around), "{at}: {width}");
        assert!(written.iter().all(|row| row[at].starts.is_empty()), "{at}");
    }
    let whole: f32 = own.iter().sum();
    // At least as wide as asked, each with its share of what is over.
    let (wide, _) = columns::<D>(whole * 1.5, 900.0);
    for (wide, own) in wide.iter().zip(&own) {
        assert!(is_near(*wide, own * 1.5), "{wide} of {own}");
    }
    // With less room, it takes all there is and breaks its words between them, never in one.
    let most = whole * 0.6;
    let (less, written) = columns::<D>(0.0, most);
    assert!(is_near(less.iter().sum(), most), "{less:?} in {most}");
    let mut breaks = 0;
    for (row, texts) in written.iter().zip(ROWS) {
        for (cell, text) in row.iter().zip(texts) {
            for start in &cell.starts {
                assert_eq!(&text[start - 1..*start], " ", "{text:?} at {start}");
                breaks += 1;
            }
        }
    }
    assert!(breaks > 0, "nothing broke");
    // With no room for its longest words and the space around them, the space goes first.
    // The longest is "Contexts", all of the first column's; the second's is no longer.
    let longest = own[0] - around;
    let most = 2.0 * (longest + theme.width.thin) + 4.0 * theme.space.xs3;
    let (tight, written) = columns::<D>(0.0, most);
    assert!(
        tight.iter().sum::<f32>() <= most + 0.1,
        "{tight:?} in {most}"
    );
    for (row, texts) in written.iter().zip(ROWS) {
        for (cell, text) in row.iter().zip(texts) {
            let mut starts = cell.starts.iter();
            assert!(starts.all(|it| &text[it - 1..*it] == " "), "{text:?}");
        }
    }
    // With less than its longest words, it is still no wider than the room.
    let (least, _) = columns::<D>(0.0, 60.0);
    assert!(is_near(least.iter().sum(), 60.0), "{least:?}");
}

/// The names of keys as they are painted in a table this wide, each with its place, and where their cell is.
fn keys_in<D: Driver<Sheet>>(most: f32) -> (Vec<(String, Rect)>, Rect) {
    let cap = |name: &str, off: Option<&str>| Cap {
        name: name.to_owned(),
        off: off.map(str::to_owned),
    };
    let keys = vec![cap("Shift+H", Some("off")), cap("Alt+Home", None)];
    let sheet = Sheet {
        theme: usual(false),
        table: Table {
            head: vec!["K".to_owned(), "A".to_owned()],
            rows: vec![vec![Cell::Keys(keys), Cell::Words("Home".to_owned())]],
            is_striped: false,
        },
        least: 0.0,
        most,
        laid: None,
    };
    let mut window = D::open((900.0, 600.0), Watched::new(sheet));
    window.frame();
    let app = window.app();
    let laid = app.app.laid.as_ref().unwrap_or_else(|| panic!("not shown"));
    let cell = laid.cells(Point::ZERO)[1][0];
    let texts = app.marks().iter().filter_map(|mark| match mark {
        Mark::Text(it) if it.rect.left < cell.right && it.rect.top >= cell.top => {
            Some((it.text.clone(), it.rect))
        }
        _ => None,
    });
    (texts.collect(), cell)
}

fn keys_stand_beside_each_other_or_below_and_are_parted_only_where_one_has_no_room<
    D: Driver<Sheet>,
>() {
    let parted = ["Shift+", "H", "off", "Alt+", "Home"];
    let whole = ["Shift+H", "off", "Alt+Home"];
    // How many lines there are: all on one, the second key below the first, and then their parts.
    for (most, names, lines) in [
        (900.0, &whole[..], 1),
        (190.0, &whole, 2),
        (110.0, &parted, 4),
    ] {
        let (texts, cell) = keys_in::<D>(most);
        let found: Vec<_> = texts.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(found, names, "in {most}");
        let mut middles: Vec<_> = texts.iter().map(|(_, at)| at.center().y.round()).collect();
        middles.dedup_by(|a, b| (*a - *b).abs() < 3.0);
        assert_eq!(middles.len(), lines, "in {most}: {texts:?}");
        for (index, (name, at)) in texts.iter().enumerate() {
            let is_inside = at.left >= cell.left && at.right <= cell.right;
            let is_inside = is_inside && at.top >= cell.top && at.bottom <= cell.bottom;
            assert!(is_inside, "{name} at {at:?} in {cell:?}, in {most}");
            for (other, there) in &texts[index + 1..] {
                let both = at.cut(there);
                let is_beside = both.width() <= 0.0 || both.height() <= 0.0;
                assert!(is_beside, "{name} lies on {other}, in {most}");
            }
        }
    }
}
