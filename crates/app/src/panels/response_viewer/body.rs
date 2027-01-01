use eframe::egui::{vec2, Align, Label, Layout, RichText, TextStyle, Ui};
use requestor_core::response::ResponseFormat;

use super::{lookup, protobuf, rows, tree};
use crate::response::{BodyLayout, ResponseView};
use crate::state::{Action, TabId};
use crate::widgets::{icon_button, layout_row, Icon, SyntaxPalette};

const COPY_HINT: &str = "Copy the body";
const SAVE_HINT: &str = "Save the body as shown here to a file";
const SAVE_EXAMPLE_HINT: &str =
    "Save as example: keep this request and response under the saved request";
const LOOKUP_ROW_WIDTH: f32 = 420.0;

#[derive(Clone, Copy)]
pub struct BodySource {
    pub tab: TabId,
    pub saved: bool,
}

pub fn show(ui: &mut Ui, view: &mut ResponseView, source: BodySource, actions: &mut Vec<Action>) {
    grpc_message(ui, view);
    let tree = shows_tree(view) && view.json_tree().is_some();
    if !view.is_protobuf() || view.is_inspectable() {
        toolbar(ui, view, source, tree, actions);
    }
    if view.is_protobuf() {
        protobuf::choice(ui, view, source.tab, actions);
    }
    ui.separator();
    if view.is_protobuf() && protobuf::guidance(ui, view) {
        return;
    }
    let format = view.format;
    if format == ResponseFormat::Binary {
        let font = TextStyle::Monospace.resolve(ui.style());
        let palette = SyntaxPalette::for_mode(ui.visuals().dark_mode);
        let notice = layout_row(view.display().row(0), format, &palette, &font);
        ui.add(Label::new(notice).selectable(true));
        return;
    }
    if tree {
        if let Some(root) = view.json_tree() {
            tree::show(ui, &root);
            return;
        }
    }
    rows::show(ui, view.searched_display(), format);
}

fn grpc_message(ui: &mut Ui, view: &ResponseView) {
    let Some(status) = view.grpc.as_ref().filter(|status| !status.is_ok()) else {
        return;
    };
    if !status.message.is_empty() {
        let text = RichText::new(&status.message).color(ui.visuals().error_fg_color);
        ui.add(Label::new(text).wrap().selectable(true));
    }
}

fn shows_tree(view: &ResponseView) -> bool {
    view.is_inspectable() && view.layout() == BodyLayout::Tree
}

fn layout_choice(ui: &mut Ui, view: &mut ResponseView) {
    if !view.format.has_layout() {
        return;
    }
    let selected = match (view.layout(), view.is_inspectable()) {
        (BodyLayout::Raw, _) if view.is_protobuf() => BodyLayout::Pretty,
        (BodyLayout::Tree, false) => BodyLayout::Pretty,
        (layout, _) => layout,
    };
    for choice in BodyLayout::ALL {
        let offered = match choice {
            BodyLayout::Pretty => true,
            BodyLayout::Raw => !view.is_protobuf(),
            BodyLayout::Tree => view.is_inspectable(),
        };
        if !offered {
            continue;
        }
        if ui
            .selectable_label(selected == choice, choice.label())
            .clicked()
        {
            view.set_layout(choice);
        }
    }
}

fn toolbar(
    ui: &mut Ui,
    view: &mut ResponseView,
    source: BodySource,
    tree: bool,
    actions: &mut Vec<Action>,
) {
    let mut fits_one_row = true;
    ui.horizontal(|ui| {
        layout_choice(ui, view);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            export_buttons(ui, view, source, actions);
            fits_one_row = ui.available_width() >= LOOKUP_ROW_WIDTH;
            if fits_one_row {
                lookup::show(ui, view, tree);
            }
        });
    });
    if !fits_one_row {
        let size = vec2(ui.available_width(), ui.spacing().interact_size.y);
        ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
            lookup::show(ui, view, tree);
        });
    }
}

fn export_buttons(
    ui: &mut Ui,
    view: &mut ResponseView,
    source: BodySource,
    actions: &mut Vec<Action>,
) {
    let BodySource { tab, saved } = source;
    if saved && icon_button(ui, Icon::Bookmark, SAVE_EXAMPLE_HINT).clicked() {
        actions.push(Action::SaveExample(tab));
    }
    if icon_button(ui, Icon::Import, SAVE_HINT).clicked() {
        actions.push(Action::ChooseResponseLocation(tab));
    }
    if icon_button(ui, Icon::Copy, COPY_HINT).clicked() {
        actions.push(Action::CopyText(view.display().text().to_string()));
    }
}

pub(super) fn digits(count: usize) -> usize {
    count.max(1).ilog10() as usize + 1
}

#[cfg(test)]
mod tests {
    use super::digits;

    #[test]
    fn gutter_width_follows_the_row_count() {
        assert_eq!(digits(0), 1);
        assert_eq!(digits(9), 1);
        assert_eq!(digits(10), 2);
        assert_eq!(digits(2000), 4);
    }
}
