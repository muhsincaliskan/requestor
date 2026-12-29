use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

const DEFAULT_WINDOW_SIZE: [f32; 2] = [1280.0, 800.0];
const MIN_WINDOW_SIZE: [f32; 2] = [720.0, 480.0];
const MAX_WINDOW_SIZE: [f32; 2] = [16_384.0, 16_384.0];
const DEFAULT_SIDEBAR_WIDTH: f32 = 260.0;
const MIN_SIDEBAR_WIDTH: f32 = 180.0;
const MAX_SIDEBAR_WIDTH: f32 = 640.0;
const DEFAULT_REQUEST_SHARE: f32 = 0.5;
const MIN_REQUEST_SHARE: f32 = 0.1;
const MAX_REQUEST_SHARE: f32 = 0.9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneArrangement {
    Stacked,
    SideBySide,
}

impl PaneArrangement {
    pub fn of(two_pane_view: bool) -> Self {
        if two_pane_view {
            PaneArrangement::SideBySide
        } else {
            PaneArrangement::Stacked
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowLayout {
    window_size: [f32; 2],
    maximized: bool,
    sidebar_width: f32,
    stacked_request_share: f32,
    side_by_side_request_share: f32,
}

impl Default for WindowLayout {
    fn default() -> Self {
        WindowLayout {
            window_size: DEFAULT_WINDOW_SIZE,
            maximized: false,
            sidebar_width: DEFAULT_SIDEBAR_WIDTH,
            stacked_request_share: DEFAULT_REQUEST_SHARE,
            side_by_side_request_share: DEFAULT_REQUEST_SHARE,
        }
    }
}

impl WindowLayout {
    pub const MIN_WINDOW_SIZE: [f32; 2] = MIN_WINDOW_SIZE;
    pub const MIN_SIDEBAR_WIDTH: f32 = MIN_SIDEBAR_WIDTH;
    pub const MAX_SIDEBAR_WIDTH: f32 = MAX_SIDEBAR_WIDTH;

    pub fn or_default<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let stored = Value::deserialize(deserializer)?;
        Ok(serde_json::from_value(stored).unwrap_or_default())
    }

    pub fn is_default(&self) -> bool {
        *self == WindowLayout::default()
    }

    pub fn window_size(&self) -> [f32; 2] {
        [0, 1]
            .map(|axis| self.window_size[axis].clamp(MIN_WINDOW_SIZE[axis], MAX_WINDOW_SIZE[axis]))
    }

    pub fn is_maximized(&self) -> bool {
        self.maximized
    }

    pub fn remember_window(&mut self, size: [f32; 2], maximized: bool) -> bool {
        let before = self.clone();
        self.maximized = maximized;
        let usable = [0, 1]
            .iter()
            .all(|axis| size[*axis] >= MIN_WINDOW_SIZE[*axis]);
        if usable && !maximized {
            self.window_size = size.map(f32::round);
        }
        *self != before
    }

    pub fn sidebar_width(&self) -> f32 {
        self.sidebar_width
            .clamp(MIN_SIDEBAR_WIDTH, MAX_SIDEBAR_WIDTH)
    }

    pub fn remember_sidebar_width(&mut self, width: f32) -> bool {
        let width = width.clamp(MIN_SIDEBAR_WIDTH, MAX_SIDEBAR_WIDTH).round();
        std::mem::replace(&mut self.sidebar_width, width) != width
    }

    pub fn request_share(&self, arrangement: PaneArrangement) -> f32 {
        let share = match arrangement {
            PaneArrangement::Stacked => self.stacked_request_share,
            PaneArrangement::SideBySide => self.side_by_side_request_share,
        };
        share.clamp(MIN_REQUEST_SHARE, MAX_REQUEST_SHARE)
    }

    pub fn remember_request_share(&mut self, arrangement: PaneArrangement, share: f32) -> bool {
        if !share.is_finite() {
            return false;
        }
        let stored = match arrangement {
            PaneArrangement::Stacked => &mut self.stacked_request_share,
            PaneArrangement::SideBySide => &mut self.side_by_side_request_share,
        };
        let share = share.clamp(MIN_REQUEST_SHARE, MAX_REQUEST_SHARE);
        std::mem::replace(stored, share) != share
    }
}

#[cfg(test)]
mod tests {
    use super::{PaneArrangement, WindowLayout};
    use crate::workspace::Session;

    #[test]
    fn a_maximized_window_keeps_the_size_it_had_before() {
        let mut layout = WindowLayout::default();
        assert!(layout.remember_window([1500.4, 900.0], false));
        assert!(layout.remember_window([2560.0, 1400.0], true));
        assert!(layout.is_maximized());
        assert_eq!(layout.window_size(), [1500.0, 900.0]);
        assert!(!layout.remember_window([2560.0, 1400.0], true));
    }

    #[test]
    fn a_minimized_window_does_not_replace_the_size() {
        let mut layout = WindowLayout::default();
        assert!(!layout.remember_window([0.0, 0.0], false));
        assert_eq!(layout.window_size(), WindowLayout::default().window_size());
    }

    #[test]
    fn each_arrangement_remembers_its_own_share_within_limits() {
        let mut layout = WindowLayout::default();
        assert!(layout.remember_request_share(PaneArrangement::Stacked, 0.3));
        assert!(layout.remember_request_share(PaneArrangement::SideBySide, 5.0));
        assert!(!layout.remember_request_share(PaneArrangement::Stacked, f32::NAN));
        assert_eq!(layout.request_share(PaneArrangement::Stacked), 0.3);
        assert_eq!(layout.request_share(PaneArrangement::SideBySide), 0.9);
    }

    #[test]
    fn unusable_stored_values_are_brought_back_into_range() {
        let layout: WindowLayout = serde_json::from_str(
            r#"{"window_size":[10.0,10.0],"sidebar_width":1.0,"stacked_request_share":0.0}"#,
        )
        .unwrap();
        assert_eq!(layout.window_size(), WindowLayout::MIN_WINDOW_SIZE);
        assert_eq!(layout.sidebar_width(), WindowLayout::MIN_SIDEBAR_WIDTH);
        assert_eq!(layout.request_share(PaneArrangement::Stacked), 0.1);
        let huge: WindowLayout =
            serde_json::from_str(r#"{"window_size":[1e39,900.0],"sidebar_width":1e39}"#).unwrap();
        assert!(huge.window_size().iter().all(|side| side.is_finite()));
        assert_eq!(huge.sidebar_width(), WindowLayout::MAX_SIDEBAR_WIDTH);
    }

    #[test]
    fn an_unreadable_layout_does_not_lose_the_open_tabs() {
        let session: Session =
            serde_json::from_str(r#"{"tabs":[{"name":"Kept"}],"layout":{"sidebar_width":null}}"#)
                .unwrap();
        assert_eq!(session.tabs[0].name, "Kept");
        assert!(session.layout.is_default());
    }
}
