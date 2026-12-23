use eframe::egui::{
    Align, Key, KeyboardShortcut, Label, Layout, Modifiers, TextEdit, TextStyle, Ui,
};
use requestor_core::response::ResponseFormat;

use super::readout::ByteSize;
use super::{json_filter, rows, tree};
use crate::response::{BodyDisplay, BodyLayout, BodySearch, ResponseView};
use crate::state::{Action, TabId};
use crate::widgets::variable_text_edit::FIELD_MARGIN;
use crate::widgets::{icon_button, layout_row, Icon, SyntaxPalette};

const COPY_LABEL: &str = "Copy";
const SAVE_LABEL: &str = "Save to file…";
const SAVE_HINT: &str = "Save the body as shown here to a file";
const FIND_HINT: &str = "Find";
const FIND_WIDTH: f32 = 180.0;
const READOUT_AND_FIND_WIDTH: f32 = 420.0;
const PREVIOUS_HINT: &str = "Previous match";
const NEXT_HINT: &str = "Next match";
const NO_MATCHES: &str = "No matches";
const FIND_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::F);

pub fn show(ui: &mut Ui, view: &mut ResponseView, tab: TabId, actions: &mut Vec<Action>) {
    let tree = shows_tree(view) && view.json_tree().is_some();
    toolbar(ui, view, tab, tree, actions);
    if view.is_inspectable() {
        json_filter::show(ui, view);
    }
    ui.separator();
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

fn shows_tree(view: &ResponseView) -> bool {
    view.is_inspectable() && view.layout() == BodyLayout::Tree
}

fn layout_choice(ui: &mut Ui, view: &mut ResponseView) {
    if !view.format.has_layout() {
        return;
    }
    let selected = match (view.layout(), view.is_inspectable()) {
        (BodyLayout::Tree, false) => BodyLayout::Pretty,
        (layout, _) => layout,
    };
    for choice in BodyLayout::ALL {
        if choice == BodyLayout::Tree && !view.is_inspectable() {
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

fn save_button(ui: &mut Ui, tab: TabId, actions: &mut Vec<Action>) {
    if ui.button(SAVE_LABEL).on_hover_text(SAVE_HINT).clicked() {
        actions.push(Action::ChooseResponseLocation(tab));
    }
}

fn toolbar(
    ui: &mut Ui,
    view: &mut ResponseView,
    tab: TabId,
    tree: bool,
    actions: &mut Vec<Action>,
) {
    let size = ByteSize(view.size_bytes());
    let mut fits_one_row = true;
    ui.horizontal(|ui| {
        layout_choice(ui, view);
        if ui.button(COPY_LABEL).clicked() {
            actions.push(Action::CopyText(view.display().text().to_string()));
        }
        save_button(ui, tab, actions);
        if tree {
            ui.weak(size.to_string());
            return;
        }
        fits_one_row = ui.available_width() >= READOUT_AND_FIND_WIDTH;
        if fits_one_row {
            readout_and_find(ui, view, size);
        }
    });
    if !fits_one_row {
        ui.horizontal(|ui| readout_and_find(ui, view, size));
    }
}

fn readout_and_find(ui: &mut Ui, view: &mut ResponseView, size: ByteSize) {
    let searchable = view.format != ResponseFormat::Binary;
    let BodyDisplay { buffer, search, .. } = view.searched_display();
    ui.weak(format!("{} lines · {size}", buffer.row_count()));
    if searchable {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            find_box(ui, search)
        });
    }
}

fn find_box(ui: &mut Ui, search: &mut BodySearch) {
    if icon_button(ui, Icon::Next, NEXT_HINT).clicked() {
        search.step(true);
    }
    if icon_button(ui, Icon::Previous, PREVIOUS_HINT).clicked() {
        search.step(false);
    }
    match search.position() {
        Some((_, 0)) => {
            ui.weak(NO_MATCHES);
        }
        Some((current, count)) => {
            ui.weak(format!("{current}/{count}"));
        }
        None => {}
    }
    let field = ui.add(
        TextEdit::singleline(&mut search.query)
            .hint_text(FIND_HINT)
            .margin(FIELD_MARGIN)
            .desired_width(FIND_WIDTH),
    );
    if ui.input_mut(|input| input.consume_shortcut(&FIND_SHORTCUT)) {
        field.request_focus();
    }
    let field = field.on_hover_text(ui.ctx().format_shortcut(&FIND_SHORTCUT));
    if field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
        search.step(!ui.input(|input| input.modifiers.shift));
        field.request_focus();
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
