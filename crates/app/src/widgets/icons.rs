mod page;
mod tree;

use std::f32::consts::PI;

use eframe::egui::{pos2, vec2, Painter, Pos2, Rect, Shape, Stroke, Vec2};

pub const ICON_STROKE_WIDTH: f32 = 1.5;
const HALF: f32 = 5.0;
const CROSS_HALF: f32 = 3.5;
const HEAD: f32 = 3.0;
const CHEVRON_HALF_WIDTH: f32 = 4.0;
const CHEVRON_HALF_HEIGHT: f32 = 2.0;
const POINTER_HALF_WIDTH: f32 = 2.0;
const POINTER_HALF_HEIGHT: f32 = 4.0;
const TRAY_DROP: f32 = 6.0;
const SORT_GAP: f32 = 3.5;
const DOT_RADIUS: f32 = 1.2;
const DOT_GAP: f32 = 4.0;
const EYE_HALF_WIDTH: f32 = 6.0;
const EYE_HALF_HEIGHT: f32 = 3.5;
const EYE_PUPIL_RADIUS: f32 = 1.6;
const EYE_SEGMENTS: usize = 12;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Add,
    Close,
    Previous,
    Next,
    Up,
    Down,
    Import,
    Save,
    Sort,
    More,
    Expand,
    Eye,
    EyeOff,
    Collection,
    Folder,
    Locate,
    CollapseAll,
    Search,
    Copy,
    Bookmark,
    Check,
    Alert,
}

impl Icon {
    pub const ALL: [Icon; 22] = [
        Icon::Add,
        Icon::Close,
        Icon::Previous,
        Icon::Next,
        Icon::Up,
        Icon::Down,
        Icon::Import,
        Icon::Save,
        Icon::Sort,
        Icon::More,
        Icon::Expand,
        Icon::Eye,
        Icon::EyeOff,
        Icon::Collection,
        Icon::Folder,
        Icon::Locate,
        Icon::CollapseAll,
        Icon::Search,
        Icon::Copy,
        Icon::Bookmark,
        Icon::Check,
        Icon::Alert,
    ];

    pub fn paint(self, painter: &Painter, center: Pos2, stroke: Stroke) {
        match self {
            Icon::Add => cross(painter, center, HALF, false, stroke),
            Icon::Close => cross(painter, center, CROSS_HALF, true, stroke),
            Icon::Previous => pointer(painter, center, -1.0, stroke),
            Icon::Next => pointer(painter, center, 1.0, stroke),
            Icon::Up => arrow(
                painter,
                center + vec2(0.0, HALF),
                center - vec2(0.0, HALF),
                stroke,
            ),
            Icon::Down => arrow(
                painter,
                center - vec2(0.0, HALF),
                center + vec2(0.0, HALF),
                stroke,
            ),
            Icon::Import => import(painter, center, stroke),
            Icon::Save => page::save(painter, center, stroke),
            Icon::Sort => sort(painter, center, stroke),
            Icon::More => dots(painter, center, stroke),
            Icon::Expand => chevron(painter, center, stroke),
            Icon::Eye => eye(painter, center, stroke, false),
            Icon::EyeOff => eye(painter, center, stroke, true),
            Icon::Collection => tree::collection(painter, center, stroke),
            Icon::Folder => tree::folder(painter, center, stroke),
            Icon::Locate => tree::locate(painter, center, stroke),
            Icon::CollapseAll => tree::collapse_all(painter, center, stroke),
            Icon::Search => tree::search(painter, center, stroke),
            Icon::Copy => page::copy(painter, center, stroke),
            Icon::Bookmark => page::bookmark(painter, center, stroke),
            Icon::Check => page::check(painter, center, stroke),
            Icon::Alert => page::alert(painter, center, stroke),
        }
    }

    pub fn paint_disclosure(painter: &Painter, center: Pos2, openness: f32, stroke: Stroke) {
        tree::disclosure(painter, center, openness, stroke);
    }
}

fn cross(painter: &Painter, center: Pos2, half: f32, diagonal: bool, stroke: Stroke) {
    let square = Rect::from_center_size(center, Vec2::splat(half * 2.0));
    if diagonal {
        painter.line_segment([square.left_top(), square.right_bottom()], stroke);
        painter.line_segment([square.right_top(), square.left_bottom()], stroke);
    } else {
        painter.line_segment([square.left_center(), square.right_center()], stroke);
        painter.line_segment([square.center_top(), square.center_bottom()], stroke);
    }
}

fn pointer(painter: &Painter, center: Pos2, direction: f32, stroke: Stroke) {
    let tip = center + vec2(POINTER_HALF_WIDTH * direction, 0.0);
    let back = center - vec2(POINTER_HALF_WIDTH * direction, 0.0);
    let points = vec![
        back - vec2(0.0, POINTER_HALF_HEIGHT),
        tip,
        back + vec2(0.0, POINTER_HALF_HEIGHT),
    ];
    painter.add(Shape::line(points, stroke));
}

fn arrow(painter: &Painter, from: Pos2, to: Pos2, stroke: Stroke) {
    painter.line_segment([from, to], stroke);
    let back = if to.y > from.y { -HEAD } else { HEAD };
    painter.line_segment([to, to + vec2(-HEAD, back)], stroke);
    painter.line_segment([to, to + vec2(HEAD, back)], stroke);
}

fn import(painter: &Painter, center: Pos2, stroke: Stroke) {
    let tip = center + vec2(0.0, HEAD);
    arrow(painter, tip - vec2(0.0, HALF * 2.0), tip, stroke);
    let floor = center.y + TRAY_DROP;
    painter.line_segment(
        [pos2(center.x - HALF, floor), pos2(center.x + HALF, floor)],
        stroke,
    );
}

fn sort(painter: &Painter, center: Pos2, stroke: Stroke) {
    let up = center - vec2(SORT_GAP, 0.0);
    let down = center + vec2(SORT_GAP, 0.0);
    arrow(painter, up + vec2(0.0, HALF), up - vec2(0.0, HALF), stroke);
    arrow(
        painter,
        down - vec2(0.0, HALF),
        down + vec2(0.0, HALF),
        stroke,
    );
}

fn dots(painter: &Painter, center: Pos2, stroke: Stroke) {
    for step in [-1.0, 0.0, 1.0] {
        painter.circle_filled(center + vec2(step * DOT_GAP, 0.0), DOT_RADIUS, stroke.color);
    }
}

fn chevron(painter: &Painter, center: Pos2, stroke: Stroke) {
    let points = vec![
        center + vec2(-CHEVRON_HALF_WIDTH, -CHEVRON_HALF_HEIGHT),
        center + vec2(0.0, CHEVRON_HALF_HEIGHT),
        center + vec2(CHEVRON_HALF_WIDTH, -CHEVRON_HALF_HEIGHT),
    ];
    painter.add(Shape::line(points, stroke));
}

fn eye(painter: &Painter, center: Pos2, stroke: Stroke, crossed: bool) {
    let outline: Vec<_> = (0..=EYE_SEGMENTS * 2)
        .map(|step| {
            let angle = PI * step as f32 / EYE_SEGMENTS as f32;
            center + vec2(EYE_HALF_WIDTH * angle.cos(), EYE_HALF_HEIGHT * angle.sin())
        })
        .collect();
    painter.add(Shape::closed_line(outline, stroke));
    painter.circle_filled(center, EYE_PUPIL_RADIUS, stroke.color);
    if crossed {
        let corner = Vec2::splat(EYE_HALF_WIDTH);
        painter.line_segment([center - corner, center + corner], stroke);
    }
}
