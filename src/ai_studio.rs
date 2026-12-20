//! Optional AI panel. Requests run off the UI thread; model output is untrusted text.
use super::{Editor, e, tr};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{
    Mutex,
    mpsc::{self, Receiver},
};
use std::time::SystemTime;

pub const TAB: usize = 17;
const GLB_CAP: u64 = 64 * 1024 * 1024;
const WORKER: &str = include_str!("../tools/ai-studio-worker.py");

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Mesh {
    TripoSr,
    Sculta,
    Forma,
    Existing,
}
impl Mesh {
    fn label(self) -> &'static str {
        match self {
            Self::TripoSr => "TripoSR",
            Self::Sculta => "Sculta + Blender",
            Self::Forma => "Forma",
            Self::Existing => "GLB",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Motion {
    Kimodo,
    Sprong,
    Existing,
}
impl Motion {
    fn label(self) -> &'static str {
        match self {
            Self::Kimodo => "Kimodo · BVH",
            Self::Sprong => "SprongMotion · CPU / BVH",
            Self::Existing => "GLB · Idle / Move",
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Profile {
    main: String,
    backup: String,
    bridge: String,
    remote_model: String,
    mesh_main: Mesh,
    mesh_backup: Mesh,
    motion_main: Motion,
    motion_backup: Motion,
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            main: "gemma4:12b-it-qat".into(),
            backup: "ornith-codex-local:9b".into(),
            bridge: String::new(),
            remote_model: String::new(),
            mesh_main: Mesh::TripoSr,
            mesh_backup: Mesh::Forma,
            motion_main: Motion::Kimodo,
            motion_backup: Motion::Sprong,
        }
    }
}
fn profile_path() -> Option<PathBuf> {
    super::locale::settings_path()
        .filter(|p| p.is_absolute())
        .map(|p| p.with_file_name("ai-studio.json"))
}
fn load_profile() -> Profile {
    let Some(path) = profile_path() else {
        return Profile::default();
    };
    let Ok(meta) = path.symlink_metadata() else {
        return Profile::default();
    };
    if !meta.is_file() || meta.len() > 16_384 {
        return Profile::default();
    }
    fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}
fn save_profile(p: &Profile) -> Result<(), String> {
    let path = profile_path().ok_or("No local configuration directory.")?;
    let dir = path.parent().ok_or("Invalid configuration directory.")?;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!(".ai-{}.tmp", uuid::Uuid::new_v4()));
    let file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)
        .map_err(|e| e.to_string())?;
    let result = (|| {
        let bytes = serde_json::to_vec_pretty(p).map_err(|e| e.to_string())?;
        if bytes.len() > 16_384 {
            return Err("AI profile exceeds 16 KiB.".into());
        }
        let mut file = file;
        file.write_all(&bytes)
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
        drop(file);
        fs::rename(&tmp, &path).map_err(|e| e.to_string())
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

#[derive(Clone, Serialize)]
struct Turn {
    role: &'static str,
    content: String,
}

fn chat_context(chat: &[Turn]) -> &[Turn] {
    let tail = &chat[chat.len().saturating_sub(8)..];
    if tail.first().is_some_and(|turn| turn.role == "assistant") {
        &tail[1..]
    } else {
        tail
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Reply {
    bridge: Option<String>,
    models: Vec<String>,
    tools: Vec<String>,
    artifact: Option<PathBuf>,
    text: String,
    error: Option<String>,
}

#[derive(Clone, Copy)]
enum Task {
    Probe,
    Chat { remote: bool },
    Asset,
}
struct Pending {
    kind: Task,
    rx: Mutex<Receiver<Result<Reply, String>>>,
}
#[derive(Debug, PartialEq, Eq)]
struct Preview {
    path: PathBuf,
    modified: Option<SystemTime>,
    bytes: u64,
    meshes: usize,
    skins: usize,
    materials: usize,
    images: usize,
    clips: Vec<String>,
    bvh: bool,
}

impl Preview {
    fn clip_summary(&self) -> String {
        const VISIBLE: usize = 12;
        let names = self.clips[..self.clips.len().min(VISIBLE)].join(", ");
        let remaining = self.clips.len().saturating_sub(VISIBLE);
        let mut label = format!("GLB · {}: {}", self.clips.len(), names);
        if remaining > 0 {
            label.push_str(&format!(" (+{remaining})"));
        }
        label
    }

    fn size_label(&self) -> String {
        if self.bytes < 1024 {
            format!("{} B", self.bytes)
        } else if self.bytes < 1024 * 1024 {
            format!("{:.1} KiB", self.bytes as f64 / 1024.0)
        } else {
            format!("{:.2} MiB", self.bytes as f64 / (1024.0 * 1024.0))
        }
    }
}

#[derive(Default)]
pub struct Panel {
    profile: Option<Profile>,
    trusted_bridge: bool,
    backup: bool,
    mesh_backup: bool,
    anim_backup: bool,
    remote: bool,
    approve_remote: bool,
    page: u8,
    draft: String,
    inactive_draft: String,
    input_asset: String,
    motion_prompt: String,
    local_chat: Vec<Turn>,
    remote_chat: Vec<Turn>,
    models: Vec<String>,
    tools: Vec<String>,
    status: String,
    preview: Option<Preview>,
    pending: Option<Pending>,
}

fn run_adapter(payload: Value) -> Result<Reply, String> {
    let remote = payload["op"] == "remote";
    let mut command = Command::new(if cfg!(windows) { "python" } else { "python3" });
    command
        .args(["-I", "-B", "-c", WORKER])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if !remote {
        command.env_remove("RILL_AI_REMOTE_TOKEN");
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // No console popup.
    }
    let bytes = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
    if bytes.len() > 65_536 {
        return Err("AI request exceeds 64 KiB.".into());
    }
    let mut child = command
        .spawn()
        .map_err(|_| "Install Python 3 and put it on PATH.")?;
    if let Some(mut input) = child.stdin.take() {
        let _ = input.write_all(&bytes);
    }
    let mut data = Vec::new();
    if let Some(out) = child.stdout.take() {
        out.take(2_097_153)
            .read_to_end(&mut data)
            .map_err(|e| e.to_string())?;
    }
    if data.len() > 2_097_152 {
        let _ = child.kill();
        let _ = child.wait();
        return Err("AI response too large.".into());
    }
    if !child.wait().map_err(|e| e.to_string())?.success() {
        return Err("AI adapter could not finish.".into());
    }
    let reply: Reply = serde_json::from_slice(&data).map_err(|_| "Invalid AI adapter response.")?;
    if let Some(error) = reply.error {
        Err(error)
    } else {
        Ok(reply)
    }
}

impl Panel {
    fn launch(&mut self, ctx: &e::Context, kind: Task, args: Value) -> bool {
        if self.pending.is_some() {
            return false;
        }
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        let worker = std::thread::Builder::new().name("rill-ai-studio".into());
        if worker
            .spawn(move || {
                let _ = tx.send(run_adapter(args));
                ctx.request_repaint();
            })
            .is_err()
        {
            self.status = "Could not start AI worker.".into();
            return false;
        }
        self.pending = Some(Pending {
            kind,
            rx: Mutex::new(rx),
        });
        self.status = tr("Выполняется…").into();
        true
    }

    fn set_remote_mode(&mut self, remote: bool) {
        if self.remote != remote && self.pending.is_none() {
            std::mem::swap(&mut self.draft, &mut self.inactive_draft);
            self.remote = remote;
            self.approve_remote = false;
        }
    }

    fn clear_chat(&mut self) {
        if self.pending.is_some() {
            return;
        }
        if self.remote {
            self.remote_chat.clear();
            self.approve_remote = false;
        } else {
            self.local_chat.clear();
        }
    }

    fn send_chat(
        &mut self,
        model: &str,
        bridge: &str,
        launch: impl FnOnce(&mut Self, Task, Value) -> bool,
    ) {
        let remote = self.remote;
        if remote && !self.approve_remote {
            return;
        }
        let chat = if remote {
            &self.remote_chat
        } else {
            &self.local_chat
        };
        let mut messages = chat_context(chat).to_vec();
        let turn = Turn {
            role: "user",
            content: self.draft.clone(),
        };
        messages.push(turn.clone());
        let approved = self.approve_remote;
        self.approve_remote = false;
        let args = json!({"op":if remote {"remote"}else{"chat"},"approved_remote":approved,
            "bridge":bridge,"model":model,"messages":messages});
        if launch(self, Task::Chat { remote }, args) {
            if remote {
                self.remote_chat.push(turn);
            } else {
                self.local_chat.push(turn);
            }
            self.draft.clear();
        }
    }

    fn poll(&mut self) {
        let Some(p) = &mut self.pending else {
            return;
        };
        let res = match p.rx.get_mut().unwrap_or_else(|e| e.into_inner()).try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Disconnected) => Err("AI worker stopped.".into()),
            Err(mpsc::TryRecvError::Empty) => return,
        };
        let kind = p.kind;
        self.pending = None;
        match (kind, res) {
            (Task::Probe, Ok(r)) => {
                self.models = r.models;
                self.tools = r.tools;
                if let Some(bridge) = r.bridge
                    && let Some(profile) = self.profile.as_mut()
                    && profile.bridge.is_empty()
                {
                    profile.bridge = bridge;
                }
                self.status = if r.text.is_empty() {
                    tr("Проверка завершена").into()
                } else {
                    r.text
                };
            }
            (Task::Chat { remote }, Ok(r)) => {
                let chat = if remote {
                    &mut self.remote_chat
                } else {
                    &mut self.local_chat
                };
                chat.push(Turn {
                    role: "assistant",
                    content: r.text,
                });
                if chat.len() > 14 {
                    chat.drain(..chat.len() - 14);
                }
                self.status = tr("Готово").into();
            }
            (Task::Chat { remote }, Err(e)) => {
                let chat = if remote {
                    &mut self.remote_chat
                } else {
                    &mut self.local_chat
                };
                if let Some(turn) = chat.pop()
                    && self.remote == remote
                    && self.draft.is_empty()
                {
                    self.draft = turn.content;
                }
                self.status = e;
            }
            (Task::Asset, Ok(r)) => {
                if let Some(path) = r.artifact {
                    let previous = self.preview.take();
                    self.stage(path);
                    if self.preview.is_none() {
                        self.preview = previous;
                    }
                } else {
                    self.status = "No output artifact.".into();
                }
            }
            (_, Err(e)) => self.status = e,
        }
    }
    fn asset_pending(&self) -> bool {
        let kind = self.pending.as_ref().map(|p| p.kind);
        matches!(kind, Some(Task::Asset))
    }

    fn set_page(&mut self, page: u8) {
        if self.page == page || self.asset_pending() {
            return;
        }
        self.page = page;
        if self.preview.take().is_some() {
            self.status = tr("Вкладка изменена. Проверьте или создайте файл заново.").into();
        }
    }

    fn set_asset_backup(&mut self, motion: bool, backup: bool) {
        if self.asset_pending() {
            return;
        }
        let current = if motion {
            &mut self.anim_backup
        } else {
            &mut self.mesh_backup
        };
        if *current == backup {
            return;
        }
        *current = backup;
        if self.preview.take().is_some() {
            self.status = tr("Инструмент изменён. Проверьте или создайте файл заново.").into();
        }
    }

    fn clear_stale_preview(&mut self) {
        if self.preview.take().is_some() {
            self.status = tr("Путь изменён. Проверьте файл перед импортом.").into();
        }
    }

    fn stage(&mut self, path: PathBuf) {
        self.preview = None;
        match inspect(&path) {
            Ok(p) => {
                self.preview = Some(p);
                self.status = tr("Проверено. Импорт ещё не выполнен.").into();
            }
            Err(msg) => self.status = msg,
        }
    }
}

fn inspect(p: &Path) -> Result<Preview, String> {
    if !p.is_absolute() {
        return Err("Enter an absolute file path.".into());
    }
    let meta = p.symlink_metadata().map_err(|_| "File is unavailable.")?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > GLB_CAP {
        return Err("Expected a regular file up to 64 MiB.".into());
    }
    match p
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("bvh") => {
            let mut reader = fs::File::open(p).map_err(|e| e.to_string())?.take(24);
            let mut head = Vec::new();
            reader.read_to_end(&mut head).map_err(|e| e.to_string())?;
            if !String::from_utf8_lossy(&head)
                .trim_start_matches('\u{feff}')
                .trim_start()
                .starts_with("HIERARCHY")
            {
                return Err("Not a BVH skeleton animation.".into());
            }
            Ok(Preview {
                path: p.into(),
                modified: meta.modified().ok(),
                bytes: meta.len(),
                meshes: 0,
                skins: 0,
                materials: 0,
                images: 0,
                clips: vec![],
                bvh: true,
            })
        }
        Some("glb") => {
            let mut file = fs::File::open(p).map_err(|e| e.to_string())?;
            let mut header = [0u8; 20];
            file.read_exact(&mut header)
                .map_err(|_| "Invalid GLB header.")?;
            let word = |i: usize| u32::from_le_bytes(header[i..i + 4].try_into().unwrap()) as u64;
            let n = word(12);
            if &header[..4] != b"glTF"
                || word(4) != 2
                || word(8) != meta.len()
                || &header[16..20] != b"JSON"
                || n == 0
                || !n.is_multiple_of(4)
                || n > 4_194_304
                || n + 20 > meta.len()
            {
                return Err("Invalid GLB file or metadata exceeds 4 MiB.".into());
            }
            let mut data = vec![0; n as usize];
            file.read_exact(&mut data)
                .map_err(|_| "Truncated GLB metadata.")?;
            let data: Value = serde_json::from_slice(&data).map_err(|_| "Invalid GLB metadata.")?;
            for key in ["buffers", "images"] {
                if data[key]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|entry| entry.get("uri").is_some()))
                {
                    return Err("Only self-contained GLB files are supported.".into());
                }
            }
            let meshes = data["meshes"].as_array().map_or(0, Vec::len);
            if meshes == 0 {
                return Err("GLB has no meshes.".into());
            }
            let clips = rill::forma::animation_names(p)?;
            Ok(Preview {
                path: p.into(),
                modified: meta.modified().ok(),
                bytes: meta.len(),
                meshes,
                skins: data["skins"].as_array().map_or(0, Vec::len),
                materials: data["materials"].as_array().map_or(0, Vec::len),
                images: data["images"].as_array().map_or(0, Vec::len),
                clips,
                bvh: false,
            })
        }
        _ => Err("Choose a GLB or BVH file.".into()),
    }
}

fn import_preview(staged: &mut Option<Preview>, project: &Path) -> Result<String, String> {
    let preview = staged.take().ok_or("Check the file before importing.")?;
    // Keep a preview only while the source still passes inspection.
    let checked = inspect(&preview.path)?;
    let changed = checked != preview;
    let checked = staged.insert(checked);
    if checked.bvh {
        return Err(
            "BVH requires retargeting in Blender; import the resulting animated GLB.".into(),
        );
    }
    if changed {
        return Err(tr("Файл изменился. Проверьте предпросмотр перед импортом.").into());
    }
    let dir = project.join("assets");
    if dir.symlink_metadata().is_ok_and(|m| !m.is_dir()) {
        return Err("Invalid assets directory.".into());
    }
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let name = format!("AI-{}.glb", uuid::Uuid::new_v4());
    let path = dir.join(&name);
    let mut src = fs::File::open(&checked.path).map_err(|e| e.to_string())?;
    let mut dst = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| e.to_string())?;
    let result = std::io::copy(&mut src, &mut dst).and_then(|_| dst.sync_all());
    drop(dst);
    if let Err(e) = result {
        let _ = fs::remove_file(path);
        return Err(e.to_string());
    }
    Ok(name)
}

fn select_mesh(u: &mut e::Ui, id: &str, v: &mut Mesh) {
    e::ComboBox::from_id_salt(id)
        .selected_text(v.label())
        .show_ui(u, |u| {
            for i in [Mesh::TripoSr, Mesh::Forma, Mesh::Sculta, Mesh::Existing] {
                u.selectable_value(v, i, i.label());
            }
        });
}
fn select_motion(u: &mut e::Ui, id: &str, v: &mut Motion) {
    e::ComboBox::from_id_salt(id)
        .selected_text(v.label())
        .show_ui(u, |u| {
            for i in [Motion::Kimodo, Motion::Sprong, Motion::Existing] {
                u.selectable_value(v, i, i.label());
            }
        });
}

pub fn draw(u: &mut e::Ui, ed: &mut Editor) {
    let p = &mut ed.work.ai;
    if p.profile.is_none() {
        p.profile = Some(load_profile());
    }
    p.poll();
    let mut profile = p.profile.take().unwrap_or_default();
    let busy = p.pending.is_some();
    let mut go_forma = false;
    let mut import = false;
    u.horizontal_wrapped(|u| {
        u.heading(tr("Студия ИИ"));
        if u.add_enabled(!busy, e::Button::new(tr("Быстрое подключение")))
            .clicked()
        {
            p.launch(
                u.ctx(),
                Task::Probe,
                json!({"op":"probe","bridge":profile.bridge}),
            );
        }
        let mut page = p.page;
        u.add_enabled_ui(!p.asset_pending(), |u| {
            for (i, label) in ["Чат", "3D-модели", "Анимации", "Настройки ИИ"]
                .iter()
                .enumerate()
            {
                u.selectable_value(&mut page, i as u8, tr(label));
            }
        });
        p.set_page(page);
    });
    if p.page != 0 {
        p.approve_remote = false;
    }
    if !p.status.is_empty() {
        u.label(&p.status);
    }
    if !p.models.is_empty() || !p.tools.is_empty() {
        u.weak(format!(
            "Ollama: {}  •  {}",
            p.models.join(", "),
            p.tools.join(" · ")
        ));
    }
    match p.page {
        3 => {
            u.label(tr(
                "Профиль хранится на этом ПК, не в проекте. Секреты и чат не сохраняются.",
            ));
            u.horizontal_wrapped(|u| {
                u.label(tr("Основная текстовая"));
                u.text_edit_singleline(&mut profile.main);
                u.label(tr("Резервная текстовая"));
                u.text_edit_singleline(&mut profile.backup);
            });
            u.horizontal_wrapped(|u| {
                u.label(tr("Основной 3D"));
                select_mesh(u, "ai mesh main", &mut profile.mesh_main);
                u.label(tr("Резервный 3D"));
                select_mesh(u, "ai mesh backup", &mut profile.mesh_backup);
                u.label(tr("Основная анимация"));
                select_motion(u, "ai motion main", &mut profile.motion_main);
                u.label(tr("Резервная анимация"));
                select_motion(u, "ai motion backup", &mut profile.motion_backup);
            });
            u.label("Skyward Asset Bridge");
            if u.text_edit_singleline(&mut profile.bridge).changed() {
                p.trusted_bridge = false;
            }
            u.checkbox(
                &mut p.trusted_bridge,
                tr("Доверяю локальной папке Bridge для запуска инструментов"),
            );
            u.label("OpenAI API · RILL_AI_REMOTE_TOKEN");
            u.add(
                e::TextEdit::singleline(&mut profile.remote_model)
                    .hint_text(tr("Имя облачной модели")),
            );
            if u.button(tr("Сохранить профиль на этом ПК")).clicked() {
                p.status =
                    save_profile(&profile).map_or_else(|e| e, |()| tr("Профиль сохранён").into());
            }
        }
        1 | 2 => {
            let motion = p.page == 2;
            let mut backup = if motion { p.anim_backup } else { p.mesh_backup };
            if u.add_enabled(
                !busy,
                e::Checkbox::new(&mut backup, tr("Использовать резервный инструмент")),
            )
            .changed()
            {
                p.set_asset_backup(motion, backup);
            }
            let (op, id) = if motion {
                let model = if p.anim_backup {
                    profile.motion_backup
                } else {
                    profile.motion_main
                };
                (
                    match model {
                        Motion::Kimodo => "kimodo",
                        Motion::Sprong => "sprong",
                        Motion::Existing => "existing",
                    },
                    model.label(),
                )
            } else {
                let model = if p.mesh_backup {
                    profile.mesh_backup
                } else {
                    profile.mesh_main
                };
                (
                    match model {
                        Mesh::TripoSr => "triposr",
                        Mesh::Sculta => "sculta",
                        Mesh::Forma => "forma",
                        Mesh::Existing => "existing",
                    },
                    model.label(),
                )
            };
            u.strong(id);
            if op == "forma" {
                go_forma = u
                    .add_enabled(!busy, e::Button::new(tr("Открыть Forma")))
                    .clicked();
            } else {
                let source = if matches!(op, "kimodo" | "sprong") {
                    &mut p.motion_prompt
                } else {
                    &mut p.input_asset
                };
                let hint = match op {
                    "kimodo" | "sprong" => tr("Описание движения"),
                    "triposr" => tr("Полный путь к PNG / JPG / WebP"),
                    "sculta" => tr("Полный путь к .sculta"),
                    _ => tr("Полный путь к GLB / BVH"),
                };
                let edited = u
                    .add(
                        e::TextEdit::singleline(source)
                            .hint_text(hint)
                            .desired_width(f32::INFINITY),
                    )
                    .changed();
                if op == "existing" {
                    let check = u
                        .add_enabled(!busy, e::Button::new(tr("Проверить файл")))
                        .clicked()
                        .then(|| PathBuf::from(source.trim()));
                    if edited {
                        p.clear_stale_preview();
                    }
                    if let Some(path) = check {
                        p.stage(path);
                    }
                } else if u
                    .add_enabled(
                        !busy && p.trusted_bridge && !source.trim().is_empty(),
                        e::Button::new(tr("Запустить локально")),
                    )
                    .clicked()
                {
                    let args = json!({"op":op,"source":source,"bridge":profile.bridge,"trusted_bridge":p.trusted_bridge});
                    p.launch(u.ctx(), Task::Asset, args);
                }
                if op != "existing" && !p.trusted_bridge {
                    u.weak(tr(
                        "Проверьте папку Bridge и подтвердите доверие в настройках ИИ.",
                    ));
                }
            }
            if let Some(asset) = &p.preview {
                u.separator();
                u.weak(tr("Последний проверенный файл"));
                u.strong(asset.path.file_name().unwrap_or_default().to_string_lossy());
                if asset.bvh {
                    u.label(format!("BVH · {}", asset.size_label()));
                    u.weak(tr(
                        "BVH: в Blender перенесите движение на скелет героя и экспортируйте GLB.",
                    ));
                    if u.button(tr("Скопировать путь к BVH")).clicked() {
                        u.ctx().copy_text(asset.path.display().to_string());
                    }
                } else {
                    u.label(format!(
                        "{}: {} · {}",
                        tr("Мешей"),
                        asset.meshes,
                        asset.size_label()
                    ));
                    u.label(format!(
                        "{}: {} · {}: {}",
                        tr("Материалов"),
                        asset.materials,
                        tr("Изображений в GLB"),
                        asset.images
                    ));
                    if asset.skins == 0 {
                        u.weak(tr("Нет данных привязки меша к костям (GLB skins)."));
                    } else {
                        u.label(format!(
                            "{}: {}",
                            tr("Привязок к скелету (skins)"),
                            asset.skins
                        ));
                    }
                    if asset.clips.is_empty() {
                        u.label(tr("GLB без клипов"));
                    } else {
                        u.label(asset.clip_summary());
                        if u.button(tr("Скопировать имена клипов")).clicked()
                        {
                            u.ctx().copy_text(asset.clips.join("\n"));
                        }
                    }
                    import = u
                        .add_enabled(!busy, e::Button::new(tr("Импортировать копию GLB")))
                        .clicked();
                }
            }
        }
        _ => {
            // A pending reply belongs to the mode that launched it. Keep the
            // composer in that mode until poll() has applied the result.
            let mut remote = p.remote;
            if u.add_enabled(
                !busy,
                e::Checkbox::new(&mut remote, tr("Облачный OpenAI API")),
            )
            .changed()
            {
                p.set_remote_mode(remote);
            }
            if p.remote {
                u.weak(tr(
                    "Только этот облачный чат отправляется в OpenAI API. Возможны расходы.",
                ));
            } else {
                u.checkbox(&mut p.backup, tr("Использовать резервную модель"));
            }
            let model = if p.remote {
                &profile.remote_model
            } else if p.backup {
                &profile.backup
            } else {
                &profile.main
            };
            u.weak(model);
            let chat = if p.remote {
                &p.remote_chat
            } else {
                &p.local_chat
            };
            u.weak(format!(
                "{}: {}/{}",
                tr("Предыдущих сообщений в следующем запросе"),
                chat_context(chat).len(),
                chat.len()
            ));
            e::ScrollArea::vertical()
                .id_salt("ai chat log")
                .max_height(140.)
                .stick_to_bottom(true)
                .show(u, |u| {
                    for t in chat.iter() {
                        u.label(format!(
                            "{}: {}",
                            if t.role == "user" { tr("Вы") } else { "AI" },
                            t.content
                        ));
                    }
                });
            if u.add(
                e::TextEdit::multiline(&mut p.draft)
                    .char_limit(4096)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY)
                    .hint_text(tr("Напишите сообщение")),
            )
            .changed()
            {
                p.approve_remote = false;
            }
            let ready = !busy && !p.draft.trim().is_empty() && !model.trim().is_empty();
            if p.remote {
                u.add_enabled(
                    ready,
                    e::Checkbox::new(
                        &mut p.approve_remote,
                        tr("Разрешаю отправить этот запрос и указанный объём истории"),
                    ),
                );
            }
            let mut send = false;
            u.horizontal(|u| {
                if u.add_enabled(!busy, e::Button::new(tr("Очистить чат")))
                    .clicked()
                {
                    p.clear_chat();
                }
                let allowed = ready && (!p.remote || p.approve_remote);
                send = u
                    .add_enabled(allowed, e::Button::new(tr("Отправить")))
                    .clicked();
            });
            if send {
                p.send_chat(model, &profile.bridge, |p, kind, args| {
                    p.launch(u.ctx(), kind, args)
                });
            }
        }
    }
    p.profile = Some(profile);
    if go_forma {
        ed.work.tab = 7;
        ed.work.hide_bottom = false;
    }
    if import {
        match import_preview(&mut ed.work.ai.preview, &ed.dir) {
            Ok(name) => {
                ed.refresh();
                ed.work.selected_asset = Some(name);
                ed.work.file_filter.clear();
                ed.work.asset_filter = super::workbench::AssetFilter::All;
                ed.work.tab = 8;
                ed.info = tr("Импортировано без замены файлов").into();
            }
            Err(e) => ed.work.ai.status = e,
        }
    }
}

pub fn open(ed: &mut Editor, settings: bool) {
    ed.work.tab = TAB;
    ed.work.hide_bottom = false;
    ed.work.focus_mode = false;
    ed.work.code = false;
    ed.work.animate = false;
    ed.work.scrub = false;
    if settings {
        ed.work.ai.page = 3;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(path: &Path, metadata: Value) {
        let mut data = serde_json::to_vec(&metadata).unwrap();
        while !data.len().is_multiple_of(4) {
            data.push(b' ');
        }
        let mut raw = b"glTF".to_vec();
        raw.extend(2u32.to_le_bytes());
        raw.extend((20u32 + data.len() as u32).to_le_bytes());
        raw.extend((data.len() as u32).to_le_bytes());
        raw.extend(b"JSON");
        raw.extend(data);
        fs::write(path, raw).unwrap();
    }
    #[test]
    fn asset_preview_does_not_follow_tab_switches() {
        let root = std::env::temp_dir().join(format!("rill-ai-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let file = root.join("asset.glb");
        fixture(&file, json!({"asset":{"version":"2.0"},"meshes":[{}]}));
        let mut p = Panel {
            page: 1,
            ..Panel::default()
        };
        let (tx, rx) = mpsc::channel();
        p.pending = Some(Pending {
            kind: Task::Asset,
            rx: Mutex::new(rx),
        });
        p.set_page(2);
        assert_eq!(p.page, 1);
        tx.send(Ok(Reply {
            artifact: Some(file.clone()),
            ..Reply::default()
        }))
        .unwrap_or_else(|_| panic!("panel dropped the pending receiver"));
        p.poll();
        assert_eq!(p.preview.as_ref().unwrap().path, file);
        p.set_page(1);
        assert!(p.preview.is_some());
        p.set_page(2);
        assert_eq!(p.page, 2);
        assert!(p.preview.is_none());
        assert!(!root.join("assets").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn switching_asset_tools_invalidates_preview_but_not_pending_work() {
        let root = std::env::temp_dir().join(format!("rill-ai-tool-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let file = root.join("asset.glb");
        fixture(&file, json!({"asset":{"version":"2.0"},"meshes":[{}]}));
        for motion in [false, true] {
            let mut p = Panel::default();
            p.stage(file.clone());
            p.set_asset_backup(motion, false);
            assert!(p.preview.is_some());

            let (tx, rx) = mpsc::channel();
            p.pending = Some(Pending {
                kind: Task::Asset,
                rx: Mutex::new(rx),
            });
            p.set_asset_backup(motion, true);
            assert!(!p.anim_backup && !p.mesh_backup);
            assert!(p.preview.is_some());
            tx.send(Ok(Reply {
                artifact: Some(file.clone()),
                ..Reply::default()
            }))
            .unwrap_or_else(|_| panic!("panel dropped the pending receiver"));
            p.poll();
            assert!(p.preview.is_some());

            p.set_asset_backup(motion, true);
            assert_eq!(p.anim_backup, motion);
            assert_eq!(p.mesh_backup, !motion);
            assert!(p.preview.is_none());
            p.stage(file.clone());
            p.set_asset_backup(motion, false);
            assert!(p.preview.is_none());
            assert!(!p.anim_backup && !p.mesh_backup);
        }
        assert!(!root.join("assets").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn failed_asset_generation_keeps_last_checked_file() {
        let root = std::env::temp_dir().join(format!("rill-ai-keep-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let first = root.join("first.glb");
        let next = root.join("next.glb");
        for file in [&first, &next] {
            fixture(file, json!({"asset":{"version":"2.0"},"meshes":[{}]}));
        }
        let mut p = Panel::default();
        p.stage(first.clone());
        let reply = |p: &mut Panel, response| {
            let (tx, rx) = mpsc::channel();
            p.pending = Some(Pending {
                kind: Task::Asset,
                rx: Mutex::new(rx),
            });
            tx.send(response)
                .unwrap_or_else(|_| panic!("panel dropped the pending receiver"));
            p.poll();
        };
        reply(&mut p, Err("Asset generation failed.".into()));
        assert_eq!(p.status, "Asset generation failed.");
        assert_eq!(p.preview.as_ref().unwrap().path, first);
        reply(&mut p, Ok(Reply::default()));
        assert_eq!(p.status, "No output artifact.");
        assert_eq!(p.preview.as_ref().unwrap().path, first);
        reply(
            &mut p,
            Ok(Reply {
                artifact: Some(root.join("missing.glb")),
                ..Reply::default()
            }),
        );
        assert_eq!(p.status, "File is unavailable.");
        assert_eq!(p.preview.as_ref().unwrap().path, first);
        reply(
            &mut p,
            Ok(Reply {
                artifact: Some(next.clone()),
                ..Reply::default()
            }),
        );
        assert_eq!(p.preview.as_ref().unwrap().path, next);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn inspect_rejects_external_resources_and_copies_without_overwrite() {
        let root = std::env::temp_dir().join(format!("rill-ai-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let file = root.join("test.glb");
        fixture(
            &file,
            json!({"asset":{"version":"2.0"},"meshes":[{}],"images":[{"uri":"https://example.test/texture.png"}]}),
        );
        assert!(inspect(&file).unwrap_err().contains("self-contained"));
        fixture(
            &file,
            json!({"asset":{"version":"2.0"},"meshes":[{}],"animations":[{"name":"Idle"},{"name":"Move"}]}),
        );
        let mut p = Some(inspect(&file).unwrap());
        assert_eq!(p.as_ref().unwrap().clips, ["Idle", "Move"]);
        assert!(!root.join("assets").exists());
        let a = import_preview(&mut p, &root).unwrap();
        let b = import_preview(&mut p, &root).unwrap();
        assert_ne!(a, b);
        assert_eq!(
            fs::read(root.join("assets").join(a)).unwrap(),
            fs::read(&file).unwrap()
        );
        fs::remove_dir_all(root).unwrap();
    }
    fn pending_local_chat(p: &mut Panel, content: &str) -> mpsc::Sender<Result<Reply, String>> {
        p.local_chat.push(Turn {
            role: "user",
            content: content.into(),
        });
        let (tx, rx) = mpsc::channel();
        p.pending = Some(Pending {
            kind: Task::Chat { remote: false },
            rx: Mutex::new(rx),
        });
        tx
    }

    #[test]
    fn local_timeout_restores_the_draft_and_allows_a_successful_retry() {
        let mut p = Panel::default();
        let tx = pending_local_chat(&mut p, "local draft");
        p.poll();
        assert!(p.pending.is_some());
        tx.send(Err("Local request exceeded its time limit.".into()))
            .unwrap_or_else(|_| panic!("panel dropped the pending receiver"));
        p.poll();
        assert!(p.pending.is_none());
        assert_eq!(p.draft, "local draft");
        assert_eq!(p.status, "Local request exceeded its time limit.");
        assert!(p.local_chat.is_empty());
        assert!(p.remote_chat.is_empty());

        let draft = std::mem::take(&mut p.draft);
        let retry = pending_local_chat(&mut p, &draft);
        retry
            .send(Ok(Reply {
                text: "local answer".into(),
                ..Reply::default()
            }))
            .unwrap_or_else(|_| panic!("panel dropped the retry receiver"));
        p.poll();
        assert!(p.pending.is_none());
        assert!(p.draft.is_empty());
        assert_eq!(p.local_chat.len(), 2);
        assert_eq!(p.local_chat[1].role, "assistant");
        assert_eq!(p.local_chat[1].content, "local answer");
        assert!(p.remote_chat.is_empty());
    }

    #[test]
    fn a_failed_local_request_never_refills_the_cloud_composer() {
        let mut p = Panel {
            remote: true,
            ..Panel::default()
        };
        let tx = pending_local_chat(&mut p, "local draft");
        tx.send(Err("Local request failed.".into()))
            .unwrap_or_else(|_| panic!("panel dropped the pending receiver"));
        p.poll();
        assert!(p.pending.is_none());
        assert!(p.draft.is_empty());
        assert!(p.local_chat.is_empty());
        assert!(p.remote_chat.is_empty());
    }

    #[test]
    fn chat_start_failure_keeps_draft_without_a_ghost_turn() {
        for remote in [false, true] {
            let mut p = Panel {
                remote,
                approve_remote: remote,
                draft: "unsent draft".into(),
                ..Panel::default()
            };
            p.send_chat("fixture", "", |p, kind, args| {
                assert!(matches!(kind, Task::Chat { remote: mode } if mode == remote));
                assert_eq!(args["messages"][0]["content"], "unsent draft");
                assert_eq!(args["approved_remote"], remote);
                p.status = "Could not start AI worker.".into();
                false
            });
            assert_eq!(p.draft, "unsent draft");
            assert!(p.local_chat.is_empty() && p.remote_chat.is_empty());
            assert!(!p.approve_remote);
            assert!(p.pending.is_none());
            p.approve_remote = remote;
            p.send_chat("fixture", "", |_, _, args| {
                assert_eq!(args["messages"].as_array().unwrap().len(), 1);
                true
            });
            assert!(p.draft.is_empty());
            let chat = if remote {
                &p.remote_chat
            } else {
                &p.local_chat
            };
            assert_eq!(chat.len(), 1);
            assert_eq!(chat[0].content, "unsent draft");
        }
    }

    #[test]
    fn clearing_remote_history_requires_fresh_approval() {
        let turn = Turn {
            role: "user",
            content: "previous message".into(),
        };
        let mut p = Panel {
            remote: true,
            approve_remote: true,
            draft: "unsent prompt".into(),
            local_chat: vec![turn.clone()],
            remote_chat: vec![turn],
            ..Panel::default()
        };
        p.clear_chat();
        assert!(!p.approve_remote);
        assert!(p.remote_chat.is_empty());
        assert_eq!(p.local_chat.len(), 1);
        p.send_chat("fixture", "", |_, _, _| panic!("unapproved upload"));
        assert_eq!(p.draft, "unsent prompt");
        p.approve_remote = true;
        p.send_chat("fixture", "", |_, _, args| {
            assert_eq!(args["messages"].as_array().unwrap().len(), 1);
            assert_eq!(args["messages"][0]["content"], "unsent prompt");
            true
        });
        assert!(!p.approve_remote);
    }

    #[test]
    fn chat_mode_switch_keeps_separate_drafts_and_resets_approval() {
        let mut p = Panel {
            draft: "local unsent".into(),
            ..Panel::default()
        };
        p.set_remote_mode(true);
        assert!(p.draft.is_empty());
        p.draft = "cloud unsent".into();
        p.approve_remote = true;
        p.set_remote_mode(false);
        assert_eq!(p.draft, "local unsent");
        assert!(!p.approve_remote);

        let _pending = pending_local_chat(&mut p, "local pending");
        p.set_remote_mode(true);
        assert!(!p.remote);
        assert_eq!(p.draft, "local unsent");
        p.pending = None;

        p.set_remote_mode(true);
        assert_eq!(p.draft, "cloud unsent");
        assert!(!p.approve_remote);
        p.set_remote_mode(false);
        assert_eq!(p.draft, "local unsent");
    }

    #[test]
    fn chat_context_counter_matches_payload_for_both_modes() {
        for remote in [false, true] {
            let history = (0..14)
                .map(|n| Turn {
                    role: if n % 2 == 0 { "user" } else { "assistant" },
                    content: format!("turn {n}"),
                })
                .collect::<Vec<_>>();
            assert!(chat_context(&[]).is_empty());
            assert_eq!(chat_context(&history[1..]).len(), 8);
            assert_eq!(chat_context(&history[..13]).len(), 7);
            assert_eq!(chat_context(&history[..13])[0].content, "turn 6");

            let mut p = Panel {
                remote,
                approve_remote: remote,
                draft: "new prompt".into(),
                ..Panel::default()
            };
            let (active, inactive) = if remote {
                (&mut p.remote_chat, &mut p.local_chat)
            } else {
                (&mut p.local_chat, &mut p.remote_chat)
            };
            active.extend(history);
            inactive.push(Turn {
                role: "user",
                content: "other mode".into(),
            });
            let expected = serde_json::to_value(chat_context(active)).unwrap();
            p.send_chat("fixture", "", |_, _, args| {
                let sent = args["messages"].as_array().unwrap();
                assert_eq!(&sent[..8], expected.as_array().unwrap().as_slice());
                assert_eq!(sent.len(), 9);
                assert_eq!(sent[8]["content"], "new prompt");
                true
            });
        }
    }

    #[test]
    fn asset_clip_summary_marks_names_omitted_from_preview() {
        let mut p = Preview {
            path: PathBuf::from("hero.glb"),
            modified: None,
            bytes: 42,
            meshes: 1,
            skins: 0,
            materials: 0,
            images: 0,
            clips: (1..=12).map(|i| format!("Move{i:02}")).collect(),
            bvh: false,
        };
        assert!(p.clip_summary().ends_with("Move12"));
        p.clips.extend(["Cast".into(), "Landing".into()]);
        let label = p.clip_summary();
        assert!(label.starts_with("GLB · 14: Move01, "));
        assert!(label.ends_with("Move12 (+2)"));
        assert!(!label.contains("Cast"));
        assert!(p.clips.join("\n").ends_with("Cast\nLanding"));
    }

    #[test]
    fn glb_preview_rejects_misaligned_json_chunk() {
        let root = std::env::temp_dir().join(format!("rill-ai-align-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let file = root.join("asset.glb");
        fixture(&file, json!({"asset":{"version":"2.0"},"meshes":[{}]}));
        assert!(inspect(&file).is_ok());

        let mut raw = fs::read(&file).unwrap();
        raw.push(b' ');
        let len = raw.len() as u32;
        raw[8..12].copy_from_slice(&len.to_le_bytes());
        raw[12..16].copy_from_slice(&(len - 20).to_le_bytes());
        fs::write(&file, raw).unwrap();

        let mut panel = Panel::default();
        panel.stage(file);
        assert!(panel.preview.is_none());
        assert!(panel.status.contains("Invalid GLB"));
        assert!(!root.join("assets").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn asset_preview_reports_mesh_count_and_file_size() {
        let root = std::env::temp_dir().join(format!("rill-ai-preview-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let file = root.join("модель.glb");
        fixture(
            &file,
            json!({"asset":{"version":"2.0"},"meshes":[{},{}],"animations":[{"name":"Idle"}]}),
        );
        let p = inspect(&file).unwrap();
        assert_eq!(p.meshes, 2);
        assert_eq!((p.materials, p.images), (0, 0));
        assert_eq!(p.clips, ["Idle"]);
        assert_eq!(p.bytes, fs::metadata(&file).unwrap().len());
        assert_eq!(p.size_label(), format!("{} B", p.bytes));
        let p = Preview { bytes: 1536, ..p };
        assert_eq!(p.size_label(), "1.5 KiB");
        let p = Preview {
            bytes: 2 * 1024 * 1024,
            ..p
        };
        assert_eq!(p.size_label(), "2.00 MiB");
        assert!(!root.join("assets").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn asset_preview_reports_material_and_embedded_image_counts() {
        let root = std::env::temp_dir().join(format!("rill-ai-look-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let file = root.join("appearance.glb");
        fixture(
            &file,
            json!({
                "asset": {"version": "2.0"},
                "meshes": [{}],
                "materials": [{"name": "Jacket"}, {"name": "Boots"}],
                "images": [{"bufferView": 0, "mimeType": "image/png"}]
            }),
        );
        let p = inspect(&file).unwrap();
        assert_eq!((p.materials, p.images), (2, 1));
        assert!(!root.join("assets").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn glb_skin_count_is_independent_of_clips_and_refreshes_before_copy() {
        let root = std::env::temp_dir().join(format!("rill-ai-skin-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let file = root.join("rig.glb");
        fixture(
            &file,
            json!({"asset":{"version":"2.0"},"meshes":[{}],"other":[{"joints":[0]}]}),
        );
        let mut p = Some(inspect(&file).unwrap());
        assert_eq!(p.as_ref().unwrap().skins, 0);
        assert!(p.as_ref().unwrap().clips.is_empty());
        fixture(
            &file,
            json!({"asset":{"version":"2.0"},"meshes":[{}],"skins":[{"joints":[0]}]}),
        );
        assert_eq!(
            fs::metadata(&file).unwrap().len(),
            p.as_ref().unwrap().bytes
        );
        assert!(import_preview(&mut p, &root).is_err());
        assert_eq!(p.as_ref().unwrap().skins, 1);
        assert!(p.as_ref().unwrap().clips.is_empty());
        assert!(!root.join("assets").exists());
        assert!(import_preview(&mut p, &root).is_ok());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn path_edit_clears_previous_asset_preview() {
        let root = std::env::temp_dir().join(format!("rill-ai-path-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let first = root.join("first.glb");
        let second = root.join("second.glb");
        for file in [&first, &second] {
            fixture(file, json!({"asset":{"version":"2.0"},"meshes":[{}]}));
        }
        let mut panel = Panel::default();
        panel.stage(first.clone());
        assert_eq!(panel.preview.as_ref().unwrap().path, first);
        panel.clear_stale_preview();
        assert!(panel.preview.is_none());
        panel.stage(second.clone());
        assert_eq!(panel.preview.as_ref().unwrap().path, second);
        assert!(!root.join("assets").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn changed_glb_metadata_refreshes_preview_before_copy() {
        let root = std::env::temp_dir().join(format!("rill-ai-refresh-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let file = root.join("test.glb");
        fixture(
            &file,
            json!({"asset":{"version":"2.0"},"meshes":[{}],"animations":[{"name":"Idle"}]}),
        );
        let mut preview = Some(inspect(&file).unwrap());
        fixture(
            &file,
            json!({"asset":{"version":"2.0"},"meshes":[{}],"animations":[{"name":"Walk"}]}),
        );
        assert_eq!(
            fs::metadata(&file).unwrap().len(),
            preview.as_ref().unwrap().bytes
        );
        assert!(import_preview(&mut preview, &root).is_err());
        assert_eq!(preview.as_ref().unwrap().clips, ["Walk"]);
        assert!(!root.join("assets").exists());
        let name = import_preview(&mut preview, &root).unwrap();
        assert_eq!(
            fs::read(root.join("assets").join(name)).unwrap(),
            fs::read(file).unwrap()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn same_size_glb_resave_requires_new_import_confirmation() {
        let root = std::env::temp_dir().join(format!("rill-ai-resave-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let file = root.join("asset.glb");
        let write_at = |name, seconds| {
            fixture(
                &file,
                json!({"asset":{"version":"2.0"},"meshes":[{"name":name}]}),
            );
            let time = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(seconds);
            fs::OpenOptions::new()
                .write(true)
                .open(&file)
                .unwrap()
                .set_times(fs::FileTimes::new().set_modified(time))
                .unwrap();
        };
        write_at("Front", 1_700_000_000);
        let mut preview = Some(inspect(&file).unwrap());
        write_at("Other", 1_700_000_010);
        let current = inspect(&file).unwrap();
        assert_eq!(current.bytes, preview.as_ref().unwrap().bytes);
        assert!(import_preview(&mut preview, &root).is_err());
        assert_eq!(preview.as_ref().unwrap().modified, current.modified);
        assert!(!root.join("assets").exists());
        let name = import_preview(&mut preview, &root).unwrap();
        assert_eq!(
            fs::read(root.join("assets").join(name)).unwrap(),
            fs::read(&file).unwrap()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn invalid_source_clears_asset_preview_but_destination_error_does_not() {
        let root = std::env::temp_dir().join(format!("rill-ai-source-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let file = root.join("asset.glb");
        let assets = root.join("assets");
        fixture(&file, json!({"asset":{"version":"2.0"},"meshes":[{}]}));
        let mut preview = Some(inspect(&file).unwrap());
        fs::write(&assets, "blocked").unwrap();
        assert!(import_preview(&mut preview, &root).is_err());
        assert!(preview.is_some());
        fs::remove_file(&assets).unwrap();

        fs::write(&file, b"not a GLB").unwrap();
        assert!(import_preview(&mut preview, &root).is_err());
        assert!(preview.is_none());
        assert!(!assets.exists());

        fixture(&file, json!({"asset":{"version":"2.0"},"meshes":[{}]}));
        preview = Some(inspect(&file).unwrap());
        fs::remove_file(&file).unwrap();
        assert!(import_preview(&mut preview, &root).is_err());
        assert!(preview.is_none());
        assert!(!assets.exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn bvh_needs_retargeting() {
        let root = std::env::temp_dir().join(format!("rill-bvh-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let file = root.join("walk.bvh");
        fs::write(&file, b"HIERARCHY\nROOT Hips\n").unwrap();
        let mut preview = Some(inspect(&file).unwrap());
        assert!(import_preview(&mut preview, &root).is_err());
        assert!(preview.is_some());
        assert!(!root.join("assets").exists());
        fs::remove_dir_all(root).unwrap();
    }
}
