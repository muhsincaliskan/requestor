use eframe::egui::{Color32, CornerRadius, Frame, Margin, RichText, Ui};

use super::readout::{ByteSize, ElapsedText};
use crate::response::ResponseView;
use crate::widgets::{status_color, text_width};

const TRUNCATED_LABEL: &str = "Truncated";
const TRUNCATED_HINT: &str = "The body exceeded the size limit and was cut off";
const SEPARATOR: &str = "·";
const BADGE_TINT: f32 = 0.16;
const BADGE_RADIUS: u8 = 10;
const BADGE_MARGIN: Margin = Margin::symmetric(8, 2);

pub fn show(ui: &mut Ui, view: &ResponseView) {
    let color = status_color(ui, view.status_class());
    badge(ui, &status_text(view), color);
    elapsed(ui, view);
    ui.weak(SEPARATOR);
    ui.label(ByteSize(view.size_bytes()).to_string());
    ui.weak(SEPARATOR);
    ui.weak(&view.version);
    if view.truncated {
        let warning = RichText::new(TRUNCATED_LABEL).color(ui.visuals().warn_fg_color);
        ui.label(warning).on_hover_text(TRUNCATED_HINT);
    }
}

pub fn width(ui: &Ui, view: &ResponseView) -> f32 {
    let mut parts = vec![
        status_text(view),
        ElapsedText(view.elapsed).to_string(),
        SEPARATOR.to_string(),
        ByteSize(view.size_bytes()).to_string(),
        SEPARATOR.to_string(),
        view.version.clone(),
    ];
    if view.truncated {
        parts.push(TRUNCATED_LABEL.to_string());
    }
    let gaps = parts.len() as f32 * ui.spacing().item_spacing.x;
    let texts: f32 = parts.iter().map(|part| text_width(ui, part)).sum();
    texts + gaps + BADGE_MARGIN.sum().x
}

fn status_text(view: &ResponseView) -> String {
    match &view.grpc {
        Some(status) => status.to_string(),
        None => format!("{} {}", view.status, view.reason)
            .trim()
            .to_string(),
    }
}

pub(super) fn badge(ui: &mut Ui, text: &str, color: Color32) {
    Frame::new()
        .fill(color.gamma_multiply(BADGE_TINT))
        .corner_radius(CornerRadius::same(BADGE_RADIUS))
        .inner_margin(BADGE_MARGIN)
        .show(ui, |ui| ui.label(RichText::new(text).color(color).strong()));
}

fn elapsed(ui: &mut Ui, view: &ResponseView) {
    let label = ui.label(ElapsedText(view.elapsed).to_string());
    if let Some(timing) = view.timing {
        label.on_hover_ui(|ui| {
            if let Some(dns) = timing.dns {
                ui.label(format!("DNS {}", ElapsedText(dns)));
            }
            if let Some(connect) = timing.connect {
                ui.label(format!("Connect + TLS {}", ElapsedText(connect)));
            }
            ui.label(format!(
                "First byte since send {}",
                ElapsedText(timing.first_byte)
            ));
            ui.label(format!("Download {}", ElapsedText(timing.download)));
        });
    }
}
