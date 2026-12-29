use eframe::egui::{pos2, vec2, CentralPanel, Context, Event, Modifiers, PointerButton, Pos2};
use eframe::egui::{RawInput, Rect};
use requestor_core::workspace::{PaneArrangement, WindowLayout};

use super::RequestSplit;
use crate::state::Action;

const WIDTH: f32 = 1000.0;
const HEIGHT: f32 = 600.0;
const TOLERANCE: f32 = 0.02;

struct Window {
    ctx: Context,
    layout: WindowLayout,
    content_width: f32,
    changes: usize,
}

impl Window {
    fn new(content_width: f32) -> Self {
        let ctx = Context::default();
        crate::theme::install_fonts(&ctx);
        Window {
            ctx,
            layout: WindowLayout::default(),
            content_width,
            changes: 0,
        }
    }

    fn frame(&mut self, width: f32, events: Vec<Event>) -> f32 {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, HEIGHT))),
            events,
            ..RawInput::default()
        };
        let (layout, content_width) = (&mut self.layout, self.content_width);
        let mut actions = Vec::new();
        let mut split_width = 0.0;
        let mut output = self.ctx.run_ui(input, |ui| {
            let split = RequestSplit::new(PaneArrangement::SideBySide, layout, ui);
            let shown = split.panel(ui).show(ui, |ui| {
                ui.set_min_width(content_width);
                ui.take_available_space();
            });
            split_width = shown.response.rect.width();
            split.remember(ui, layout, shown.response.rect, &mut actions);
            CentralPanel::default().show(ui, |_| {});
        });
        output.textures_delta.clear();
        self.changes += actions
            .iter()
            .filter(|action| matches!(action, Action::LayoutChanged))
            .count();
        split_width
    }

    fn drag(&mut self, from: f32, to: f32) {
        let at = |x: f32| pos2(x, HEIGHT / 2.0);
        let button = |x: f32, pressed: bool| Event::PointerButton {
            pos: at(x),
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::default(),
        };
        self.frame(WIDTH, vec![Event::PointerMoved(at(from))]);
        self.frame(WIDTH, vec![button(from, true)]);
        for step in 1..=4 {
            let x = from + (to - from) * step as f32 / 4.0;
            self.frame(WIDTH, vec![Event::PointerMoved(at(x))]);
        }
        self.frame(WIDTH, vec![button(to, false)]);
    }
}

#[test]
fn the_split_keeps_its_share_when_the_window_grows() {
    let mut window = Window::new(0.0);
    window.frame(WIDTH, Vec::new());
    let wide = window.frame(WIDTH * 2.0, Vec::new());
    assert!((wide / (WIDTH * 2.0) - 0.5).abs() < TOLERANCE);
    assert_eq!(window.changes, 0);
}

#[test]
fn dragging_the_divider_remembers_the_share() {
    let mut window = Window::new(0.0);
    let start = window.frame(WIDTH, Vec::new());
    window.drag(start, 700.0);
    let share = window.layout.request_share(PaneArrangement::SideBySide);
    assert!((share - 0.7).abs() < TOLERANCE, "{share}");
    assert!(window.changes > 0);
    assert!((window.frame(WIDTH, Vec::new()) - 700.0).abs() < WIDTH * TOLERANCE);
}

#[test]
fn dragging_elsewhere_leaves_the_share_alone() {
    let mut window = Window::new(600.0);
    window.frame(WIDTH, Vec::new());
    window.drag(100.0, 300.0);
    let share = window.layout.request_share(PaneArrangement::SideBySide);
    assert_eq!(share, 0.5);
    assert_eq!(window.changes, 0);
}

#[test]
fn content_wider_than_the_share_widens_the_panel() {
    let mut window = Window::new(600.0);
    window.frame(WIDTH, Vec::new());
    assert!(window.frame(WIDTH, Vec::new()) >= 600.0);
}
