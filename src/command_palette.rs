//! Searchable non-destructive editor commands.
use super::*;
use workbench::Workspace;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Workspace(Workspace),
    Save,
    Play,
    AddNode,
    FocusSelection,
    FocusMode,
    ToggleGrid,
    ToggleSnap,
    ResetLayout,
}

const COMMANDS: &[(Action, &str, &str, &str)] = &[
    (
        Action::Workspace(Workspace::Scene),
        "Сцена",
        "Scene workspace",
        "Ctrl+1",
    ),
    (
        Action::Workspace(Workspace::Modeling),
        "Моделирование",
        "Forma modeling workspace",
        "Ctrl+2",
    ),
    (
        Action::Workspace(Workspace::Animation),
        "Анимация",
        "Animation workspace",
        "Ctrl+3",
    ),
    (
        Action::Workspace(Workspace::Scripting),
        "Скрипт",
        "Scripting workspace",
        "Ctrl+4",
    ),
    (
        Action::Workspace(Workspace::Debug),
        "Отладка",
        "Debug workspace",
        "Ctrl+5",
    ),
    (Action::Save, "Сохранить проект", "Save project", "Ctrl+S"),
    (
        Action::Play,
        "Запустить текущую сцену",
        "Run current scene",
        "F5",
    ),
    (Action::AddNode, "Создать узел", "Create node", "Ctrl+A"),
    (
        Action::FocusSelection,
        "Фокус на выбранном узле   F",
        "Frame selection",
        "F",
    ),
    (
        Action::FocusMode,
        "Скрыть или вернуть панели   F11",
        "Toggle focus mode",
        "F11",
    ),
    (Action::ToggleGrid, "Показать сетку", "Toggle grid", ""),
    (
        Action::ToggleSnap,
        "Привязка к сетке 0,5 м",
        "Toggle snapping",
        "",
    ),
    (
        Action::ResetLayout,
        "Сбросить панели",
        "Reset current workspace layout",
        "",
    ),
];

#[derive(Default)]
pub struct Palette {
    pub open: bool,
    query: String,
    focus: bool,
}

impl Palette {
    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.query.clear();
        self.focus = self.open;
    }
}

fn matches(query: &str, key: &str, english: &str, shortcut: &str) -> bool {
    let haystack = format!("{} {} {} {}", tr(key), key, english, shortcut).to_lowercase();
    query
        .to_lowercase()
        .split_whitespace()
        .all(|word| haystack.contains(word))
}

pub fn draw(ctx: &e::Context, palette: &mut Palette) -> Option<Action> {
    if !palette.open {
        return None;
    }
    if ctx.input(|i| i.key_pressed(e::Key::Escape)) {
        palette.toggle();
        return None;
    }
    let mut open = true;
    let mut action = None;
    e::Window::new(tr("Палитра команд"))
        .id(e::Id::new("editor_command_palette"))
        .collapsible(false)
        .resizable(true)
        .default_width(460.)
        .anchor(e::Align2::CENTER_TOP, [0., 88.])
        .open(&mut open)
        .show(ctx, |u| {
            let input = u.add(
                e::TextEdit::singleline(&mut palette.query)
                    .hint_text(tr("Поиск команды"))
                    .desired_width(f32::INFINITY),
            );
            if palette.focus {
                input.request_focus();
                palette.focus = false;
            }
            let enter = u.input(|i| i.key_pressed(e::Key::Enter));
            let mut first = None;
            e::ScrollArea::vertical().max_height(320.).show(u, |u| {
                for &(command, key, english, shortcut) in COMMANDS {
                    if !matches(&palette.query, key, english, shortcut) {
                        continue;
                    }
                    if first.is_none() {
                        first = Some(command);
                    }
                    let label = if shortcut.is_empty() {
                        tr(key).to_owned()
                    } else {
                        format!("{}    ·    {}", tr(key), shortcut)
                    };
                    if u.add_sized([u.available_width(), 26.], e::Button::new(label))
                        .clicked()
                    {
                        action = Some(command);
                    }
                }
                if first.is_none() {
                    u.weak(tr("Нет совпадений"));
                }
            });
            if enter && action.is_none() {
                action = first;
            }
            u.weak("Enter · Esc");
        });
    if action.is_some() || !open {
        palette.open = false;
        palette.focus = false;
        palette.query.clear();
    }
    action
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_matches_source_english_and_shortcut() {
        assert!(matches(
            "forma",
            "Моделирование",
            "Forma modeling workspace",
            "Ctrl+2"
        ));
        assert!(matches(
            "модел",
            "Моделирование",
            "Forma modeling workspace",
            "Ctrl+2"
        ));
        assert!(matches(
            "ctrl+2",
            "Моделирование",
            "Forma modeling workspace",
            "Ctrl+2"
        ));
        assert!(!matches(
            "save",
            "Моделирование",
            "Forma modeling workspace",
            "Ctrl+2"
        ));
    }
}
