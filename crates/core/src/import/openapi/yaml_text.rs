const VERSION_KEYS: [&str; 2] = ["openapi", "swagger"];
const PREAMBLE_MARKS: [&str; 3] = ["#", "---", "%"];
const KEY_SEPARATOR: char = ':';
const QUOTES: [char; 2] = ['"', '\''];

pub fn is_yaml(text: &str) -> bool {
    let Some(first_content) = text
        .lines()
        .find(|line| !line.trim().is_empty() && !is_preamble(line))
    else {
        return false;
    };
    let indent = first_content.len() - first_content.trim_start().len();
    let mut top_level_keys = text
        .lines()
        .filter_map(|line| top_level_key(line.strip_prefix(&first_content[..indent])?));
    top_level_key(&first_content[indent..]).is_some()
        && top_level_keys.any(|key| VERSION_KEYS.contains(&key))
}

fn is_preamble(line: &str) -> bool {
    let line = line.trim_start();
    PREAMBLE_MARKS.iter().any(|mark| line.starts_with(mark))
}

fn top_level_key(line: &str) -> Option<&str> {
    let (key, rest) = line.split_once(KEY_SEPARATOR)?;
    let ends_key = rest.is_empty() || rest.starts_with(char::is_whitespace);
    (ends_key && !key.contains(char::is_whitespace)).then(|| key.trim_matches(QUOTES))
}

#[cfg(test)]
mod tests {
    use super::is_yaml;

    #[test]
    fn the_version_key_may_follow_comments_and_other_keys() {
        for text in [
            "openapi: 3.0.0",
            "# Shop\n---\ninfo:\n  title: x\nopenapi: 3.1.0",
            "%YAML 1.2\n---\n'openapi': 3.0.0",
            "swagger: '2.0'\r\ninfo:\r\n",
            "\n  info:\n    title: x\n  openapi: 3.0.0",
        ] {
            assert!(is_yaml(text), "{text}");
        }
    }

    #[test]
    fn requests_and_nested_version_keys_are_not_openapi() {
        for text in [
            "POST http://h/x HTTP/1.1\nContent-Type: application/yaml\n\nopenapi: 3.0.0",
            "name: x\nspec:\n  openapi: 3.0.0",
            "just some words",
        ] {
            assert!(!is_yaml(text), "{text}");
        }
    }
}
