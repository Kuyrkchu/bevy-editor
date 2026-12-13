use super::*;
#[derive(Default)]
pub struct Panel {
    id: Option<uuid::Uuid>,
    draft: String,
    status: String,
}
pub fn edit(u: &mut e::Ui, ed: &mut Editor) {
    let width = u.available_width();
    u.set_clip_rect(u.available_rect_before_wrap());
    e::Frame::new()
        .fill(e::Color32::from_rgb(28, 32, 41))
        .inner_margin(12)
        .show(u, |u| {
            u.set_min_size(u.available_size());
            rust_tools::draw(u, &mut ed.rust_tools, &ed.dir);
            let Some(i) = ed.sel else {
                u.heading(tr("Выберите узел в дереве сцены"));
                return;
            };
            let a = &mut ed.p.scenes[ed.index].actors[i];
            u.horizontal_wrapped(|u| {
                u.strong(format!("{}  /  Rhai", a.name));
                if u.button(tr("Проверить")).clicked() {
                    ed.info = scripts::check(&a.script)
                        .err()
                        .unwrap_or_else(|| tr("Синтаксис проверен").into());
                }
                if a.script.is_empty() {
                    for (title, src) in [
                        (tr("Плита"), scripts::PLATE),
                        (tr("Пробел"), scripts::INTERACT),
                        (tr("Таймер"), scripts::CLOCK),
                    ] {
                        if u.button(title).clicked() {
                            a.script = src.into();
                        }
                    }
                }
                u.label(format!("{} / 8192 Б", a.script.len()));
            });
            u.separator();
            let height = (u.available_height() - 58.).max(60.);
            e::ScrollArea::vertical()
                .id_salt(("editor", a.id))
                .max_height(height)
                .show(u, |u| {
                    u.add(
                        e::TextEdit::multiline(&mut a.script)
                            .code_editor()
                            .layouter(&mut highlight)
                            .id_salt(a.id)
                            .desired_width(width - 32.)
                            .desired_rows((height / 16.) as usize)
                            .hint_text(tr(
                                "Выберите пример или напишите код. Пустое поле снимает скрипт.",
                            )),
                    );
                });
            u.separator();
            u.monospace(
                "dt  frame  inside  entered  left  pressed  held  score  grounded  landed  vy",
            );
            u.monospace("state  timer  speed  spin  visible  emit  hint  log");
        });
}
pub fn debug(u: &mut e::Ui, r: &mut Run, p: &mut Panel) {
    u.label(format!(
        "Такт {}    Ошибок {}",
        r.scripts.frame, r.scripts.errors
    ));
    let mut selected = None;
    u.horizontal_wrapped(|u| {
        for (i, n) in r
            .scene
            .actors
            .iter()
            .enumerate()
            .filter(|(_, n)| !n.script.is_empty())
        {
            if p.id.is_none() || u.selectable_label(p.id == Some(n.id), &n.name).clicked() {
                p.id = Some(n.id);
                p.draft = n.script.clone();
                p.status.clear();
            }
            if p.id == Some(n.id) {
                selected = Some(i)
            }
        }
    });
    if let Some(i) = selected {
        if let Some(m) = r.scripts.memory(i) {
            u.monospace(format!("state = {}    timer = {:.3}", m.state, m.timer));
        }
        e::ScrollArea::vertical()
            .id_salt("live")
            .max_height(190.)
            .show(u, |u| {
                u.add(
                    e::TextEdit::multiline(&mut p.draft)
                        .code_editor()
                        .layouter(&mut highlight)
                        .desired_rows(7)
                        .desired_width(470.)
                        .id_salt(p.id),
                );
            });
        if u.add_enabled(
            !p.draft.trim().is_empty(),
            e::Button::new(tr("Применить до перезапуска")),
        )
        .clicked()
        {
            p.status = r
                .reload_script(i, &p.draft)
                .err()
                .unwrap_or_else(|| tr("Код заменён, значения сохранены").into());
        }
        u.label(&p.status);
    } else {
        p.id = None
    }
    e::ScrollArea::vertical()
        .id_salt("logs")
        .max_height(110.)
        .stick_to_bottom(true)
        .show(u, |u| {
            for line in &r.scripts.console {
                u.monospace(line);
            }
        });
}

fn highlight(ui: &e::Ui, buf: &dyn e::TextBuffer, width: f32) -> std::sync::Arc<e::Galley> {
    use e::Color32 as C;
    let mut job = e::text::LayoutJob::default();
    let mut text = buf.as_str();
    while let Some(c) = text.chars().next() {
        let mut len = c.len_utf8();
        let col = if text.starts_with("//") {
            len = text.find('\n').unwrap_or(text.len());
            C::from_rgb(143, 160, 181)
        } else if c == '"' || c == '\'' {
            let mut escaped = false;
            for k in text[len..].chars() {
                len += k.len_utf8();
                if !escaped && (k == c || k == '\n') {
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
                "let" | "if" | "else" | "const" | "return" | "true" | "false" => {
                    C::from_rgb(255, 131, 166)
                }
                "state" | "timer" | "dt" | "frame" | "inside" | "entered" | "left" | "pressed"
                | "grounded" | "landed" | "vy" | "held" | "score" | "speed" | "spin"
                | "visible" | "emit" | "hint" | "log" => C::from_rgb(141, 205, 255),
                _ if c.is_ascii_digit() => C::from_rgb(151, 238, 200),
                _ => C::LIGHT_GRAY,
            }
        } else {
            C::LIGHT_GRAY
        };
        job.append(
            &text[..len],
            0.,
            e::TextFormat::simple(e::FontId::monospace(15.), col),
        );
        text = &text[len..];
    }
    job.wrap.max_width = width;
    ui.fonts_mut(|f| f.layout_job(job))
}
