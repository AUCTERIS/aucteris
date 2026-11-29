//! Skills installed on this machine, read from the folders agents load them from.

use std::path::{Path, PathBuf};

/// One skill card: what it is called, what it does, and where it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skill {
    pub name: String,
    pub description: String,
    pub origin: &'static str,
}

/// Folders agents read skills from, in the order the page groups them.
fn sources() -> Vec<(&'static str, PathBuf)> {
    let mut out = Vec::new();
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        out.push(("OpenCode", home.join(".config/opencode/skills")));
        out.push(("Claude", home.join(".claude/skills")));
    }
    if let Ok(cwd) = std::env::current_dir() {
        out.push(("Projet", cwd.join(".opencode/skills")));
    }
    out
}

/// Every skill on this machine, one entry per name, grouped by source order.
pub fn discover() -> Vec<Skill> {
    let mut skills: Vec<Skill> = Vec::new();
    for (origin, root) in sources() {
        let Ok(entries) = std::fs::read_dir(&root) else {
            continue;
        };
        let mut found: Vec<Skill> = entries
            .flatten()
            .filter(|entry| entry.path().is_dir())
            .filter_map(|entry| parse(&entry.path().join("SKILL.md"), origin))
            .collect();
        found.sort_by(|a, b| a.name.cmp(&b.name));
        for skill in found {
            // The same skill can be installed for several agents; show it once.
            if !skills
                .iter()
                .any(|existing| existing.name.eq_ignore_ascii_case(&skill.name))
            {
                skills.push(skill);
            }
        }
    }
    skills
}

/// Read the YAML frontmatter of one `SKILL.md`. Anything else is not a skill.
fn parse(path: &Path, origin: &'static str) -> Option<Skill> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut lines = text.lines();
    if lines.next()?.trim() != "---" {
        return None;
    }
    let mut name = None;
    let mut description = String::new();
    let mut folded = false;
    for line in lines {
        let line = line.trim_end();
        if line.trim() == "---" {
            break;
        }
        let indented = line.starts_with(' ') || line.starts_with('\t');
        if !indented && let Some((key, value)) = line.split_once(':') {
            folded = false;
            match key.trim() {
                "name" => name = Some(unquote(value)),
                "description" => {
                    let value = value.trim();
                    if matches!(value, "|" | ">" | "|-" | ">-") {
                        folded = true;
                    } else {
                        description = unquote(value);
                    }
                }
                _ => {}
            }
            continue;
        }
        if folded && !line.trim().is_empty() {
            if !description.is_empty() {
                description.push(' ');
            }
            description.push_str(line.trim());
        }
    }
    let name = name.or_else(|| {
        path.parent()?
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
    })?;
    Some(Skill {
        name,
        description,
        origin,
    })
}

fn unquote(value: &str) -> String {
    value
        .trim()
        .trim_matches('"')
        .trim_matches('\'')
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn reads_plain_and_folded_frontmatter() {
        let dir = std::env::temp_dir().join(format!("aucteris-skill-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("SKILL.md");
        std::fs::write(
            &file,
            "---\nname: \"demo\"\ndescription: >\n  first line\n  second line\n---\n# Demo\n",
        )
        .unwrap();
        let skill = parse(&file, "Test").expect("frontmatter is a skill");
        assert_eq!(skill.name, "demo");
        assert_eq!(skill.description, "first line second line");

        std::fs::write(&file, "# No frontmatter\n").unwrap();
        assert!(parse(&file, "Test").is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
