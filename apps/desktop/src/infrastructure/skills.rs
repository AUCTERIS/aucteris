//! Skills discovered from local harnesses and the app-owned skills bank.

use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skill {
    pub name: String,
    pub description: String,
    pub sources: Vec<&'static str>,
    pub source_paths: Vec<(&'static str, PathBuf)>,
    pub source_hashes: Vec<(&'static str, String)>,
    /// Directory holding SKILL.md for this entry's primary source.
    pub path: PathBuf,
    /// SHA-256 over the complete directory tree, including relative paths.
    pub hash: String,
    pub owner: Option<String>,
    pub installed_hash: Option<String>,
    pub installed_path: Option<PathBuf>,
}

fn roots() -> Vec<(&'static str, PathBuf)> {
    let mut dirs = Vec::new();
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        dirs.extend([
            ("Codex", home.join(".codex/skills")),
            ("Claude", home.join(".claude/skills")),
            ("OpenCode", home.join(".config/opencode/skills")),
            ("Gemini", home.join(".gemini/skills")),
        ]);
    }
    if let Ok(cwd) = std::env::current_dir() {
        dirs.extend([
            ("Projet", cwd.join(".codex/skills")),
            ("Projet", cwd.join(".claude/skills")),
            ("Projet", cwd.join(".opencode/skills")),
            ("Projet", cwd.join(".gemini/skills")),
        ]);
    }
    dirs.push((
        "Aucteris",
        crate::infrastructure::storage::AppStorage::data_dir().join("skills"),
    ));
    dirs
}

pub fn discover() -> Vec<Skill> {
    discover_in(&roots())
}

/// Discover and group skill directories in stable root order.
pub fn discover_in(dirs: &[(&'static str, PathBuf)]) -> Vec<Skill> {
    let mut skills: Vec<Skill> = Vec::new();
    for (source, root) in dirs {
        let Ok(entries) = std::fs::read_dir(root) else {
            continue;
        };
        let mut found = entries
            .flatten()
            .filter_map(|entry| {
                let file_type = entry.file_type().ok()?;
                if !file_type.is_dir() {
                    return None;
                }
                parse(&entry.path().join("SKILL.md"), *source)
            })
            .collect::<Vec<_>>();
        found.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        for skill in found {
            if let Some(existing) = skills
                .iter_mut()
                .find(|existing| existing.name.eq_ignore_ascii_case(&skill.name))
            {
                if *source == "Aucteris" {
                    existing.installed_hash = Some(skill.hash);
                    existing.installed_path = Some(skill.path);
                    existing.owner = skill.owner;
                } else {
                    if !existing.sources.contains(source) {
                        existing.sources.push(source);
                        existing.source_paths.extend(skill.source_paths);
                        existing.source_hashes.extend(skill.source_hashes);
                    }
                }
            } else {
                let mut skill = skill;
                if *source == "Aucteris" {
                    skill.installed_hash = Some(skill.hash.clone());
                    skill.installed_path = Some(skill.path.clone());
                }
                skills.push(skill);
            }
        }
    }
    skills
}

fn parse(path: &Path, source: &'static str) -> Option<Skill> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut lines = text.lines();
    if lines.next()?.trim() != "---" {
        return None;
    }
    let mut name = None;
    let mut description = String::new();
    let mut folded = false;
    let mut ended = false;
    for line in lines {
        let line = line.trim_end();
        if line.trim() == "---" {
            ended = true;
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
    if !ended {
        return None;
    }
    let folder = path.parent()?;
    let name = name.filter(|value| !value.trim().is_empty()).or_else(|| {
        folder
            .file_name()
            .map(|value| value.to_string_lossy().into_owned())
    })?;
    let hash = hash_directory(folder).ok()?;
    Some(Skill {
        name,
        description,
        sources: vec![source],
        source_paths: vec![(source, folder.to_path_buf())],
        source_hashes: vec![(source, hash.clone())],
        path: folder.to_path_buf(),
        hash,
        owner: (source == "Aucteris").then(|| read_owner(folder)),
        installed_hash: None,
        installed_path: None,
    })
}

fn unquote(value: &str) -> String {
    value
        .trim()
        .trim_matches('"')
        .trim_matches('\'')
        .to_string()
}

fn read_owner(folder: &Path) -> String {
    let metadata = folder.file_name().and_then(|name| {
        folder.parent().and_then(Path::parent).map(|data| {
            data.join("skill-metadata")
                .join(format!("{}.txt", name.to_string_lossy()))
        })
    });
    metadata
        .and_then(|path| std::fs::read_to_string(path).ok())
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "Aucteris".to_string())
}

pub fn hash_directory(path: &Path) -> std::io::Result<String> {
    let mut files = Vec::new();
    collect_files(path, path, &mut files)?;
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let mut hasher = Sha256::new();
    for (relative, file) in files {
        hasher.update((relative.len() as u64).to_be_bytes());
        hasher.update(relative.as_bytes());
        let bytes = std::fs::read(file)?;
        hasher.update((bytes.len() as u64).to_be_bytes());
        hasher.update(bytes);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn collect_files(
    root: &Path,
    current: &Path,
    out: &mut Vec<(String, PathBuf)>,
) -> std::io::Result<()> {
    for entry in std::fs::read_dir(current)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "skill contains a symlink",
            ));
        }
        if kind.is_dir() {
            collect_files(root, &entry.path(), out)?;
        } else if kind.is_file() {
            let relative = entry
                .path()
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            out.push((relative, entry.path()));
        }
    }
    Ok(())
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
}

pub fn skill_add(data_dir: &Path, name: &str, source: &Path) -> std::io::Result<()> {
    if !valid_name(name) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "invalid skill name",
        ));
    }
    let source_meta = std::fs::symlink_metadata(source)?;
    if !source_meta.is_dir() || source_meta.file_type().is_symlink() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "skill source must be a real directory",
        ));
    }
    let source = source.canonicalize()?;
    if !source.join("SKILL.md").is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "source has no SKILL.md",
        ));
    }
    // Validate the full tree before creating or replacing the destination.
    hash_directory(&source)?;
    let skills_dir = data_dir.join("skills");
    if let Ok(metadata) = std::fs::symlink_metadata(&skills_dir)
        && metadata.file_type().is_symlink()
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "unsafe skills directory",
        ));
    }
    std::fs::create_dir_all(&skills_dir)?;
    let destination = skills_dir.join(name);
    if destination.exists() {
        let metadata = std::fs::symlink_metadata(&destination)?;
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "unsafe installed skill path",
            ));
        }
        std::fs::remove_dir_all(&destination)?;
    }
    copy_tree(&source, &destination)?;
    let meta_dir = data_dir.join("skill-metadata");
    std::fs::create_dir_all(&meta_dir)?;
    let origin = roots()
        .iter()
        .find(|(_, root)| source.starts_with(root))
        .map(|(label, _)| *label)
        .unwrap_or("Aucteris");
    std::fs::write(meta_dir.join(format!("{name}.txt")), origin)?;
    Ok(())
}

fn ensure_real_directory(path: &Path) -> std::io::Result<()> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
            Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "unsafe workspace skill path",
            ))
        }
        Ok(_) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn tree_matches(source: &Path, destination: &Path) -> std::io::Result<bool> {
    if !destination.is_dir() {
        return Ok(false);
    }
    Ok(hash_directory(source)? == hash_directory(destination)?)
}

fn copy_tree(source: &Path, destination: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(destination)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = destination.join(entry.file_name());
        if kind.is_symlink() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "skill contains a symlink",
            ));
        } else if kind.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else if kind.is_file() {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

pub fn skill_remove(data_dir: &Path, name: &str) -> std::io::Result<()> {
    if !valid_name(name) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "invalid skill name",
        ));
    }
    let skills_dir = data_dir.join("skills");
    if std::fs::symlink_metadata(&skills_dir)?
        .file_type()
        .is_symlink()
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "unsafe skills directory",
        ));
    }
    let destination = skills_dir.join(name);
    let metadata = std::fs::symlink_metadata(&destination)?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "unsafe installed skill path",
        ));
    }
    std::fs::remove_dir_all(destination)?;
    let _ = std::fs::remove_file(data_dir.join("skill-metadata").join(format!("{name}.txt")));
    Ok(())
}

/// Copy selected skills into the bot's private workspace; missing names are ignored.
pub fn materialize(bank: &[Skill], names: &[String], workspace: &Path) -> std::io::Result<()> {
    let app_dir = workspace.join(".aucteris");
    let root = app_dir.join("skills");
    ensure_real_directory(&app_dir)?;
    ensure_real_directory(&root)?;
    for name in names {
        if !valid_name(name) {
            continue;
        }
        let Some(skill) = bank
            .iter()
            .find(|skill| skill.owner.is_some() && skill.name.eq_ignore_ascii_case(name))
        else {
            continue;
        };
        let destination = root.join(name);
        ensure_real_directory(&destination)?;
        let source = skill.installed_path.as_ref().unwrap_or(&skill.path);
        if destination.exists() {
            if tree_matches(source, &destination)? {
                continue;
            }
            std::fs::remove_dir_all(&destination)?;
        }
        std::fs::create_dir_all(&root)?;
        copy_tree(source, &destination)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{discover_in, hash_directory, materialize, parse, skill_add, skill_remove};
    use std::path::PathBuf;

    fn skill_dir(root: &std::path::Path, source: &str, name: &str, content: &str) -> PathBuf {
        let dir = root.join(source).join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("SKILL.md"),
            format!("---\nname: {name}\ndescription: demo\n---\n{content}"),
        )
        .unwrap();
        dir
    }

    #[test]
    fn reads_plain_and_folded_frontmatter() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("SKILL.md");
        std::fs::write(
            &file,
            "---\nname: demo\ndescription: >\n  first\n  second\n---\n# body\n",
        )
        .unwrap();
        let skill = parse(&file, "Test").expect("frontmatter is a skill");
        assert_eq!(skill.name, "demo");
        assert_eq!(skill.description, "first second");
        std::fs::write(&file, "# no frontmatter").unwrap();
        assert!(parse(&file, "Test").is_none());
    }

    #[test]
    fn discovery_groups_duplicate_names_and_hashes_all_files() {
        let root = tempfile::tempdir().unwrap();
        let first = skill_dir(root.path(), "codex", "demo", "instructions");
        skill_dir(root.path(), "claude", "DEMO", "instructions");
        let first_hash = hash_directory(&first).unwrap();
        std::fs::write(first.join("reference.txt"), "one").unwrap();
        let changed_hash = hash_directory(&first).unwrap();
        assert_ne!(first_hash, changed_hash);
        let found = discover_in(&[
            ("Codex", root.path().join("codex")),
            ("Claude", root.path().join("claude")),
        ]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "demo");
        assert_eq!(found[0].sources, ["Codex", "Claude"]);
        assert_eq!(found[0].source_paths.len(), 2);
        assert_eq!(found[0].source_hashes.len(), 2);
        assert_eq!(found[0].source_hashes[0].1, changed_hash);
        assert_eq!(found[0].hash, changed_hash);
    }

    #[test]
    fn adding_copies_into_app_owned_directory_and_update_replaces_changed_content() {
        let root = tempfile::tempdir().unwrap();
        let source = skill_dir(root.path(), "claude", "demo", "old");
        let data = root.path().join("data");
        skill_add(&data, "demo", &source).unwrap();
        let installed = data.join("skills/demo/SKILL.md");
        assert!(std::fs::read_to_string(&installed).unwrap().contains("old"));
        std::fs::write(source.join("SKILL.md"), "---\nname: demo\n---\nnew").unwrap();
        skill_add(&data, "demo", &source).unwrap();
        assert!(std::fs::read_to_string(installed).unwrap().contains("new"));
        assert!(
            std::fs::read_to_string(source.join("SKILL.md"))
                .unwrap()
                .contains("new")
        );
    }

    #[test]
    fn remove_and_add_reject_names_that_escape_owned_directories() {
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("data");
        let outside = root.path().join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("marker"), "keep").unwrap();
        assert!(skill_remove(&data, "../outside").is_err());
        assert!(skill_add(&data, "../outside", &outside).is_err());
        assert!(outside.join("marker").exists());
    }

    #[cfg(unix)]
    #[test]
    fn add_rejects_symlinked_source_entry() {
        let root = tempfile::tempdir().unwrap();
        let outside = root.path().join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("SKILL.md"), "---\nname: x\n---").unwrap();
        let link = root.path().join("link");
        std::os::unix::fs::symlink(&outside, &link).unwrap();
        assert!(skill_add(&root.path().join("data"), "x", &link).is_err());
    }

    #[test]
    fn materialize_copies_installed_skills_and_skips_missing_names() {
        let root = tempfile::tempdir().unwrap();
        let source = skill_dir(root.path(), "source", "demo", "instructions");
        let data = root.path().join("data");
        skill_add(&data, "demo", &source).unwrap();
        let bank = discover_in(&[("Aucteris", data.join("skills"))]);
        let workspace = root.path().join("workspace");
        materialize(&bank, &["demo".into(), "missing".into()], &workspace).unwrap();
        let copied = workspace.join(".aucteris/skills/demo/SKILL.md");
        assert!(copied.is_file());
        std::fs::write(workspace.join(".aucteris/skills/demo/keep"), "stale").unwrap();
        materialize(&bank, &["demo".into()], &workspace).unwrap();
        assert!(!workspace.join(".aucteris/skills/demo/keep").exists());
    }

    #[test]
    fn removing_app_owned_skill_removes_only_its_copy() {
        let root = tempfile::tempdir().unwrap();
        let source = skill_dir(root.path(), "source", "demo", "preserve");
        let data = root.path().join("data");
        skill_add(&data, "demo", &source).unwrap();
        skill_remove(&data, "demo").unwrap();
        assert!(!data.join("skills/demo").exists());
        assert!(source.join("SKILL.md").exists());
    }
}
