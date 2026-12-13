//! Rust source tabs and syntax coloring for the Scripting workspace.
use super::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct Panel {
    workspace: rust_source::Workspace,
    filter: String,
    status: String,
    confirm_discard: bool,
}

fn report(result: std::result::Result<(), String>, success: &str) -> String {
    result.err().unwrap_or_else(|| success.into())
}

pub fn draw(u: &mut e::Ui, panel: &mut Panel, directory: &str, can_open: bool) -> Option<String> {
    let mut lsp_source = None;
    u.collapsing("Rust Source Editor", |u| {
        if u.add_enabled(can_open, e::Button::new("Open Rust workspace"))
            .clicked()
        {
            panel.status = report(
                panel.workspace.load(PathBuf::from(directory)),
                "Workspace opened",
            );
            panel.confirm_discard = false;
        }
        let Some(root) = panel.workspace.root.clone() else {
            u.weak("Choose and trust a Cargo workspace in Rust Tools first.");
            u.label(&panel.status);
            return;
        };
        u.label(root.display().to_string());
        u.horizontal_wrapped(|u| {
            if u.button("Refresh files").clicked() {
                panel.status = report(panel.workspace.refresh(), "Files refreshed");
            }
            u.label(format!("{} Rust files", panel.workspace.files.len()));
        });
        u.add(e::TextEdit::singleline(&mut panel.filter).hint_text("Filter Rust source files"));
        let filter = panel.filter.to_lowercase();
        let mut folders: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
        for path in &panel.workspace.files {
            if path.to_string_lossy().to_lowercase().contains(&filter) {
                let parent = path.parent().unwrap_or(Path::new(""));
                folders
                    .entry(parent.to_owned())
                    .or_default()
                    .push(path.clone());
            }
        }
        let mut open = None;
        e::ScrollArea::vertical()
            .id_salt("rust_file_tree")
            .max_height(110.)
            .show(u, |u| {
                for (folder, paths) in folders {
                    let title = if folder.as_os_str().is_empty() {
                        "Workspace root".into()
                    } else {
                        folder.to_string_lossy().into_owned()
                    };
                    e::CollapsingHeader::new(title)
                        .id_salt(&folder)
                        .default_open(true)
                        .show(u, |u| {
                            for path in paths {
                                let name = path.file_name().unwrap_or_default().to_string_lossy();
                                if u.selectable_label(false, name.as_ref()).clicked() {
                                    open = Some(path.clone());
                                }
                            }
                        });
                }
            });
        if let Some(path) = open {
            panel.status = report(panel.workspace.open(&path), "Source opened");
            panel.confirm_discard = false;
        }
        let mut switch = None;
        u.horizontal_wrapped(|u| {
            for (i, tab) in panel.workspace.tabs.iter().enumerate() {
                let name = tab
                    .relative
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy();
                let label = format!("{}{}", name, if tab.dirty() { " *" } else { "" });
                if u.selectable_label(panel.workspace.active == i, label)
                    .on_hover_text(tab.relative.display().to_string())
                    .clicked()
                {
                    switch = Some(i);
                }
            }
        });
        if let Some(i) = switch {
            panel.workspace.active = i;
            panel.confirm_discard = false;
        }
        if panel.workspace.tabs.is_empty() {
            u.weak("Select a Rust file to open a tab.");
            u.label(&panel.status);
            return;
        }
        let mut save = false;
        let mut close = false;
        let mut discard = false;
        let active = panel.workspace.active;
        let tab = &mut panel.workspace.tabs[active];
        u.label(tab.relative.display().to_string());
        u.horizontal_wrapped(|u| {
            save = u
                .add_enabled(tab.dirty(), e::Button::new("Save file"))
                .clicked();
            close = u.button("Close tab").clicked();
            if tab.dirty() {
                u.checkbox(&mut panel.confirm_discard, "Confirm discard");
                discard = u
                    .add_enabled(panel.confirm_discard, e::Button::new("Discard and close"))
                    .clicked();
            }
            if u.add_enabled(can_open, e::Button::new("Use for LSP"))
                .clicked()
            {
                if Path::new(directory).canonicalize().ok().as_ref() == Some(&root) && !tab.dirty()
                {
                    lsp_source = tab.relative.to_str().map(str::to_owned);
                } else {
                    panel.status =
                        "Save the file and select the same trusted workspace first.".into();
                }
            }
        });
        let width = u.available_width();
        let old = tab.text.clone();
        e::ScrollArea::vertical()
            .id_salt(("rust_source_text", &tab.relative))
            .max_height(220.)
            .show(u, |u| {
                u.add(
                    e::TextEdit::multiline(&mut tab.text)
                        .code_editor()
                        .layouter(&mut highlight)
                        .desired_rows(12)
                        .desired_width(width),
                );
            });
        if tab.text.len() > 256 * 1024 {
            tab.text = old;
            panel.status = "Source limit: 256 KiB".into();
        }
        u.weak(format!(
            "{} lines · {} bytes{}",
            tab.text.lines().count(),
            tab.text.len(),
            if tab.dirty() { " · modified" } else { "" }
        ));
        if save {
            panel.status = report(panel.workspace.save(), "Source saved");
        }
        if close || discard {
            panel.status = report(panel.workspace.close(discard), "Tab closed");
            panel.confirm_discard = false;
        }
        u.label(&panel.status);
        u.weak("Save files explicitly before closing the editor. Reconnect LSP after edits.");
    });
    lsp_source
}

fn highlight(ui: &e::Ui, buf: &dyn e::TextBuffer, width: f32) -> std::sync::Arc<e::Galley> {
    use e::Color32 as C;
    let mut job = e::text::LayoutJob::default();
    let mut text = buf.as_str();
    while let Some(c) = text.chars().next() {
        let mut len = c.len_utf8();
        let color = if text.starts_with("//") {
            len = text.find('\n').unwrap_or(text.len());
            C::from_rgb(143, 160, 181)
        } else if text.starts_with("/*") {
            len = text[2..].find("*/").map_or(text.len(), |n| n + 4);
            C::from_rgb(143, 160, 181)
        } else if c == '"' {
            let mut escaped = false;
            for k in text[len..].chars() {
                len += k.len_utf8();
                if !escaped && k == '"' {
                    break;
                }
                escaped = !escaped && k == '\\';
            }
            C::from_rgb(249, 202, 143)
        } else if c.is_alphanumeric() || c == '_' {
            len = text
                .find(|v: char| !v.is_alphanumeric() && v != '_')
                .unwrap_or(text.len());
            match &text[..len] {
                "fn" | "let" | "mut" | "pub" | "struct" | "enum" | "impl" | "trait" | "use"
                | "mod" | "match" | "if" | "else" | "for" | "while" | "loop" | "return"
                | "async" | "await" | "move" | "const" | "static" | "type" | "where" | "unsafe"
                | "self" | "Self" | "true" | "false" | "ref" | "crate" | "super" | "in" | "as"
                | "dyn" | "break" | "continue" => C::from_rgb(255, 131, 166),
                _ if c.is_ascii_digit() => C::from_rgb(151, 238, 200),
                _ if c.is_uppercase() => C::from_rgb(141, 205, 255),
                _ => C::LIGHT_GRAY,
            }
        } else {
            C::LIGHT_GRAY
        };
        job.append(
            &text[..len],
            0.,
            e::TextFormat::simple(e::FontId::monospace(14.), color),
        );
        text = &text[len..];
    }
    job.wrap.max_width = width;
    ui.fonts_mut(|f| f.layout_job(job))
}
