use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RomEntry {
    pub name: String,
    pub category: Option<String>,
    pub path: PathBuf,
}

/// Discovers `.ch8` ROM files by probing `custom_dir`, `./roms`,
/// `<exe_dir>/../../roms`, and `<exe_dir>/roms` in order.
///
/// Never panics on missing directories or unreadable entries.
pub fn discover_roms(custom_dir: Option<&Path>) -> Vec<RomEntry> {
    let mut candidates = Vec::with_capacity(4);
    if let Some(dir) = custom_dir {
        candidates.push(dir.to_path_buf());
    }
    candidates.push(PathBuf::from("roms"));
    if let Ok(exe_path) = std::env::current_exe()
        && let Some(exe_dir) = exe_path.parent()
    {
        if let Some(repo_root) = exe_dir.parent().and_then(Path::parent) {
            candidates.push(repo_root.join("roms"));
        }
        candidates.push(exe_dir.join("roms"));
    }

    let Some(root) = candidates.into_iter().find(|dir| dir.is_dir()) else {
        return Vec::new();
    };

    let mut entries = Vec::new();
    scan_dir(&root, &root, &mut entries);
    entries.sort_by(|a, b| (&a.category, &a.name).cmp(&(&b.category, &b.name)));
    entries
}

fn scan_dir(root: &Path, dir: &Path, out: &mut Vec<RomEntry>) {
    let Ok(read_dir) = fs::read_dir(dir) else {
        return;
    };

    for entry in read_dir.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan_dir(root, &path, out);
            continue;
        }

        let is_ch8 = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("ch8"));
        if !is_ch8 {
            continue;
        }

        let name = path
            .file_stem()
            .or_else(|| path.file_name())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();

        let category = path
            .parent()
            .and_then(|parent| parent.strip_prefix(root).ok())
            .and_then(|rel| {
                if rel.as_os_str().is_empty() {
                    None
                } else {
                    let parts: Vec<String> = rel
                        .components()
                        .map(|c| c.as_os_str().to_string_lossy().into_owned())
                        .collect();
                    Some(parts.join("/"))
                }
            });

        out.push(RomEntry {
            name,
            category,
            path,
        });
    }
}
