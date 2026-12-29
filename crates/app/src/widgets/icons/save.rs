use eframe::egui::{vec2, Painter, Pos2, Shape, Stroke};

const DISK_OUTLINE: [(f32, f32); 5] = [
    (-5.0, -5.0),
    (2.5, -5.0),
    (5.0, -2.5),
    (5.0, 5.0),
    (-5.0, 5.0),
];
const DISK_SHUTTER: [(f32, f32); 4] = [(-2.5, -5.0), (-2.5, -2.0), (1.5, -2.0), (1.5, -5.0)];
const DISK_LABEL: [(f32, f32); 4] = [(-2.8, 5.0), (-2.8, 1.0), (2.8, 1.0), (2.8, 5.0)];

pub(super) fn save(painter: &Painter, center: Pos2, stroke: Stroke) {
    let placed =
        |points: &[(f32, f32)]| points.iter().map(|(x, y)| center + vec2(*x, *y)).collect();
    painter.add(Shape::closed_line(placed(&DISK_OUTLINE), stroke));
    painter.add(Shape::line(placed(&DISK_SHUTTER), stroke));
    painter.add(Shape::line(placed(&DISK_LABEL), stroke));
}
