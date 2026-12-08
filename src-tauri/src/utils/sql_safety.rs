use serde::Serialize;

use super::sql_split::{first_keyword, preview, skeleton, split_sql};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SafetyFinding {
    pub index: usize,
    pub level: String,
    pub message: String,
    pub preview: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SafetyReport {
    pub risks: Vec<SafetyFinding>,
    pub warnings: Vec<SafetyFinding>,
}

impl SafetyReport {
    pub fn needs_confirmation(&self) -> bool {
        !self.risks.is_empty() || !self.warnings.is_empty()
    }
}

pub fn analyze_sql(sql: &str) -> (Vec<String>, SafetyReport) {
    let statements = split_sql(sql);
    let mut risks = Vec::new();
    let mut warnings = Vec::new();
    for (offset, statement) in statements.iter().enumerate() {
        let index = offset + 1;
        let cleaned = skeleton(statement);
        let keyword = first_keyword(statement);
        let shown = preview(statement, 120);
        if matches!(keyword.as_deref(), Some("drop" | "truncate")) {
            let name = keyword.as_deref().unwrap_or_default().to_uppercase();
            risks.push(SafetyFinding {
                index,
                level: "risk".to_string(),
                message: format!("语句 {index} 是高风险的 {name} 操作"),
                preview: shown.clone(),
            });
        }
        let dml = match keyword.as_deref() {
            Some("delete" | "update") => keyword.clone(),
            Some("with") => top_level_dml(&cleaned),
            _ => None,
        };
        if matches!(dml.as_deref(), Some("delete" | "update")) && !has_top_level_where(&cleaned) {
            warnings.push(SafetyFinding {
                index,
                level: "warning".to_string(),
                message: format!(
                    "语句 {index} 是没有 WHERE 条件的 {}",
                    dml.unwrap_or_default().to_uppercase()
                ),
                preview: shown,
            });
        }
    }
    (statements, SafetyReport { risks, warnings })
}

fn top_level_dml(cleaned: &str) -> Option<String> {
    let mut found = None;
    for word in top_level_words(cleaned) {
        if matches!(word.as_str(), "select" | "delete" | "update" | "insert") {
            found = Some(word);
        }
    }
    found
}

fn has_top_level_where(cleaned: &str) -> bool {
    top_level_words(cleaned).iter().any(|word| word == "where")
}

fn top_level_words(cleaned: &str) -> Vec<String> {
    let chars: Vec<char> = cleaned.chars().collect();
    let mut words = Vec::new();
    let mut depth = 0i32;
    let mut index = 0;
    while index < chars.len() {
        let ch = chars[index];
        if ch == '(' {
            depth += 1;
            index += 1;
            continue;
        }
        if ch == ')' {
            depth = depth.saturating_sub(1);
            index += 1;
            continue;
        }
        if depth == 0 && ch.is_ascii_alphabetic() {
            let start = index;
            while index < chars.len() && (chars[index].is_ascii_alphanumeric() || chars[index] == '_')
            {
                index += 1;
            }
            words.push(chars[start..index].iter().collect::<String>().to_ascii_lowercase());
            continue;
        }
        index += 1;
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_drop_and_unfiltered_dml() {
        let (_, report) = analyze_sql(
            "DROP TABLE users; DELETE FROM users; UPDATE users SET name = 'a' WHERE id = 1; SELECT 'DROP TABLE x';",
        );
        assert_eq!(report.risks.len(), 1);
        assert_eq!(report.warnings.len(), 1);
        assert_eq!(report.warnings[0].index, 2);
    }

    #[test]
    fn where_inside_string_does_not_count() {
        let (_, report) = analyze_sql("DELETE FROM users WHERE 'where'; UPDATE t SET a = 1;");
        assert_eq!(report.warnings.len(), 1);
        assert!(report.warnings[0].message.contains("UPDATE"));
    }

    #[test]
    fn subquery_where_does_not_hide_outer_delete() {
        let (_, report) = analyze_sql("DELETE FROM users WHERE id IN (SELECT id FROM old WHERE id > 1);");
        assert!(report.warnings.is_empty());
        let (_, bare) = analyze_sql("WITH old AS (SELECT id FROM t WHERE id > 1) DELETE FROM users;");
        assert_eq!(bare.warnings.len(), 1);
    }
}
