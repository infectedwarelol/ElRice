pub fn top_level_field(document: &str, key: &str) -> Option<String> {
    let bytes = document.as_bytes();
    let mut index = skip_whitespace(bytes, 0);
    if bytes.get(index) != Some(&b'{') {
        return None;
    }
    index += 1;
    loop {
        index = skip_whitespace(bytes, index);
        match bytes.get(index)? {
            b'}' => return None,
            b',' => {
                index += 1;
                continue;
            }
            b'"' => {}
            _ => return None,
        }
        let (name, after_name) = parse_string(document, index)?;
        index = skip_whitespace(bytes, after_name);
        if bytes.get(index) != Some(&b':') {
            return None;
        }
        index = skip_whitespace(bytes, index + 1);
        let value_end = skip_value(bytes, index)?;
        if name == key {
            let raw = document[index..value_end].trim();
            return if raw.starts_with('"') {
                parse_string(document, index).map(|(value, _)| value)
            } else if raw.is_empty() || raw == "null" {
                None
            } else {
                Some(raw.to_owned())
            };
        }
        index = value_end;
    }
}

fn skip_whitespace(bytes: &[u8], mut index: usize) -> usize {
    while bytes.get(index).is_some_and(u8::is_ascii_whitespace) {
        index += 1;
    }
    index
}

fn parse_string(document: &str, start: usize) -> Option<(String, usize)> {
    let body_start = start + 1;
    let mut value = String::new();
    let mut characters = document.get(body_start..)?.char_indices();
    while let Some((offset, character)) = characters.next() {
        match character {
            '"' => return Some((value, body_start + offset + 1)),
            '\\' => {
                let (_, escaped) = characters.next()?;
                match escaped {
                    'n' => value.push('\n'),
                    't' => value.push('\t'),
                    'r' => value.push('\r'),
                    'b' => value.push('\u{8}'),
                    'f' => value.push('\u{c}'),
                    'u' => {
                        let mut code = 0u32;
                        for _ in 0..4 {
                            let (_, digit) = characters.next()?;
                            code = code * 16 + digit.to_digit(16)?;
                        }
                        value.push(char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER));
                    }
                    other => value.push(other),
                }
            }
            other => value.push(other),
        }
    }
    None
}

fn skip_value(bytes: &[u8], start: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    let mut index = start;
    while let Some(&byte) = bytes.get(index) {
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
                if depth == 0 {
                    return Some(index + 1);
                }
            }
        } else {
            match byte {
                b'"' => in_string = true,
                b'{' | b'[' => depth += 1,
                b'}' | b']' => {
                    if depth == 0 {
                        return Some(index);
                    }
                    depth -= 1;
                    if depth == 0 {
                        return Some(index + 1);
                    }
                }
                b',' if depth == 0 => return Some(index),
                _ => {}
            }
        }
        index += 1;
    }
    (depth == 0 && !in_string && index > start).then_some(index)
}

#[cfg(test)]
mod tests {
    use super::top_level_field;

    const EXTENSION_INFO: &str = r#"{
        "uuid": "blur-my-shell@aunetx",
        "description": "Adds a \"version\": 1 blur",
        "shell_version_map": {"45": {"pk": 1, "version": 47}, "51": {"pk": 2, "version": 70}},
        "tags": ["a", "b,c"],
        "version": 70,
        "version_tag": 65432,
        "name": "Blur my Shell é"
    }"#;

    #[test]
    fn reads_top_level_numbers_not_nested_ones() {
        assert_eq!(top_level_field(EXTENSION_INFO, "version").as_deref(), Some("70"));
        assert_eq!(top_level_field(EXTENSION_INFO, "version_tag").as_deref(), Some("65432"));
    }

    #[test]
    fn reads_strings_with_escapes() {
        assert_eq!(top_level_field(EXTENSION_INFO, "name").as_deref(), Some("Blur my Shell é"));
        assert_eq!(
            top_level_field(EXTENSION_INFO, "description").as_deref(),
            Some("Adds a \"version\": 1 blur")
        );
    }

    #[test]
    fn missing_null_and_invalid_give_none() {
        assert_eq!(top_level_field(EXTENSION_INFO, "pk"), None);
        assert_eq!(top_level_field(r#"{"version": null}"#, "version"), None);
        assert_eq!(top_level_field("[1, 2]", "version"), None);
        assert_eq!(top_level_field(r#"{"version": "1"#, "version"), None);
        assert_eq!(top_level_field("", "version"), None);
    }
}
