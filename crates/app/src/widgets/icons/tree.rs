use eframe::egui::{lerp, vec2, Painter, Pos2, Shape, Stroke, Vec2};

const DISCLOSURE_POINTS: [(f32, f32); 3] = [(-1.75, -3.5), (1.75, 0.0), (-1.75, 3.5)];
const BOX_OUTLINE: [(f32, f32); 6] = [
    (0.0, -5.8),
    (5.5, -3.0),
    (5.5, 3.0),
    (0.0, 5.8),
    (-5.5, 3.0),
    (-5.5, -3.0),
];
const BOX_TOP: [(f32, f32); 3] = [(-5.5, -3.0), (0.0, -0.2), (5.5, -3.0)];
const BOX_EDGE: [(f32, f32); 2] = [(0.0, -0.2), (0.0, 5.8)];
const FOLDER_OUTLINE: [(f32, f32); 6] = [
    (-6.0, -4.8),
    (-1.8, -4.8),
    (-0.3, -3.2),
    (6.0, -3.2),
    (6.0, 4.8),
    (-6.0, 4.8),
];
const TARGET_RADIUS: f32 = 4.0;
const TARGET_REACH: f32 = 6.5;
const TARGET_INNER: f32 = 3.0;
const FOLD_HALF_WIDTH: f32 = 3.5;
const FOLD_NEAR: f32 = 2.0;
const FOLD_FAR: f32 = 5.5;
const LENS_CENTER: (f32, f32) = (-1.0, -1.0);
const LENS_RADIUS: f32 = 4.0;
const LENS_HANDLE: [(f32, f32); 2] = [(2.0, 2.0), (5.2, 5.2)];

fn placed(center: Pos2, points: &[(f32, f32)]) -> Vec<Pos2> {
    points.iter().map(|(x, y)| center + vec2(*x, *y)).collect()
}

pub(super) fn disclosure(painter: &Painter, center: Pos2, openness: f32, stroke: Stroke) {
    let turn = Vec2::angled(lerp(0.0..=std::f32::consts::FRAC_PI_2, openness));
    let points = DISCLOSURE_POINTS
        .iter()
        .map(|(x, y)| center + vec2(turn.x * x - turn.y * y, turn.y * x + turn.x * y))
        .collect();
    painter.add(Shape::line(points, stroke));
}

pub(super) fn collection(painter: &Painter, center: Pos2, stroke: Stroke) {
    painter.add(Shape::closed_line(placed(center, &BOX_OUTLINE), stroke));
    painter.add(Shape::line(placed(center, &BOX_TOP), stroke));
    painter.add(Shape::line(placed(center, &BOX_EDGE), stroke));
}

pub(super) fn folder(painter: &Painter, center: Pos2, stroke: Stroke) {
    painter.add(Shape::closed_line(placed(center, &FOLDER_OUTLINE), stroke));
}

pub(super) fn locate(painter: &Painter, center: Pos2, stroke: Stroke) {
    painter.circle_stroke(center, TARGET_RADIUS, stroke);
    for direction in [Vec2::UP, Vec2::DOWN, Vec2::LEFT, Vec2::RIGHT] {
        let from = center + direction * TARGET_INNER;
        painter.line_segment([from, center + direction * TARGET_REACH], stroke);
    }
}

pub(super) fn collapse_all(painter: &Painter, center: Pos2, stroke: Stroke) {
    for side in [-1.0, 1.0] {
        let points = [
            (-FOLD_HALF_WIDTH, side * FOLD_FAR),
            (0.0, side * FOLD_NEAR),
            (FOLD_HALF_WIDTH, side * FOLD_FAR),
        ];
        painter.add(Shape::line(placed(center, &points), stroke));
    }
}

pub(super) fn search(painter: &Painter, center: Pos2, stroke: Stroke) {
    let lens = center + vec2(LENS_CENTER.0, LENS_CENTER.1);
    painter.circle_stroke(lens, LENS_RADIUS, stroke);
    painter.add(Shape::line(placed(center, &LENS_HANDLE), stroke));
}
