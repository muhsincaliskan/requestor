use std::path::PathBuf;

use super::examples::ExampleRef;
use super::exchange::Exchange;
use super::tab::TabId;
use super::{Action, AppState, Effect};
use crate::response::{ResponseFile, ResponseView};

const SAVED_TO: &str = "Saved the response to";
const SAVED_CUT_OFF: &str =
    "The body exceeded the size limit, so only the received part is saved to";

impl AppState {
    pub(super) fn dispatch_response_file_action(
        &mut self,
        action: Action,
        effects: &mut Vec<Effect>,
    ) {
        match action {
            Action::ChooseResponseLocation(tab) => {
                effects.extend(self.response_file(tab).map(Effect::PickResponseLocation))
            }
            Action::ChooseExampleResponseLocation(example) => effects.extend(
                self.example_response_file(&example)
                    .map(Effect::PickResponseLocation),
            ),
            Action::WriteResponse { path, file } => self.write_response(path, file, effects),
            other => self.dispatch_library_action(other, effects),
        }
    }

    fn response_file(&mut self, tab: TabId) -> Option<ResponseFile> {
        let tab = self.tab_mut(tab)?;
        match &mut tab.exchange {
            Exchange::Completed(view) => Some(view.file_named_after(&tab.draft.name)),
            _ => None,
        }
    }

    fn example_response_file(&self, reference: &ExampleRef) -> Option<ResponseFile> {
        let (item, example) = self.stored_example(reference)?;
        let detect_format = self.interface().response_format_detection;
        Some(
            ResponseView::from_response(example.to_response(), detect_format)
                .file_named_after(&example.title_under(item.display_name())),
        )
    }

    fn write_response(&mut self, path: PathBuf, file: ResponseFile, effects: &mut Vec<Effect>) {
        if file.truncated {
            self.warn(format!("{SAVED_CUT_OFF} {}", path.display()));
        } else {
            self.inform(format!("{SAVED_TO} {}", path.display()));
        }
        effects.push(Effect::WriteResponse { path, file });
    }
}
