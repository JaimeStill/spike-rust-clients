//! Focus, driven by key events through Iced's simulator, without a display.
use iced::keyboard::{self, Key, Modifiers, key::Named};
use iced::{Event, Theme};
use iced_probe::app::{App, Message, Screen};
use iced_test::Simulator;
use iced_test::simulator::{press_key, release_key};

/// An app and its window. Each step rebuilds the view, as Iced's runtime does.
struct Window {
    app: App,
    ui: Option<Simulator<'static, Message>>,
}

impl Window {
    fn open(screen: Screen) -> Self {
        let app = App::new(screen, Theme::Light);
        let ui = Some(iced_test::simulator(Self::view(&app)));
        Self { app, ui }
    }

    /// The simulator can't let go of a view to change the app, so each view borrows a leaked copy.
    fn view(app: &App) -> iced::Element<'static, Message> {
        Box::leak(Box::new(app.clone())).view()
    }

    fn send(&mut self, event: Event) {
        let mut ui = self.ui.take().unwrap();
        ui.simulate([event]);
        for message in ui.drain().collect::<Vec<_>>() {
            self.app.update(message);
        }
        self.ui = Some(ui.rebuild(Self::view(&self.app)));
    }

    fn press(&mut self, key: Named) {
        self.send(press_key(Key::Named(key), None));
        self.send(release_key(Key::Named(key)));
    }

    fn press_with(&mut self, key: Named, with: Modifiers, repeats: bool) {
        let mut event = press_key(Key::Named(key), None);
        if let Event::Keyboard(keyboard::Event::KeyPressed {
            modifiers, repeat, ..
        }) = &mut event
        {
            *modifiers = with;
            *repeat = repeats;
        }
        self.send(event);
    }

    fn text(&mut self, text: &str) {
        for event in iced_test::simulator::typewrite(text) {
            self.send(event);
        }
    }
}

#[test]
fn enter_and_space_each_press_the_focused_button_once() {
    let mut window = Window::open(Screen::Main);
    window.press(Named::Tab);
    window.press(Named::Tab);
    window.press(Named::Enter);
    assert_eq!(window.app.count, 1);
    window.press(Named::Space);
    assert_eq!(window.app.count, 2);
    window.press_with(Named::Enter, Modifiers::empty(), true);
    window.press_with(Named::Enter, Modifiers::CTRL, false);
    assert_eq!(window.app.count, 2);
}

#[test]
fn tab_passes_the_disabled_button_and_reaches_the_links() {
    let mut window = Window::open(Screen::Main);
    for _ in 0..3 {
        window.press(Named::Tab);
    }
    window.text("a b");
    assert_eq!(window.app.message, "a b");
    window.press(Named::Tab);
    window.press(Named::Enter);
    assert_eq!(window.app.status, "Followed item:carrier");
    window.press(Named::Tab);
    window.press(Named::Enter);
    assert_eq!(window.app.status, "Followed item:customs");
}

#[test]
fn shift_tab_goes_around_to_the_last_control() {
    let mut window = Window::open(Screen::Main);
    window.press(Named::Tab);
    window.press_with(Named::Tab, Modifiers::SHIFT, false);
    window.press_with(Named::Tab, Modifiers::SHIFT, false);
    window.press(Named::Enter);
    assert_eq!(window.app.status, "Followed item:customs");
}

#[test]
fn the_dialog_keeps_focus_and_gives_it_back() {
    let mut window = Window::open(Screen::Main);
    window.press(Named::Tab);
    window.press(Named::Enter);
    assert!(window.app.open);
    window.text("a");
    for _ in 0..3 {
        window.press(Named::Tab);
    }
    window.text("b");
    for _ in 0..3 {
        window.press_with(Named::Tab, Modifiers::SHIFT, false);
    }
    window.text("c");
    assert_eq!(window.app.name, "abc");
    assert_eq!(window.app.message, "");
    window.press(Named::Escape);
    assert!(!window.app.open);
    window.press(Named::Space);
    assert!(
        window.app.open,
        "focus returned to the button that opened it"
    );
}

#[test]
fn holding_enter_opens_the_dialog_and_does_not_submit_it() {
    let mut window = Window::open(Screen::Main);
    window.press(Named::Tab);
    window.press_with(Named::Enter, Modifiers::empty(), false);
    window.press_with(Named::Enter, Modifiers::empty(), true);
    window.press_with(Named::Enter, Modifiers::empty(), true);
    assert!(window.app.open);
    window.send(release_key(Key::Named(Named::Enter)));
    window.press(Named::Enter);
    assert!(!window.app.open);
}
