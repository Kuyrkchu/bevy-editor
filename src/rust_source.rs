//! Bounded Rust source workspace with explicit saves and conflict detection.
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

const MAX_SOURCE: usize = 256 * 1024;
const MAX_TABS: usize = 16;
const MAX_FILES: usize = 1024;
type Result<T> = std::result::Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn source_path(root: &Path, relative: &Path) -> Result<PathBuf> {
    if relative.as_os_str().is_empty()
        || !relative
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
        || relative.extension().and_then(|s| s.to_str()) != Some("rs")
    {
        return Err("Choose a relative .rs file".into());
    }
    let mut path = root.to_path_buf();
    for component in relative.components() {
        path.push(component.as_os_str());
        if fs::symlink_metadata(&path)
            .map_err(err)?
            .file_type()
            .is_symlink()
        {
            return Err("Symbolic links are not editable".into());
        }
    }
    let resolved = path.canonicalize().map_err(err)?;
    if !resolved.starts_with(root) || !resolved.is_file() {
        return Err("File is outside the Rust workspace".into());
    }
    Ok(resolved)
}

fn read(path: &Path) -> Result<String> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(err)?
        .take((MAX_SOURCE + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(err)?;
    if bytes.len() > MAX_SOURCE {
        return Err("Rust file exceeds 256 KiB".into());
    }
    String::from_utf8(bytes).map_err(err)
}

fn scan(root: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut dirs = vec![(root.to_path_buf(), 0)];
    let mut visited = 0;
    while let Some((dir, depth)) = dirs.pop() {
        for entry in fs::read_dir(dir).map_err(err)? {
            let entry = entry.map_err(err)?;
            visited += 1;
            if visited > 16_384 || files.len() >= MAX_FILES {
                files.sort();
                return Ok(files);
            }
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') || matches!(name.as_ref(), "target" | "node_modules") {
                continue;
            }
            let kind = entry.file_type().map_err(err)?;
            let path = entry.path();
            if kind.is_dir() && depth < 16 {
                dirs.push((path, depth + 1));
            } else if kind.is_file() && path.extension().and_then(|s| s.to_str()) == Some("rs") {
                if let Ok(rel) = path.strip_prefix(root) {
                    files.push(rel.to_owned());
                }
            }
        }
    }
    files.sort();
    Ok(files)
}

pub struct Tab {
    pub relative: PathBuf,
    pub text: String,
    saved: String,
}

impl Tab {
    pub fn dirty(&self) -> bool {
        self.text != self.saved
    }
}

#[derive(Default)]
pub struct Workspace {
    pub root: Option<PathBuf>,
    pub files: Vec<PathBuf>,
    pub tabs: Vec<Tab>,
    pub active: usize,
}

impl Workspace {
    pub fn load(&mut self, root: PathBuf) -> Result<()> {
        if self.tabs.iter().any(Tab::dirty) {
            return Err("Save or discard modified tabs before switching workspace".into());
        }
        let root = root.canonicalize().map_err(err)?;
        if !root.join("Cargo.toml").is_file() {
            return Err("Workspace must contain Cargo.toml".into());
        }
        let files = scan(&root)?;
        self.root = Some(root);
        self.files = files;
        self.tabs.clear();
        self.active = 0;
        Ok(())
    }

    pub fn refresh(&mut self) -> Result<()> {
        let root = self.root.as_ref().ok_or("Open a workspace first")?;
        self.files = scan(root)?;
        Ok(())
    }

    pub fn open(&mut self, relative: &Path) -> Result<()> {
        if let Some(i) = self.tabs.iter().position(|tab| tab.relative == relative) {
            self.active = i;
            return Ok(());
        }
        if self.tabs.len() >= MAX_TABS {
            return Err("At most 16 source tabs can be open".into());
        }
        let root = self.root.as_ref().ok_or("Open a workspace first")?;
        let text = read(&source_path(root, relative)?)?;
        self.tabs.push(Tab {
            relative: relative.to_owned(),
            saved: text.clone(),
            text,
        });
        self.active = self.tabs.len() - 1;
        Ok(())
    }

    pub fn save(&mut self) -> Result<()> {
        let root = self.root.as_ref().ok_or("Open a workspace first")?;
        let tab = self
            .tabs
            .get_mut(self.active)
            .ok_or("No active source file")?;
        if tab.text.len() > MAX_SOURCE {
            return Err("Rust file exceeds 256 KiB".into());
        }
        let path = source_path(root, &tab.relative)?;
        if read(&path)? != tab.saved {
            return Err("File changed on disk; save refused to avoid overwriting it".into());
        }
        if !tab.dirty() {
            return Ok(());
        }
        let tmp = path.with_file_name(format!(".rill-save-{}.tmp", uuid::Uuid::new_v4()));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(err)?;
        let result = (|| {
            file.write_all(tab.text.as_bytes()).map_err(err)?;
            file.set_permissions(fs::metadata(&path).map_err(err)?.permissions())
                .map_err(err)?;
            file.sync_all().map_err(err)?;
            drop(file);
            if source_path(root, &tab.relative)? != path || read(&path)? != tab.saved {
                return Err("File changed during save; save refused".into());
            }
            fs::rename(&tmp, &path).map_err(err)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        result?;
        tab.saved = tab.text.clone();
        Ok(())
    }

    pub fn close(&mut self, discard: bool) -> Result<()> {
        let tab = self.tabs.get(self.active).ok_or("No active source file")?;
        if tab.dirty() && !discard {
            return Err("Unsaved changes; save or explicitly discard".into());
        }
        self.tabs.remove(self.active);
        self.active = self.active.min(self.tabs.len().saturating_sub(1));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_save_conflicts_and_path_guard() {
        let root = std::env::temp_dir().join(format!("rill-source-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("Cargo.toml"), "[workspace]\n").unwrap();
        fs::write(root.join("src/lib.rs"), "fn a() {}\n").unwrap();
        let mut w = Workspace::default();
        w.load(root.clone()).unwrap();
        assert_eq!(w.files, vec![PathBuf::from("src").join("lib.rs")]);
        assert!(w.open(Path::new("../outside.rs")).is_err());
        w.open(Path::new("src/lib.rs")).unwrap();
        w.open(Path::new("src/lib.rs")).unwrap();
        assert_eq!(w.tabs.len(), 1);
        w.tabs[0].text = "fn b() {}\n".into();
        assert!(w.close(false).is_err());
        assert!(w.load(root.clone()).is_err());
        w.save().unwrap();
        assert_eq!(
            fs::read_to_string(root.join("src/lib.rs")).unwrap(),
            "fn b() {}\n"
        );
        w.tabs[0].text = "fn c() {}\n".into();
        fs::write(root.join("src/lib.rs"), "// external\n").unwrap();
        assert!(w.save().is_err());
        assert_eq!(
            fs::read_to_string(root.join("src/lib.rs")).unwrap(),
            "// external\n"
        );
        w.close(true).unwrap();
        fs::remove_dir_all(root).unwrap();
    }
}
