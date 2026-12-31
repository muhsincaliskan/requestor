use eframe::egui::{Align, Layout, RichText, Ui};

use super::status;
use super::waiting::Waiting;
use crate::response::ResponseView;
use crate::state::ResponseSection;

pub fn show(
    ui: &mut Ui,
    view: &ResponseView,
    section: &mut ResponseSection,
    waiting: Option<&Waiting>,
) {
    let readout_width = status::width(ui, view);
    let mut fits_one_row = true;
    ui.horizontal(|ui| {
        for candidate in ResponseSection::ALL {
            if let Some(label) = section_text(ui, candidate, view) {
                ui.selectable_value(section, candidate, label);
            }
        }
        let room = ui.available_width() - readout_width;
        fits_one_row = room >= 0.0;
        if fits_one_row {
            ui.add_space(room);
            readout(ui, view, waiting);
        }
    });
    if !fits_one_row {
        ui.horizontal(|ui| readout(ui, view, waiting));
    }
}

fn readout(ui: &mut Ui, view: &ResponseView, waiting: Option<&Waiting>) {
    match waiting.filter(|waiting| waiting.is_noticeable()) {
        Some(waiting) => {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                waiting.elapsed_label(ui);
            });
        }
        None => status::show(ui, view),
    }
}

fn section_text(ui: &Ui, section: ResponseSection, view: &ResponseView) -> Option<RichText> {
    let text = RichText::new(section_label(section, view)?);
    let failed = section == ResponseSection::Tests && view.has_failed_checks();
    Some(if failed {
        text.color(ui.visuals().error_fg_color)
    } else {
        text
    })
}

pub fn section_label(section: ResponseSection, view: &ResponseView) -> Option<String> {
    let label = section.label();
    match section {
        ResponseSection::Body => Some(label.to_string()),
        ResponseSection::Headers => Some(format!("{label} ({})", view.headers.len())),
        ResponseSection::Cookies => Some(format!("{label} ({})", view.cookies().count())),
        ResponseSection::Tests => view.report.as_ref().map(|report| {
            format!(
                "{label} ({}/{})",
                report.passed_count(),
                report.checks.len()
            )
        }),
        ResponseSection::Changes => view.has_previous().then(|| label.to_string()),
        ResponseSection::Events => view
            .events()
            .map(|log| format!("{label} ({})", log.total())),
    }
}
