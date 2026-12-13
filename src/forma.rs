//! Optional local Forma CLI integration. The executable is supplied by the user.
use crate::{Result, asset, err, import_asset};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Read the bounded JSON chunk of a GLB 2.0 file without loading its meshes.
pub fn animation_names(path: &Path) -> Result<Vec<String>> {
    let mut file = File::open(path).map_err(err)?;
    let len = file.metadata().map_err(err)?.len();
    let mut header = [0u8; 20];
    file.read_exact(&mut header).map_err(err)?;
    let word = |i| u32::from_le_bytes(header[i..i + 4].try_into().unwrap());
    let json_len = word(12) as usize;
    if &header[..4] != b"glTF"
        || word(4) != 2
        || u64::from(word(8)) != len
        || word(16) != 0x4e4f534a
        || json_len == 0
        || json_len > 8 * 1024 * 1024
        || json_len % 4 != 0
        || 20 + json_len as u64 > len
    {
        return Err("Invalid GLB 2.0 header or JSON chunk".into());
    }
    let mut json = vec![0; json_len];
    file.read_exact(&mut json).map_err(err)?;
    let root: serde_json::Value = serde_json::from_slice(&json).map_err(err)?;
    if root["asset"]["version"].as_str() != Some("2.0") {
        return Err("Expected glTF 2.0 asset".into());
    }
    Ok(root["animations"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(i, a)| {
            a["name"]
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| format!("Animation {i}"))
        })
        .collect())
}

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Generate a new project asset, without a shell or overwriting existing files.
/// This executes a trusted local binary; it is not an OS security sandbox.
pub fn generate(project: &Path, program: &str, name: &str, script: &str) -> Result<String> {
    if !asset(name) || !name.ends_with(".glb") {
        return Err("Use a simple .glb filename".into());
    }
    if script.trim().is_empty() || script.len() > 128 * 1024 {
        return Err("Expected nonempty Forma-Pipe script up to 128 KiB".into());
    }
    if program.trim().is_empty() {
        return Err("Specify the Forma executable".into());
    }
    if project.join("assets").join(name).exists() {
        return Err(format!("Asset already exists: {name}"));
    }
    let temp = std::env::temp_dir().join(format!("rill-forma-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&temp).map_err(err)?;
    let temp = Scratch(temp);
    let source = temp.0.join("model.forma");
    let output = temp.0.join(name);
    let log = temp.0.join("forma.log");
    fs::write(&source, script).map_err(err)?;
    let stderr = File::create(&log).map_err(err)?;
    let stdout = stderr.try_clone().map_err(err)?;
    let executable = Path::new(program);
    let executable = if executable.is_file() {
        executable.canonicalize().map_err(err)?
    } else {
        executable.to_owned()
    };
    let mut child = Command::new(executable)
        .current_dir(&temp.0)
        .args(["eval", "--strict", "--scene", "--out"])
        .arg(&output)
        .arg(&source)
        .stdin(Stdio::null())
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr))
        .spawn()
        .map_err(|e| format!("Cannot launch Forma: {e}"))?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(status)) => {
                let mut detail = String::new();
                if let Ok(file) = File::open(&log) {
                    let _ = file.take(8192).read_to_string(&mut detail);
                }
                return Err(format!("Forma {status}: {detail}"));
            }
            Ok(None) if start.elapsed() < Duration::from_secs(30) => {
                std::thread::sleep(Duration::from_millis(25));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Forma failed or exceeded 30 seconds".into());
            }
        }
    }
    animation_names(&output)?;
    import_asset(&output, project)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_clip_names() {
        let path = std::env::temp_dir().join(format!("{}.glb", uuid::Uuid::new_v4()));
        let mut json = br#"{"asset":{"version":"2.0"},"animations":[{"name":"Idle"},{}]}"#.to_vec();
        while json.len() % 4 != 0 {
            json.push(b' ');
        }
        let mut glb = b"glTF".to_vec();
        glb.extend(2u32.to_le_bytes());
        glb.extend(((20 + json.len()) as u32).to_le_bytes());
        glb.extend((json.len() as u32).to_le_bytes());
        glb.extend(0x4e4f534au32.to_le_bytes());
        glb.extend(json);
        fs::write(&path, &glb).unwrap();
        assert_eq!(
            animation_names(&path).unwrap(),
            vec!["Idle".to_owned(), "Animation 1".to_owned()]
        );
        fs::write(&path, b"broken").unwrap();
        assert!(animation_names(&path).is_err());
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn rejects_bad_output_before_launch() {
        let dir = std::env::temp_dir();
        assert!(generate(&dir, "missing", "../bad.glb", "a = box(1,1,1)").is_err());
        assert!(generate(&dir, "missing", "model.glb", "").is_err());
    }
}
