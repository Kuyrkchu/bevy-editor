//! Portable graphics defaults and player preferences. No vendor SDK is loaded.
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const DEFAULTS_FILE: &str = "graphics.json";
const MAX_FILE: u64 = 16 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Upscaler {
    #[default]
    Native,
    Auto,
    Dlss,
    Fsr,
    Xess,
}

impl Upscaler {
    pub const ALL: [Self; 5] = [Self::Native, Self::Auto, Self::Dlss, Self::Fsr, Self::Xess];

    pub fn label(self) -> &'static str {
        match self {
            Self::Native => "Native",
            Self::Auto => "Auto",
            Self::Dlss => "NVIDIA DLSS",
            Self::Fsr => "AMD FSR",
            Self::Xess => "Intel XeSS",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AntiAliasing {
    #[default]
    Off,
    Msaa2,
    Msaa4,
    Temporal,
}

impl AntiAliasing {
    pub const ALL: [Self; 4] = [Self::Off, Self::Msaa2, Self::Msaa4, Self::Temporal];

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Msaa2 => "MSAA 2x",
            Self::Msaa4 => "MSAA 4x",
            Self::Temporal => "TAA · 3D",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub width: u32,
    pub height: u32,
    pub borderless: bool,
    pub vsync: bool,
    pub aa: AntiAliasing,
    pub hdr: bool,
    pub exposure_tenths: i16,
    pub upscaler: Upscaler,
    pub render_scale: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            width: 1440,
            height: 900,
            borderless: false,
            vsync: true,
            aa: AntiAliasing::Off,
            hdr: false,
            exposure_tenths: 0,
            upscaler: Upscaler::Native,
            render_scale: 100,
        }
    }
}

impl Settings {
    pub fn normalized(mut self) -> Self {
        self.exposure_tenths = self.exposure_tenths.clamp(-40, 40);
        self.width = self.width.clamp(640, 7680);
        self.height = self.height.clamp(480, 4320);
        self.render_scale = self.render_scale.clamp(50, 100);
        self
    }

    /// The current runtime only implements native resolution.
    pub fn active_upscaler(&self) -> Upscaler {
        Upscaler::Native
    }

    pub fn active_scale(&self) -> u8 {
        100
    }
}

pub fn load(path: &Path) -> crate::Result<Settings> {
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Settings::default()),
        Err(e) => return Err(crate::err(e)),
    };
    let mut bytes = Vec::new();
    file.take(MAX_FILE + 1)
        .read_to_end(&mut bytes)
        .map_err(crate::err)?;
    if bytes.len() as u64 > MAX_FILE {
        return Err("Graphics settings exceed 16 KiB".into());
    }
    serde_json::from_slice::<Settings>(&bytes)
        .map(Settings::normalized)
        .map_err(crate::err)
}

pub fn save(path: &Path, settings: &Settings) -> crate::Result<()> {
    let parent = path.parent().ok_or("Missing settings directory")?;
    fs::create_dir_all(parent).map_err(crate::err)?;
    let bytes = serde_json::to_vec_pretty(&settings.clone().normalized()).map_err(crate::err)?;
    let tmp = parent.join(format!(".graphics-{}.tmp", uuid::Uuid::new_v4()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .map_err(crate::err)?;
    let result = file.write_all(&bytes).and_then(|_| file.sync_all());
    drop(file);
    let result = result.and_then(|_| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result.map_err(crate::err)
}

/// Separate per-installation settings in the user's writable config directory.
pub fn player_path(project: &Path) -> Option<PathBuf> {
    let base = if cfg!(target_os = "windows") {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|p| PathBuf::from(p).join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .filter(|p| !p.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
    }?;
    if !base.is_absolute() {
        return None;
    }
    let project = project.canonicalize().ok()?;
    // Stable FNV-1a key, not a security or authentication token.
    let mut hash = 0xcbf29ce484222325u64;
    for byte in project.to_string_lossy().bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    Some(
        base.join("bevy-editor")
            .join("games")
            .join(format!("{hash:016x}.json")),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_defaults_and_fallback() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s, Settings::default());
        let s = Settings {
            width: 1,
            height: 99999,
            render_scale: 20,
            upscaler: Upscaler::Dlss,
            ..Settings::default()
        }
        .normalized();
        assert_eq!((s.width, s.height, s.render_scale), (640, 4320, 50));
        assert_eq!(s.active_upscaler(), Upscaler::Native);
        assert_eq!(s.active_scale(), 100);
    }

    #[test]
    fn export_preserves_game_defaults() {
        let root = std::env::temp_dir().join(format!("rill-export-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let project_dir = root.join("project");
        let project = crate::Project::template("Graphics test", false);
        project.save(&project_dir).unwrap();
        let s = Settings {
            vsync: false,
            upscaler: Upscaler::Fsr,
            aa: AntiAliasing::Temporal,
            hdr: true,
            exposure_tenths: 12,
            ..Settings::default()
        };
        save(&project_dir.join(DEFAULTS_FILE), &s).unwrap();
        let exe = root.join("test-exe");
        fs::write(&exe, b"test").unwrap();
        let out = root.join("export");
        project.export(&project_dir, &out, &exe).unwrap();
        assert_eq!(load(&out.join(DEFAULTS_FILE)).unwrap(), s);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn settings_round_trip_and_invalid_file() {
        let root = std::env::temp_dir().join(format!("rill-graphics-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let path = root.join(DEFAULTS_FILE);
        assert_eq!(load(&path).unwrap(), Settings::default());
        let mut s = Settings::default();
        s.borderless = true;
        save(&path, &s).unwrap();
        assert_eq!(load(&path).unwrap(), s);
        s.vsync = false;
        save(&path, &s).unwrap();
        assert_eq!(load(&path).unwrap(), s);
        fs::write(&path, b"not json").unwrap();
        assert!(load(&path).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
