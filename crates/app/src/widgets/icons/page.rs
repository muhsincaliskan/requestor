use eframe::egui::{vec2, Painter, Pos2, Shape, Stroke};

const DISK_OUTLINE: [(f32, f32); 5] = [
    (-5.0, -5.0),
    (2.5, -5.0),
    (5.0, -2.5),
    (5.0, 5.0),
    (-5.0, 5.0),
];
const DISK_SHUTTER: [(f32, f32); 4] = [(-2.5, -5.0), (-2.5, -2.0), (1.5, -2.0), (1.5, -5.0)];
const SHEET: [(f32, f32); 4] = [(-2.0, -2.0), (5.5, -2.0), (5.5, 5.5), (-2.0, 5.5)];
const SHEET_BEHIND: [(f32, f32); 5] = [
    (-3.0, 2.0),
    (-5.5, 2.0),
    (-5.5, -5.5),
    (2.0, -5.5),
    (2.0, -3.0),
];
const RIBBON: [(f32, f32); 5] = [
    (-3.8, -5.5),
    (3.8, -5.5),
    (3.8, 5.5),
    (0.0, 2.2),
    (-3.8, 5.5),
];
const DISK_LABEL: [(f32, f32); 4] = [(-2.8, 5.0), (-2.8, 1.0), (2.8, 1.0), (2.8, 5.0)];

const TICK: [(f32, f32); 3] = [(-5.0, 0.5), (-1.5, 4.0), (5.0, -4.0)];
const ALERT_STEM: [(f32, f32); 2] = [(0.0, -5.5), (0.0, 1.5)];
const ALERT_DOT_DROP: f32 = 5.0;
const ALERT_DOT_RADIUS: f32 = 1.2;

fn placed(center: Pos2, points: &[(f32, f32)]) -> Vec<Pos2> {
    points.iter().map(|(x, y)| center + vec2(*x, *y)).collect()
}

pub(super) fn save(painter: &Painter, center: Pos2, stroke: Stroke) {
    painter.add(Shape::closed_line(placed(center, &DISK_OUTLINE), stroke));
    painter.add(Shape::line(placed(center, &DISK_SHUTTER), stroke));
    painter.add(Shape::line(placed(center, &DISK_LABEL), stroke));
}

pub(super) fn copy(painter: &Painter, center: Pos2, stroke: Stroke) {
    painter.add(Shape::closed_line(placed(center, &SHEET), stroke));
    painter.add(Shape::line(placed(center, &SHEET_BEHIND), stroke));
}

pub(super) fn bookmark(painter: &Painter, center: Pos2, stroke: Stroke) {
    painter.add(Shape::closed_line(placed(center, &RIBBON), stroke));
}

pub(super) fn check(painter: &Painter, center: Pos2, stroke: Stroke) {
    painter.add(Shape::line(placed(center, &TICK), stroke));
}

pub(super) fn alert(painter: &Painter, center: Pos2, stroke: Stroke) {
    painter.add(Shape::line(placed(center, &ALERT_STEM), stroke));
    painter.circle_filled(
        center + vec2(0.0, ALERT_DOT_DROP),
        ALERT_DOT_RADIUS,
        stroke.color,
    );
}
