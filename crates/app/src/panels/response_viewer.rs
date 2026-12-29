mod body;
mod changes;
mod checks;
mod cookie;
mod events;
mod header;
mod lists;
mod lookup;
mod readout;
mod row_menu;
mod row_selection;
mod rows;
mod socket;
mod status;
mod tree;
mod waiting;

use eframe::egui::{Label, RichText, Ui};

use crate::response::ResponseView;
use crate::shortcuts;
use crate::state::{Action, AppState, Exchange, ResponseSection, TabId};

use body::BodySource;
use waiting::Waiting;

const IDLE_HINT: &str = "Send the request to see a response";
const OUTDATED_OPACITY: f32 = 0.45;
const IDLE_TOP_SHARE: f32 = 0.35;

pub fn show(ui: &mut Ui, state: &mut AppState, tab: TabId, actions: &mut Vec<Action>) {
    let Some(open) = state.tab_mut(tab) else {
        return;
    };
    let section = open.response_section;
    let source = BodySource {
        tab,
        saved: open.binding.is_some(),
    };
    let mut chosen = section;
    match &mut open.exchange {
        Exchange::Idle => idle(ui),
        Exchange::Sending {
            job,
            live,
            previous,
            ..
        } => {
            let waiting = Waiting::of(ui, tab, *job);
            match (live, previous) {
                (Some(stream), _) => waiting.receiving(ui, stream.log(), actions),
                (None, Some(view)) => {
                    completed(ui, view, source, &mut chosen, Some(waiting), actions);
                }
                (None, None) => waiting.first_response(ui),
            }
        }
        Exchange::Failed(reason) => failed(ui, reason),
        Exchange::Completed(view) => completed(ui, view, source, &mut chosen, None, actions),
        Exchange::Socket(session) => {
            socket::show(ui, tab, session, &mut open.message_draft, actions);
        }
    }
    open.response_section = chosen;
}

fn idle(ui: &mut Ui) {
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() * IDLE_TOP_SHARE);
        ui.weak(IDLE_HINT);
        if let Some(send) = shortcuts::ALL.first() {
            ui.weak(send.keys_text(ui.ctx()));
        }
    });
}

fn failed(ui: &mut Ui, reason: &str) {
    let message = RichText::new(reason).color(ui.visuals().error_fg_color);
    ui.add(Label::new(message).selectable(true));
}

fn completed(
    ui: &mut Ui,
    view: &mut ResponseView,
    source: BodySource,
    section: &mut ResponseSection,
    waiting: Option<Waiting>,
    actions: &mut Vec<Action>,
) {
    if header::section_label(*section, view).is_none() {
        *section = ResponseSection::Body;
    }
    header::show(ui, view, section, waiting.as_ref());
    let edge = ui.separator().rect;
    if let Some(waiting) = &waiting {
        waiting.progress_line(ui, edge);
    }
    let outdated = waiting.is_some_and(|waiting| waiting.is_noticeable());
    ui.scope(|ui| {
        if outdated {
            ui.multiply_opacity(OUTDATED_OPACITY);
        }
        match *section {
            ResponseSection::Body => body::show(ui, view, source, actions),
            ResponseSection::Headers => lists::headers(ui, view, actions),
            ResponseSection::Cookies => lists::cookies(ui, view, actions),
            ResponseSection::Tests => checks::show(ui, view),
            ResponseSection::Changes => changes::show(ui, view),
            ResponseSection::Events => events::list(ui, view.events(), actions),
        }
    });
}
