use super::ResponseView;

const PATH_ROOT: char = '$';
const PATH_CONTINUATIONS: [char; 2] = ['.', '['];

impl ResponseView {
    pub fn lookup_text(&self) -> &str {
        if self.is_filtering_by_path() {
            self.inspection.filter_text()
        } else {
            &self.search.query
        }
    }

    pub fn is_filtering_by_path(&self) -> bool {
        self.is_inspectable() && !self.inspection.filter_text().is_empty()
    }

    pub fn look_up(&mut self, text: String) {
        if !self.is_inspectable() {
            self.search.query = text;
        } else if is_path(&text) {
            self.search.query.clear();
            self.set_filter(text);
        } else {
            self.set_filter(String::new());
            self.search.query = text;
        }
    }
}

fn is_path(text: &str) -> bool {
    text.trim()
        .strip_prefix(PATH_ROOT)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(PATH_CONTINUATIONS))
}

#[cfg(test)]
mod tests {
    use super::is_path;

    #[test]
    fn only_a_root_followed_by_a_step_is_a_path() {
        for path in ["$", "$.a", " $[0]", "$..id"] {
            assert!(is_path(path), "{path}");
        }
        for text in ["", "a", "$ref", "$5", "a.$"] {
            assert!(!is_path(text), "{text}");
        }
    }
}
