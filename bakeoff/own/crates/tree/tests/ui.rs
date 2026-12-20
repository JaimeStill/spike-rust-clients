//! What any widget tree must do for the components and the program.
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use own_tree::widget::{
    AccessCtx, Axis, ChildrenIds, Code, EventCtx, Key, KeyState, KeyboardEvent, LayoutCtx, LenReq,
    Length, MeasureCtx, NamedKey, NewWidget, NoAction, Node, PaintCtx, Painter, Point,
    PropertiesMut, PropertiesRef, RegisterCtx, Role, Size, TextEvent, Widget, WidgetId, WidgetPod,
};
use own_tree::{Request, Ui};

/// Takes the focus, and reports each key it hears.
struct Stop;

impl Widget for Stop {
    type Action = String;

    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        if let TextEvent::Keyboard(key) = event
            && key.key != Key::Named(NamedKey::Tab)
        {
            let repeat = if key.repeat { " again" } else { "" };
            ctx.submit_action::<String>(format!("{:?}{repeat}", key.state));
        }
    }
    fn accepts_focus(&self) -> bool {
        true
    }
    fn register_children(&mut self, _: &mut RegisterCtx<'_>) {}
    fn measure(
        &mut self,
        _: &mut MeasureCtx<'_>,
        _: &PropertiesRef<'_>,
        _: Axis,
        _: LenReq,
        _: Option<Length>,
    ) -> Length {
        Length::px(10.0)
    }
    fn layout(&mut self, _: &mut LayoutCtx<'_>, _: &PropertiesRef<'_>, _: Size) {}
    fn paint(&mut self, _: &mut PaintCtx<'_>, _: &PropertiesRef<'_>, _: &mut Painter<'_>) {}
    fn accessibility_role(&self) -> Role {
        Role::Button
    }
    fn accessibility(&mut self, _: &mut AccessCtx<'_>, _: &PropertiesRef<'_>, _: &mut Node) {}
    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}

/// Holds its children, each 20 high.
struct Row(Vec<WidgetPod<Stop>>);

impl Widget for Row {
    type Action = NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        for child in &mut self.0 {
            ctx.register_child(child);
        }
    }
    fn measure(
        &mut self,
        _: &mut MeasureCtx<'_>,
        _: &PropertiesRef<'_>,
        _: Axis,
        _: LenReq,
        _: Option<Length>,
    ) -> Length {
        Length::px(100.0)
    }
    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _: &PropertiesRef<'_>, size: Size) {
        for (index, child) in self.0.iter_mut().enumerate() {
            ctx.run_layout(child, Size::new(size.width, 20.0));
            ctx.place_child(child, Point::new(0.0, 20.0 * index as f64));
        }
    }
    fn paint(&mut self, _: &mut PaintCtx<'_>, _: &PropertiesRef<'_>, _: &mut Painter<'_>) {}
    fn accessibility_role(&self) -> Role {
        Role::GenericContainer
    }
    fn accessibility(&mut self, _: &mut AccessCtx<'_>, _: &PropertiesRef<'_>, _: &mut Node) {}
    fn children_ids(&self) -> ChildrenIds {
        self.0.iter().map(WidgetPod::id).collect()
    }
}

fn row(count: usize) -> (NewWidget<Row>, Vec<WidgetId>) {
    let children: Vec<_> = (0..count).map(|_| Stop.prepare()).collect();
    let ids = children.iter().map(NewWidget::id).collect();
    let pods = children.into_iter().map(NewWidget::to_pod).collect();
    (Row(pods).prepare(), ids)
}

fn ui(count: usize) -> (Ui, WidgetId, Vec<WidgetId>) {
    let (row, ids) = row(count);
    let id = row.id();
    (Ui::new("test", row, (400, 300), 1.0), id, ids)
}

fn key(code: Code, key: Key, state: KeyState) -> KeyboardEvent {
    KeyboardEvent {
        code,
        key,
        state,
        ..Default::default()
    }
}

fn enter(state: KeyState) -> KeyboardEvent {
    key(Code::Enter, Key::Named(NamedKey::Enter), state)
}

fn again(event: KeyboardEvent) -> KeyboardEvent {
    KeyboardEvent {
        repeat: true,
        ..event
    }
}

fn tab(ui: &mut Ui) {
    for state in [KeyState::Down, KeyState::Up] {
        ui.key(key(Code::Tab, Key::Named(NamedKey::Tab), state));
    }
}

/// Which widgets heard what since the last call.
fn heard(ui: &mut Ui) -> Vec<(WidgetId, String)> {
    ui.requests()
        .into_iter()
        .filter_map(|request| match request {
            Request::Action(id, action) => {
                Some((id, format!("{action:?}").trim_matches('"').to_owned()))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn tab_goes_around_in_order() {
    let (mut ui, _, ids) = ui(3);
    for id in ids.iter().chain(&ids) {
        tab(&mut ui);
        assert_eq!(ui.focused(), Some(*id));
    }
    assert_eq!(ui.tab_order(), ids);
}

#[test]
fn a_held_key_tells_its_repeats() {
    let (mut ui, _, ids) = ui(2);
    ui.focus(ids[0]);
    ui.key(enter(KeyState::Down));
    ui.key(again(enter(KeyState::Down)));
    ui.key(enter(KeyState::Up));
    let expected = ["Down", "Down again", "Up"].map(|what| (ids[0], what.to_owned()));
    assert_eq!(heard(&mut ui), expected);
}

#[test]
fn a_press_that_moves_the_focus_is_spent() {
    let (mut ui, _, ids) = ui(2);
    ui.focus(ids[0]);
    ui.key(enter(KeyState::Down));
    ui.focus(ids[1]);
    ui.key(again(enter(KeyState::Down)));
    ui.key(enter(KeyState::Up));
    assert_eq!(heard(&mut ui), [(ids[0], "Down".to_owned())]);
    ui.key(enter(KeyState::Down));
    assert_eq!(heard(&mut ui), [(ids[1], "Down".to_owned())]);
}

#[test]
fn held_tab_goes_on_moving_the_focus() {
    let (mut ui, _, ids) = ui(3);
    let press = key(Code::Tab, Key::Named(NamedKey::Tab), KeyState::Down);
    ui.key(press.clone());
    ui.key(again(press.clone()));
    ui.key(again(press));
    assert_eq!(ui.focused(), Some(ids[2]));
}

#[test]
fn a_modal_keeps_the_keyboard_and_gives_it_back() {
    let (mut ui, _, ids) = ui(3);
    ui.focus(ids[1]);
    let (modal, inside) = row(2);
    ui.open_modal(modal, inside[0]);
    assert_eq!(ui.focused(), Some(inside[0]));
    for expected in [1, 0, 1] {
        tab(&mut ui);
        assert_eq!(ui.focused(), Some(inside[expected]));
    }
    ui.close_modal();
    assert_eq!(ui.focused(), Some(ids[1]));
    assert_eq!(ui.tab_order(), ids);
}

#[test]
fn the_focus_moves_on_when_its_widget_goes() {
    for (gone, next) in [(0, 1), (1, 2), (2, 1)] {
        let (mut ui, row, ids) = ui(3);
        ui.focus(ids[gone]);
        ui.edit::<Row, _>(row, |mut row| {
            let child = row.widget.0.remove(gone);
            row.ctx.remove_child(child);
        });
        assert_eq!(ui.focused(), Some(ids[next]));
    }
}

#[test]
fn the_focus_moves_on_when_what_opened_a_modal_goes() {
    let (mut ui, row_id, ids) = ui(3);
    ui.focus(ids[1]);
    let (modal, inside) = row(1);
    ui.open_modal(modal, inside[0]);
    ui.edit::<Row, _>(row_id, |mut row| {
        let child = row.widget.0.remove(1);
        row.ctx.remove_child(child);
    });
    ui.close_modal();
    assert_eq!(ui.focused(), Some(ids[2]));
}

#[test]
fn paste_is_asked_of_the_program() {
    let (mut ui, _, ids) = ui(1);
    ui.focus(ids[0]);
    ui.requests();
    let held = if cfg!(target_os = "macos") {
        own_tree::widget::Modifiers::META
    } else {
        own_tree::widget::Modifiers::CONTROL
    };
    ui.key(KeyboardEvent {
        modifiers: held,
        ..key(Code::KeyV, Key::Character("v".into()), KeyState::Down)
    });
    let requests = ui.requests();
    assert!(
        requests
            .iter()
            .any(|request| matches!(request, Request::Paste))
    );
    assert!(
        !requests
            .iter()
            .any(|request| matches!(request, Request::Action(..)))
    );
}

#[test]
fn the_window_is_named_to_accessibility_tools() {
    let (mut ui, _, ids) = ui(2);
    ui.describe(true);
    let update = ui.draw().1.unwrap();
    let root = update.tree.unwrap().root;
    let named = |id| update.nodes.iter().find(|(found, _)| *found == id).unwrap();
    assert_eq!(named(root).1.label(), Some("test"));
    assert_eq!(named(ids[1].into()).1.role(), Role::Button);
}
