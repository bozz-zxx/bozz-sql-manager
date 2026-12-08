pub fn slug(title: &str) -> String {
    let mut out = String::new();
    let mut prev_underscore = false;
    for ch in title.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_underscore = false;
        } else if ch.is_alphanumeric() {
            out.push(ch);
            prev_underscore = false;
        } else if !prev_underscore {
            out.push('_');
            prev_underscore = true;
        }
    }
    let trimmed = out.trim_matches('_');
    let limited: String = trimmed.chars().take(48).collect();
    let limited = limited.trim_matches('_').to_string();
    if limited.is_empty() {
        "untitled".to_string()
    } else {
        limited
    }
}

pub fn build_filename(timestamp: &str, seq: u32, title: &str) -> String {
    format!("{timestamp}_{seq:03}_{}.sql", slug(title))
}

pub fn filename_prefix(filename: &str) -> Option<&str> {
    let stem = filename.strip_suffix(".sql")?;
    let mut parts = stem.splitn(4, '_');
    let date = parts.next()?;
    let time = parts.next()?;
    let seq = parts.next()?;
    if date.len() == 8
        && date.chars().all(|c| c.is_ascii_digit())
        && time.len() == 6
        && time.chars().all(|c| c.is_ascii_digit())
        && seq.len() == 3
        && seq.chars().all(|c| c.is_ascii_digit())
    {
        Some(&stem[..date.len() + 1 + time.len() + 1 + seq.len()])
    } else {
        None
    }
}

pub fn rename_filename(filename: &str, title: &str, occupied: &dyn Fn(&str) -> bool) -> String {
    let slug = slug(title);
    let prefix = filename_prefix(filename);
    let base = if let Some(prefix) = prefix {
        format!("{prefix}_{slug}.sql")
    } else {
        format!("{}_{slug}.sql", filename.trim_end_matches(".sql"))
    };
    if base != filename && !occupied(&base) {
        return base;
    }
    if base == filename {
        return base;
    }
    let stem = base.trim_end_matches(".sql");
    let mut n = 2u32;
    loop {
        let candidate = format!("{stem}_{n}.sql");
        if !occupied(&candidate) {
            return candidate;
        }
        n += 1;
        if n > 9999 {
            return format!("{stem}_{}.sql", uuid::Uuid::new_v4().simple());
        }
    }
}

pub fn next_filename(timestamp: &str, title: &str, occupied: &dyn Fn(&str) -> bool) -> String {
    let mut seq = 1u32;
    loop {
        let name = build_filename(timestamp, seq, title);
        if !occupied(&name) {
            return name;
        }
        seq += 1;
        if seq > 999 {
            return format!(
                "{timestamp}_{}_{}.sql",
                uuid::Uuid::new_v4().simple(),
                slug(title)
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_and_default() {
        assert_eq!(slug(""), "untitled");
        assert_eq!(slug("Add User Nickname"), "add_user_nickname");
        assert_eq!(slug("a---b"), "a_b");
    }

    #[test]
    fn keeps_prefix_when_renaming() {
        let occupied = |name: &str| name == "20261208_143000_001_other.sql";
        let renamed = rename_filename("20261208_143000_001_old.sql", "New Title", &occupied);
        assert_eq!(renamed, "20261208_143000_001_new_title.sql");
    }

    #[test]
    fn sequence_avoids_collision() {
        let occupied = |name: &str| name == "20261208_143000_001_add_user.sql";
        let name = next_filename("20261208_143000", "add user", &occupied);
        assert_eq!(name, "20261208_143000_002_add_user.sql");
    }
}
