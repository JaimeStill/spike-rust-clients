//! How Iced's Markdown is drawn: its parser, its table and its layout, with our text in them.
use super::app::Message;
use super::prose::{Prose, Source};
use super::theme::{code, colors, scroll};
use iced::advanced::{text, widget::Widget};
use iced::widget::markdown::{self, Bullet, Catalog as _, HeadingLevel, Settings, Text, Uri};
use iced::widget::{column, container, row, scrollable};
use iced::{Border, Code, Element, Fill, Font, Renderer, Theme, font, padding};

/// Draws Markdown with text that can be selected across blocks.
pub struct Viewer {
    theme: Theme,
}

impl Viewer {
    /// Draws for a theme.
    pub fn new(theme: Theme) -> Self {
        Self { theme }
    }
}

/// The sizes the answer is drawn in.
pub fn settings() -> Settings {
    Settings::with_text_size(15)
}

fn prose(source: Source<'_>, settings: Settings) -> Prose<'_, Message> {
    Prose::new(
        source,
        settings.text_size,
        settings.line_height,
        Message::Link,
    )
}

/// The number before a list's item, without making a string for each drawing.
fn number(n: u64) -> &'static str {
    const NUMBERS: [&str; 20] = [
        "1.", "2.", "3.", "4.", "5.", "6.", "7.", "8.", "9.", "10.", "11.", "12.", "13.", "14.",
        "15.", "16.", "17.", "18.", "19.", "20.",
    ];
    let place = usize::try_from(n).unwrap_or(usize::MAX).wrapping_sub(1);
    NUMBERS.get(place).copied().unwrap_or("#.")
}

/// What a person sent.
pub fn sent(text: &str) -> Element<'_, Message> {
    container(prose(Source::Plain(text), settings()))
        .padding([8, 12])
        .style(|theme| container::Style {
            background: Some(colors(theme).row.into()),
            border: Border::default().rounded(8.0),
            ..container::Style::default()
        })
        ._boxed()
}

impl Viewer {
    fn list<'a>(
        &self,
        settings: Settings,
        bullets: &'a [Bullet],
        mark: impl Fn(usize, &Bullet) -> &'static str,
    ) -> impl Widget<Message, Theme, Renderer> + 'a {
        let inside = Settings {
            spacing: settings.spacing / 2.0,
            ..settings
        };
        column(bullets.iter().enumerate().map(|(i, bullet)| {
            let (Bullet::Point { items } | Bullet::Task { items, .. }) = bullet;
            row![
                container(prose(Source::Plain(mark(i, bullet)), settings).after(" ")).width(22),
                markdown::items(self, inside, items),
            ]
        }))
        .spacing(inside.spacing)
        .padding(padding::left(4))
    }
}

impl<'a> markdown::Viewer<'a, Message> for Viewer {
    fn theme(&self) -> &Theme {
        &self.theme
    }

    fn highlighter(&self) -> &dyn text::Highlighter<Code, Theme> {
        self.theme.highlighter()
    }

    fn on_link_click(url: Uri) -> Message {
        Message::Link(url)
    }

    fn heading(
        &self,
        settings: Settings,
        level: &'a HeadingLevel,
        text: &'a Text,
    ) -> impl Widget<Message, Theme, Renderer> + 'a {
        let size = match level {
            HeadingLevel::H1 => settings.h1_size,
            HeadingLevel::H2 => settings.h2_size,
            HeadingLevel::H3 => settings.h3_size,
            _ => settings.text_size,
        };
        let bold = Settings {
            font: Font {
                weight: font::Weight::Bold,
                ..settings.font
            },
            text_size: size,
            ..settings
        };
        let spans = text.spans(bold, &self.theme, self.highlighter_of());
        prose(Source::Spans(spans), bold)
    }

    fn paragraph(
        &self,
        settings: Settings,
        text: &Text,
    ) -> impl Widget<Message, Theme, Renderer> + 'a {
        let spans = text.spans(settings, &self.theme, self.highlighter_of());
        prose(Source::Spans(spans), settings)
    }

    fn code_block(
        &self,
        settings: Settings,
        _language: Option<&'a str>,
        code_text: &'a str,
        _lines: &'a [Text],
    ) -> impl Widget<Message, Theme, Renderer> + 'a {
        let small = Settings {
            text_size: settings.code_block_size,
            ..settings
        };
        let text = prose(Source::Plain(code_text.trim_end()), small).code(Font::MONOSPACE);
        let bar = scrollable::Scrollbar::new().width(6).scroller_width(6);
        container(
            scrollable(container(text).padding(padding::bottom(10)))
                .direction(scrollable::Direction::Horizontal(bar))
                .style(scroll),
        )
        .width(Fill)
        .padding(padding::all(12).bottom(4))
        .style(code)
    }

    fn unordered_list(
        &self,
        settings: Settings,
        bullets: &'a [Bullet],
    ) -> impl Widget<Message, Theme, Renderer> + 'a {
        self.list(settings, bullets, |_, bullet| match bullet {
            Bullet::Point { .. } => "\u{2022}",
            Bullet::Task { done: false, .. } => "\u{2610}",
            Bullet::Task { done: true, .. } => "\u{2611}",
        })
    }

    fn ordered_list(
        &self,
        settings: Settings,
        start: u64,
        bullets: &'a [Bullet],
    ) -> impl Widget<Message, Theme, Renderer> + 'a {
        self.list(settings, bullets, move |i, _| number(start + i as u64))
    }
}

impl Viewer {
    fn highlighter_of(&self) -> &dyn text::Highlighter<Code, Theme> {
        self.theme.highlighter()
    }
}
