pub fn split_sql(input: &str) -> Vec<String> {
    let mut chars: Vec<char> = input.chars().collect();
    if chars.first() == Some(&'\u{feff}') {
        chars.remove(0);
    }
    let mut index = 0;
    let mut delimiter = ";".to_string();
    let mut buffer = String::new();
    let mut statements = Vec::new();

    while index < chars.len() {
        if is_statement_start(&buffer) {
            if let Some((next, token)) = try_consume_delimiter(&chars, index) {
                delimiter = token;
                buffer.clear();
                index = next;
                continue;
            }
        }

        if starts_with(&chars, index, &['-', '-']) && is_dash_comment(&chars, index) {
            push_until_newline(&chars, &mut index, &mut buffer);
            continue;
        }
        if chars[index] == '#' {
            push_until_newline(&chars, &mut index, &mut buffer);
            continue;
        }
        if starts_with(&chars, index, &['/', '*']) {
            buffer.push('/');
            buffer.push('*');
            index += 2;
            while index < chars.len() {
                buffer.push(chars[index]);
                if chars[index] == '*' && index + 1 < chars.len() && chars[index + 1] == '/' {
                    buffer.push('/');
                    index += 2;
                    break;
                }
                index += 1;
            }
            continue;
        }
        if chars[index] == '\'' || chars[index] == '"' || chars[index] == '`' {
            consume_quote(&chars, &mut index, &mut buffer);
            continue;
        }
        if starts_with_str(&chars, index, &delimiter) {
            push_statement(&buffer, &mut statements);
            buffer.clear();
            index += delimiter.chars().count();
            continue;
        }
        buffer.push(chars[index]);
        index += 1;
    }
    push_statement(&buffer, &mut statements);
    statements
}

pub fn skeleton(sql: &str) -> String {
    let chars: Vec<char> = sql.chars().collect();
    let mut index = 0;
    let mut out = String::new();
    while index < chars.len() {
        if starts_with(&chars, index, &['-', '-']) && is_dash_comment(&chars, index) {
            index += 2;
            while index < chars.len() && chars[index] != '\n' {
                index += 1;
            }
            out.push(' ');
            continue;
        }
        if chars[index] == '#' {
            while index < chars.len() && chars[index] != '\n' {
                index += 1;
            }
            out.push(' ');
            continue;
        }
        if starts_with(&chars, index, &['/', '*']) {
            index += 2;
            while index < chars.len() {
                if chars[index] == '*' && index + 1 < chars.len() && chars[index + 1] == '/' {
                    index += 2;
                    break;
                }
                index += 1;
            }
            out.push(' ');
            continue;
        }
        if chars[index] == '\'' || chars[index] == '"' || chars[index] == '`' {
            let quote = chars[index];
            out.push(quote);
            out.push(quote);
            index += 1;
            while index < chars.len() {
                if chars[index] == '\\' && quote != '`' {
                    index += 1;
                    if index < chars.len() {
                        index += 1;
                    }
                    continue;
                }
                if chars[index] == quote {
                    if index + 1 < chars.len() && chars[index + 1] == quote {
                        index += 2;
                        continue;
                    }
                    index += 1;
                    break;
                }
                index += 1;
            }
            continue;
        }
        out.push(chars[index]);
        index += 1;
    }
    out
}

pub fn first_keyword(sql: &str) -> Option<String> {
    let cleaned = skeleton(sql);
    let chars: Vec<char> = cleaned.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        let ch = chars[index];
        if ch.is_whitespace() || ch == '(' {
            index += 1;
            continue;
        }
        if ch.is_ascii_alphabetic() {
            let start = index;
            while index < chars.len() && (chars[index].is_ascii_alphanumeric() || chars[index] == '_')
            {
                index += 1;
            }
            return Some(chars[start..index].iter().collect::<String>().to_ascii_lowercase());
        }
        return None;
    }
    None
}

pub fn is_query(sql: &str) -> bool {
    matches!(
        first_keyword(sql).as_deref(),
        Some("select" | "with" | "show" | "describe" | "desc" | "explain" | "table" | "values")
    )
}

pub fn preview(sql: &str, limit: usize) -> String {
    let flat = sql.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= limit {
        flat
    } else {
        let trimmed: String = flat.chars().take(limit).collect();
        format!("{trimmed}…")
    }
}

fn push_statement(buffer: &str, statements: &mut Vec<String>) {
    let trimmed = buffer.trim();
    if trimmed.is_empty() {
        return;
    }
    if !skeleton(trimmed).chars().any(|ch| !ch.is_whitespace()) {
        return;
    }
    statements.push(trimmed.to_string());
}

fn is_statement_start(buffer: &str) -> bool {
    buffer.chars().all(|ch| ch.is_whitespace())
}

fn try_consume_delimiter(chars: &[char], mut index: usize) -> Option<(usize, String)> {
    while index < chars.len() && matches!(chars[index], ' ' | '\t') {
        index += 1;
    }
    const KEYWORD: &str = "delimiter";
    if index + KEYWORD.len() > chars.len() {
        return None;
    }
    for (offset, expected) in KEYWORD.chars().enumerate() {
        if chars[index + offset].to_ascii_lowercase() != expected {
            return None;
        }
    }
    let after = index + KEYWORD.len();
    if after < chars.len() && (chars[after].is_ascii_alphanumeric() || chars[after] == '_') {
        return None;
    }
    if after >= chars.len() || !chars[after].is_whitespace() {
        return None;
    }
    index = after;
    while index < chars.len() && matches!(chars[index], ' ' | '\t') {
        index += 1;
    }
    let start = index;
    while index < chars.len() && chars[index] != '\n' && chars[index] != '\r' {
        index += 1;
    }
    let token: String = chars[start..index].iter().collect::<String>().trim().to_string();
    if token.is_empty() {
        return None;
    }
    if index < chars.len() && chars[index] == '\r' {
        index += 1;
    }
    if index < chars.len() && chars[index] == '\n' {
        index += 1;
    }
    Some((index, token))
}

fn is_dash_comment(chars: &[char], index: usize) -> bool {
    if !starts_with(chars, index, &['-', '-']) {
        return false;
    }
    match chars.get(index + 2) {
        None => true,
        Some(ch) => ch.is_whitespace(),
    }
}

fn push_until_newline(chars: &[char], index: &mut usize, buffer: &mut String) {
    while *index < chars.len() {
        buffer.push(chars[*index]);
        if chars[*index] == '\n' {
            *index += 1;
            break;
        }
        *index += 1;
    }
}

fn consume_quote(chars: &[char], index: &mut usize, buffer: &mut String) {
    let quote = chars[*index];
    buffer.push(quote);
    *index += 1;
    while *index < chars.len() {
        if chars[*index] == '\\' && quote != '`' {
            buffer.push('\\');
            *index += 1;
            if *index < chars.len() {
                buffer.push(chars[*index]);
                *index += 1;
            }
            continue;
        }
        if chars[*index] == quote {
            buffer.push(quote);
            if *index + 1 < chars.len() && chars[*index + 1] == quote {
                buffer.push(quote);
                *index += 2;
                continue;
            }
            *index += 1;
            break;
        }
        buffer.push(chars[*index]);
        *index += 1;
    }
}

fn starts_with(chars: &[char], index: usize, prefix: &[char]) -> bool {
    if index + prefix.len() > chars.len() {
        return false;
    }
    chars[index..index + prefix.len()] == *prefix
}

fn starts_with_str(chars: &[char], index: usize, prefix: &str) -> bool {
    let prefix: Vec<char> = prefix.chars().collect();
    starts_with(chars, index, &prefix)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_simple_statements() {
        let parts = split_sql("SELECT 1; SELECT 2;");
        assert_eq!(parts, vec!["SELECT 1".to_string(), "SELECT 2".to_string()]);
    }

    #[test]
    fn keeps_semicolon_inside_string_and_comment() {
        let sql = "SELECT 'a;b'; -- comment ;\nSELECT 2; /* ; */ SELECT 3;";
        let parts = split_sql(sql);
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0], "SELECT 'a;b'");
        assert!(parts[1].contains("SELECT 2"));
        assert!(parts[2].contains("SELECT 3"));
    }

    #[test]
    fn respects_delimiter_for_procedure() {
        let sql = r#"
DELIMITER $$
CREATE PROCEDURE p()
BEGIN
  SELECT 1;
END$$
DELIMITER ;
SELECT 2;
"#;
        let parts = split_sql(sql);
        assert_eq!(parts.len(), 2);
        assert!(parts[0].contains("CREATE PROCEDURE"));
        assert!(parts[0].contains("SELECT 1;"));
        assert!(!parts[0].to_ascii_lowercase().contains("delimiter"));
        assert_eq!(parts[1], "SELECT 2");
    }

    #[test]
    fn does_not_treat_double_dash_word_as_comment() {
        let parts = split_sql("SELECT 1--2; SELECT 3;");
        assert_eq!(parts.len(), 2);
        assert!(parts[0].contains("1--2"));
    }
}
