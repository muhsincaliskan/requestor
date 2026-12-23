const UNSAFE_CHARACTERS: [char; 9] = ['/', '\\', ':', '*', '?', '"', '<', '>', '|'];
const REPLACEMENT: &str = "_";

pub fn safe_stem(name: &str) -> String {
    name.replace(UNSAFE_CHARACTERS, REPLACEMENT)
        .replace(char::is_control, REPLACEMENT)
}

#[cfg(test)]
mod tests {
    use super::safe_stem;

    #[test]
    fn characters_that_file_systems_refuse_are_replaced() {
        assert_eq!(safe_stem("api/users: all?"), "api_users_ all_");
        assert_eq!(safe_stem("two\nlines"), "two_lines");
        assert_eq!(safe_stem("list › 200 OK"), "list › 200 OK");
    }
}
