use eframe::egui::{Context, ViewportInfo};
use requestor_core::workspace::WindowLayout;

const WINDOW_STATE_IS_LIVE: bool = !cfg!(target_os = "macos");

pub fn remember(ctx: &Context, layout: &mut WindowLayout) -> bool {
    let size = ctx.content_rect().size() * ctx.zoom_factor();
    ctx.input(|input| remember_viewport(input.viewport(), size.into(), layout))
}

fn remember_viewport(viewport: &ViewportInfo, size: [f32; 2], layout: &mut WindowLayout) -> bool {
    let is_live = |state: Option<bool>| WINDOW_STATE_IS_LIVE && state == Some(true);
    if viewport.fullscreen == Some(true) || is_live(viewport.minimized) {
        return false;
    }
    let maximized = is_live(viewport.maximized);
    layout.remember_window(size, maximized)
}

#[cfg(test)]
mod tests {
    use eframe::egui::ViewportInfo;
    use requestor_core::workspace::WindowLayout;

    use super::{remember_viewport, WINDOW_STATE_IS_LIVE};

    const SIZE: [f32; 2] = [1100.0, 700.0];

    #[test]
    fn a_fullscreen_window_is_not_remembered() {
        let mut layout = WindowLayout::default();
        let fullscreen = ViewportInfo {
            fullscreen: Some(true),
            ..ViewportInfo::default()
        };
        assert!(!remember_viewport(&fullscreen, SIZE, &mut layout));
        assert!(layout.is_default());
    }

    #[test]
    fn a_maximized_state_that_can_go_stale_is_ignored() {
        let mut layout = WindowLayout::default();
        let maximized = ViewportInfo {
            maximized: Some(true),
            ..ViewportInfo::default()
        };
        assert!(remember_viewport(&maximized, SIZE, &mut layout));
        assert_eq!(layout.is_maximized(), WINDOW_STATE_IS_LIVE);
        assert_eq!(layout.window_size() == SIZE, !WINDOW_STATE_IS_LIVE);
    }
}
