use eframe::egui::{Context, Id, Key, Modifiers, Rect, Response, Ui};

use super::completion::step_selection;
use super::popup::{draw_popup, PopupState, Suggestion};
use super::{indentation, VariableTextEdit};

impl VariableTextEdit<'_> {
    pub(super) fn handle_keys(&mut self, ui: &Ui, id: Id, state: &mut PopupState) -> bool {
        let ctx = ui.ctx();
        let focused = ctx.memory(|memory| memory.has_focus(id));
        let names = self.suggestions();
        let suggestion = match focused && !names.is_empty() {
            true => Suggestion::find(ctx, id, self.text, names),
            false => None,
        };
        let Some(suggestion) = suggestion else {
            state.dismissed_start = None;
            return focused && self.keep_indentation(ctx, id);
        };
        if state.dismissed_start == Some(suggestion.partial.start()) {
            return self.keep_indentation(ctx, id);
        }
        state.dismissed_start = None;
        state.selected = state.selected.min(suggestion.candidates.len() - 1);
        navigate(ctx, state, suggestion.candidates.len());
        if consume(ctx, Key::Escape) {
            state.dismissed_start = Some(suggestion.partial.start());
        }
        if consume(ctx, Key::Enter) || consume(ctx, Key::Tab) {
            suggestion.accept(ctx, id, self.text, state.selected);
            return true;
        }
        false
    }

    fn keep_indentation(&mut self, ctx: &Context, id: Id) -> bool {
        if self.rows.is_none() {
            return false;
        }
        !indentation::keep_on_enter(ctx, id, self.text)
            && indentation::step_back_on_closer(ctx, id, self.text)
    }

    pub(super) fn show_popup(
        &mut self,
        ctx: &Context,
        id: Id,
        response: &Response,
        anchor: Rect,
        state: &mut PopupState,
    ) -> bool {
        let names = self.suggestions();
        if names.is_empty() {
            return false;
        }
        let shown = response.has_focus() || state.visible;
        let suggestion = Suggestion::find(ctx, id, self.text, names);
        let Some(suggestion) = suggestion
            .filter(|found| shown && state.dismissed_start != Some(found.partial.start()))
        else {
            state.visible = false;
            return false;
        };
        state.selected = state.selected.min(suggestion.candidates.len() - 1);
        let (clicked, hovered) = draw_popup(ctx, id, anchor, &suggestion, state);
        state.visible = response.has_focus() || hovered;
        state.moved = false;
        let Some(index) = clicked else {
            return false;
        };
        suggestion.accept(ctx, id, self.text, index);
        ctx.memory_mut(|memory| memory.request_focus(id));
        state.visible = false;
        true
    }
}

fn consume(ctx: &Context, key: Key) -> bool {
    ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key))
}

fn navigate(ctx: &Context, state: &mut PopupState, len: usize) {
    for (key, forward) in [(Key::ArrowDown, true), (Key::ArrowUp, false)] {
        if consume(ctx, key) {
            state.selected = step_selection(state.selected, forward, len);
            state.moved = true;
        }
    }
}
