//! Searchable node catalog. Only constructors backed by the editor runtime are shown.
use super::*;
use serde::{Deserialize, Serialize};
use std::path::Path;
struct Kind {
    name: &'static str,
    class: &'static str,
    shape: Shape,
    role: Role,
    group: usize,
    help: &'static str,
}
const GROUPS: [&str; 4] = ["Сцена", "Геометрия", "Игровая логика", "Платформер"];
macro_rules! kind {
    ($g:expr,$name:literal,$class:literal,$shape:ident,$role:ident,$help:literal) => {
        Kind {
            group: $g,
            name: $name,
            class: $class,
            shape: Shape::$shape,
            role: Role::$role,
            help: $help,
        }
    };
}
const TYPES: &[Kind] = &[
    kind!(
        0,
        "Группа",
        "Node3D",
        Group,
        Decoration,
        "Объединяет дочерние узлы. Перемещайте всю ветку сцены за один раз."
    ),
    kind!(
        0,
        "Свет",
        "OmniLight3D",
        Light,
        Decoration,
        "Освещает объекты вокруг точки. Измените цвет в инспекторе."
    ),
    kind!(
        0,
        "Спрайт",
        "Sprite2D",
        Sprite,
        Decoration,
        "Показывает изображение PNG. Выберите текстуру из папки assets в инспекторе."
    ),
    kind!(
        1,
        "Куб",
        "BoxMesh",
        Box,
        Decoration,
        "Прямоугольный блок. Размеры по трём осям и материал меняются в инспекторе."
    ),
    kind!(
        1,
        "Сфера",
        "SphereMesh",
        Sphere,
        Decoration,
        "Шар для декораций. Измените размер, цвет и шероховатость поверхности."
    ),
    kind!(
        1,
        "Цилиндр",
        "CylinderMesh",
        Cylinder,
        Decoration,
        "Объёмный цилиндр для колонн, опор и декораций."
    ),
    kind!(
        2,
        "Игрок",
        "CharacterBody3D",
        Sphere,
        Player,
        "Управляемый персонаж. В режиме платформера пробел выполняет прыжок."
    ),
    kind!(
        2,
        "Преграда",
        "StaticBody3D",
        Box,
        Solid,
        "Блокирует движение игрока. Слои и маски определяют, с кем сталкивается объект."
    ),
    kind!(
        2,
        "Предмет",
        "Area3D",
        Box,
        Pickup,
        "Исчезает при касании и добавляет очко. Соберите все предметы, чтобы открыть выход."
    ),
    kind!(
        2,
        "Переход",
        "Marker3D",
        Cylinder,
        Exit,
        "Ведёт в следующую сцену после сбора предметов. В последней сцене завершает игру."
    ),
    kind!(
        2,
        "Сброс",
        "Reset",
        Cylinder,
        Reset,
        "Перезапускает текущую сцену при касании игроком."
    ),
    kind!(
        3,
        "Сквозная платформа",
        "OneWay",
        Box,
        OneWay,
        "Пропускает игрока снизу и удерживает при приземлении сверху."
    ),
    kind!(
        3,
        "Чекпоинт",
        "Checkpoint",
        Box,
        Checkpoint,
        "Сохраняет позицию стоящего на земле игрока для возврата после падения."
    ),
];
fn name(k: &Kind, side: bool) -> &'static str {
    if side {
        match k.role {
            Role::Player => return "CharacterBody2D",
            Role::Solid => return "StaticBody2D",
            Role::Pickup => return "Area2D",
            Role::Exit => return "Marker2D",
            _ => {}
        }
    }
    k.class
}
pub(super) fn picture(u: &e::Ui, shape: Shape, role: Role, side: bool) -> e::Image<'static> {
    match role {
        Role::Player if side => ico!(u, "CharacterBody2D"),
        Role::Player => ico!(u, "CharacterBody3D"),
        Role::Solid if side => ico!(u, "StaticBody2D"),
        Role::Solid => ico!(u, "StaticBody3D"),
        Role::Pickup if side => ico!(u, "Area2D"),
        Role::Pickup => ico!(u, "Area3D"),
        Role::Exit if side => ico!(u, "Marker2D"),
        Role::Exit => ico!(u, "Marker3D"),
        Role::OneWay => ico!(u, "OneWayTile"),
        Role::Checkpoint => ico!(u, "Pin"),
        Role::Reset => ico!(u, "Reload"),
        Role::Decoration => match shape {
            Shape::Group => ico!(u, "Node3D"),
            Shape::Sprite => ico!(u, "Sprite2D"),
            Shape::Model => ico!(u, "MeshInstance3D"),
            Shape::Light => ico!(u, "OmniLight3D"),
            Shape::Box => ico!(u, "BoxMesh"),
            Shape::Cylinder => ico!(u, "CylinderMesh"),
            Shape::Sphere => ico!(u, "SphereMesh"),
        },
    }
}
#[derive(Default, Serialize, Deserialize)]
struct Lists {
    favorites: Vec<String>,
    recent: Vec<String>,
}
impl Lists {
    fn load(dir: &Path) -> Self {
        if dir.as_os_str().is_empty() {
            return Self::default();
        }
        std::fs::read(dir.join(".rill/nodes.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }
    fn save(&self, dir: &Path) -> std::io::Result<()> {
        if dir.as_os_str().is_empty() {
            return Ok(());
        }
        let folder = dir.join(".rill");
        std::fs::create_dir_all(&folder)?;
        let tmp = folder.join(uuid::Uuid::new_v4().to_string());
        std::fs::write(&tmp, serde_json::to_vec(self)?)?;
        std::fs::rename(tmp, folder.join("nodes.json"))
    }
    fn remember(&mut self, idx: usize) {
        let key = TYPES[idx].class;
        self.recent.retain(|v| v != key);
        self.recent.insert(0, key.into());
        self.recent.truncate(8);
    }
}
#[derive(Default)]
pub(crate) struct Picker {
    query: String,
    lists: Lists,
    selected: usize,
    folded: [bool; 4],
    scroll: bool,
    page: usize,
}
impl Picker {
    pub(crate) fn open(dir: &Path) -> Self {
        Self {
            lists: Lists::load(dir),
            ..default()
        }
    }
    fn matches(&self, side: bool) -> Vec<usize> {
        let q = self.query.to_lowercase();
        TYPES
            .iter()
            .enumerate()
            .filter(|(_, k)| {
                if !side && k.group == 3 {
                    return false;
                }
                if q.trim().is_empty() {
                    return !self.folded[k.group];
                }
                let hay = format!(
                    "{} {} {} {} {:?} {:?} {} {}",
                    k.name,
                    tr(k.name),
                    k.class,
                    name(k, side),
                    k.role,
                    k.shape,
                    GROUPS[k.group],
                    tr(GROUPS[k.group])
                )
                .to_lowercase();
                q.split_whitespace().all(|word| hay.contains(word))
            })
            .map(|(i, _)| i)
            .collect()
    }
    fn choose(&mut self, i: usize) {
        self.selected = i;
        self.folded[TYPES[i].group] = false;
        self.query.clear();
        self.page = 0;
        self.scroll = true;
    }
    fn list(
        &mut self,
        u: &mut e::Ui,
        side: bool,
        favorites: bool,
        height: f32,
        confirm: &mut bool,
    ) {
        u.horizontal(|u| {
            u.add(if favorites {
                ico!(u, "Favorites").tint(C::GOLD)
            } else {
                ico!(u, "History")
            });
            u.strong(if favorites {
                tr("Избранное")
            } else {
                tr("Недавние")
            });
        });
        let keys = if favorites {
            &self.lists.favorites
        } else {
            &self.lists.recent
        };
        let ids: Vec<_> = keys
            .iter()
            .filter_map(|key| {
                TYPES
                    .iter()
                    .position(|k| k.class == key && (side || k.group != 3))
            })
            .collect();
        e::ScrollArea::vertical()
            .id_salt(("list", favorites))
            .max_height(height)
            .auto_shrink([false, false])
            .show(u, |u| {
                if ids.is_empty() {
                    u.colored_label(
                        DIM,
                        if favorites {
                            tr("Нажмите звезду рядом с поиском")
                        } else {
                            tr("Здесь появятся созданные типы")
                        },
                    );
                }
                for i in ids {
                    let k = &TYPES[i];
                    let r = u.add(
                        e::Button::image_and_text(picture(u, k.shape, k.role, side), tr(k.name))
                            .frame(false)
                            .truncate(),
                    );
                    if r.clicked() {
                        self.choose(i);
                    }
                    if r.double_clicked() {
                        *confirm = true;
                    }
                }
            });
    }
}
pub(super) fn dialog(ctx: &e::Context, ed: &mut Editor) {
    let Some(mut state) = ed.work.add.take() else {
        return;
    };
    let side = ed.scene().platform.is_some();
    let mut confirm = false;
    let mut cancel = false;
    let mut dirty = false;
    let size = ctx.content_rect().size();
    let width = (size.x - 52.).clamp(265., 760.);
    let height = (size.y - 278.).clamp(90., 356.);
    let compact = width < 595.;
    let result = e::Modal::new("new_node".into())
        .frame(dock(PANEL).inner_margin(14).corner_radius(6))
        .show(ctx, |u| {
            u.set_width(width);
            u.set_height(height + if compact { 201. } else { 170. });
            u.horizontal(|u| {
                u.add(ico!(u, "Add"));
                u.heading(tr("Создать узел"));
                u.with_layout(e::Layout::right_to_left(e::Align::Center), |u| {
                    cancel = u
                        .add(e::Button::image(ico!(u, "GuiClose")).frame(false))
                        .on_hover_text(tr("Закрыть  Esc"))
                        .clicked();
                    u.add(
                        e::Label::new(
                            R::new(
                                ed.sel
                                    .map_or(&ed.scene().name, |i| &ed.scene().actors[i].name),
                            )
                            .color(DIM),
                        )
                        .truncate(),
                    )
                    .on_hover_text(tr("Родитель нового узла"));
                    u.add(ico!(u, "Node"));
                });
            });
            u.separator();
            if compact {
                u.horizontal(|u| {
                    for (i, t) in [tr("Типы"), tr("Избранное"), tr("Недавние")]
                        .iter()
                        .enumerate()
                    {
                        u.selectable_value(&mut state.page, i, *t);
                    }
                });
            }
            u.horizontal_top(|u| {
                if !compact {
                    u.vertical(|u| {
                        u.set_width(178.);
                        state.list(u, side, true, (height + 62.) * 0.5, &mut confirm);
                        u.separator();
                        state.list(u, side, false, (height + 62.) * 0.5, &mut confirm);
                    });
                    u.add_space(6.);
                } else if state.page != 0 {
                    let fav = state.page == 1;
                    u.vertical(|u| {
                        u.set_width(width);
                        state.list(u, side, fav, height, &mut confirm);
                    });
                    return;
                }
                u.vertical(|u| {
                    u.set_width(u.available_width());
                    let (up, down, enter) = u.input_mut(|i| {
                        let m = e::Modifiers::NONE;
                        (
                            i.consume_key(m, e::Key::ArrowUp),
                            i.consume_key(m, e::Key::ArrowDown),
                            i.consume_key(m, e::Key::Enter),
                        )
                    });
                    let mut star = false;
                    u.horizontal(|u| {
                        u.add(ico!(u, "Search"));
                        let field = u.add(
                            e::TextEdit::singleline(&mut state.query)
                                .desired_width((u.available_width() - 68.).max(60.))
                                .hint_text(tr("Найти тип узла"))
                                .id_salt("type-search"),
                        );
                        field.request_focus();
                        let favorite = state
                            .lists
                            .favorites
                            .iter()
                            .any(|key| key == TYPES[state.selected].class);
                        star = u
                            .add_enabled(
                                !state.matches(side).is_empty(),
                                e::Button::image(ico!(u, "Favorites").tint(if favorite {
                                    C::GOLD
                                } else {
                                    DIM
                                }))
                                .selected(favorite),
                            )
                            .on_hover_text(if favorite {
                                tr("Убрать из избранного")
                            } else {
                                tr("В избранное")
                            })
                            .clicked();
                    });
                    let matches = state.matches(side);
                    if let Some(&first) = matches.first() {
                        if !matches.contains(&state.selected) {
                            state.selected = first;
                            state.scroll = true;
                        }
                        if up || down {
                            let cur = matches.iter().position(|i| *i == state.selected).unwrap();
                            state.selected = matches[if up {
                                cur.saturating_sub(1)
                            } else {
                                (cur + 1).min(matches.len() - 1)
                            }];
                            state.scroll = true;
                        }
                        if star {
                            let id = TYPES[state.selected].class;
                            if state.lists.favorites.iter().any(|s| s == id) {
                                state.lists.favorites.retain(|s| s != id)
                            } else {
                                state.lists.favorites.push(id.into())
                            }
                            dirty = true;
                        }
                        confirm |= enter;
                    }
                    u.add_space(3.);
                    e::Frame::new()
                        .fill(BG)
                        .inner_margin(5)
                        .corner_radius(4)
                        .show(u, |u| {
                            e::ScrollArea::vertical()
                                .id_salt("classes")
                                .max_height(height)
                                .auto_shrink([false, false])
                                .show(u, |u| {
                                    if matches.is_empty() && !state.query.trim().is_empty() {
                                        u.label(tr("Нет совпадений"));
                                    }
                                    for (g, group) in GROUPS.iter().enumerate() {
                                        if !side && g == 3 {
                                            continue;
                                        }
                                        let searching = !state.query.trim().is_empty();
                                        if searching
                                            && !matches.iter().any(|&i| TYPES[i].group == g)
                                        {
                                            continue;
                                        }
                                        if u.add(
                                            e::Button::image_and_text(
                                                if state.folded[g] && !searching {
                                                    ico!(u, "GuiTreeArrowRight")
                                                } else {
                                                    ico!(u, "GuiTreeArrowDown")
                                                },
                                                R::new(tr(group)).strong().color(MINT),
                                            )
                                            .frame(false),
                                        )
                                        .clicked()
                                            && !searching
                                        {
                                            state.folded[g] = !state.folded[g];
                                        }
                                        for &i in matches.iter().filter(|&&i| TYPES[i].group == g) {
                                            let k = &TYPES[i];
                                            u.horizontal(|u| {
                                                u.add_space(17.);
                                                let r = row(u, k, side, i == state.selected);
                                                if i == state.selected && state.scroll {
                                                    r.scroll_to_me(None);
                                                    state.scroll = false;
                                                }
                                                if r.clicked() {
                                                    confirm |=
                                                        r.double_clicked() && state.selected == i;
                                                    state.selected = i;
                                                }
                                            });
                                        }
                                    }
                                });
                        });
                    if !matches.is_empty() {
                        let k = &TYPES[state.selected];
                        u.add_space(3.);
                        u.horizontal(|u| {
                            u.strong(tr(k.name));
                            u.colored_label(DIM, name(k, side));
                        });
                        u.label(tr(k.help));
                    }
                });
            });
            u.separator();
            u.horizontal(|u| {
                if !compact {
                    u.colored_label(
                        DIM,
                        tr("Стрелки   Выбор       Enter   Создать       Esc   Отмена"),
                    );
                }
                u.with_layout(e::Layout::right_to_left(e::Align::Center), |u| {
                    cancel |= u.button(tr("Отмена")).clicked();
                    confirm |= u
                        .add_enabled(
                            state.matches(side).contains(&state.selected),
                            e::Button::image_and_text(ico!(u, "Add"), tr("Создать"))
                                .fill(C::from_rgb(46, 102, 157)),
                        )
                        .clicked();
                });
            });
        });
    let accepted = confirm && !cancel && state.matches(side).contains(&state.selected);
    if accepted {
        let k = &TYPES[state.selected];
        let count = ed.scene().actors.len();
        create_node(ed, k.shape, k.role, tr(k.name));
        if ed.scene().actors.len() > count {
            state.lists.remember(state.selected);
            dirty = true;
        }
    }
    if dirty && let Err(err) = state.lists.save(&ed.dir) {
        ed.info = format!("Списки узлов не сохранены — {err}");
    }
    if !accepted && !cancel && !result.should_close() {
        ed.work.add = Some(state);
    }
}

fn row(u: &mut e::Ui, k: &Kind, side: bool, selected: bool) -> e::Response {
    let (rect, r) = u.allocate_exact_size(e::vec2(u.available_width(), 22.), e::Sense::click());
    #[cfg(test)]
    u.ctx()
        .data_mut(|d| d.insert_temp(e::Id::new(("row-test", k.class)), rect.center()));
    if selected || r.hovered() {
        u.painter().rect_filled(
            rect,
            3.,
            if selected {
                C::from_rgb(50, 87, 126)
            } else {
                PANEL
            },
        );
    }
    let origin = rect.left_center();
    picture(u, k.shape, k.role, side).paint_at(
        u,
        e::Rect::from_center_size(origin + e::vec2(13., 0.), e::vec2(16., 16.)),
    );
    u.painter().text(
        origin + e::vec2(30., 0.),
        e::Align2::LEFT_CENTER,
        tr(k.name),
        e::FontId::proportional(14.),
        C::WHITE,
    );
    if rect.width() > 300. {
        u.painter().text(
            rect.right_center() - e::vec2(8., 0.),
            e::Align2::RIGHT_CENTER,
            name(k, side),
            e::FontId::monospace(12.),
            DIM,
        );
    }
    r.on_hover_text(tr(k.help))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn frame(ctx: &e::Context, ed: &mut Editor, events: Vec<e::Event>) {
        let mut o = ctx.run_ui(
            e::RawInput {
                screen_rect: Some(e::Rect::from_min_size(e::Pos2::ZERO, e::vec2(1280., 720.))),
                events,
                ..default()
            },
            |u| {
                super::super::draw(u.ctx(), ed);
            },
        );
        o.textures_delta.clear();
    }
    fn key(key: e::Key) -> e::Event {
        e::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: default(),
        }
    }
    #[test]
    fn search_and_confirm() {
        let mut ed = Editor::new(Project::template("Picker", false), PathBuf::new(), false);
        ed.work.add = Some(default());
        let ctx = e::Context::default();
        for _ in 0..3 {
            frame(&ctx, &mut ed, vec![]);
        }
        frame(&ctx, &mut ed, vec![e::Event::Text("Игрок".into())]);
        assert_eq!(
            TYPES[ed.work.add.as_ref().unwrap().selected].role,
            Role::Player
        );
        assert!(ed.scene().actors.is_empty());
        frame(&ctx, &mut ed, vec![key(e::Key::Enter)]);
        assert!(ed.work.add.is_none());
        assert_eq!(ed.scene().actors[0].role, Role::Player);
        ed.history(true);
        assert!(ed.scene().actors.is_empty());
    }
    #[test]
    fn keyboard_navigation_and_cancel() {
        let mut ed = Editor::new(Project::template("Cancel", false), PathBuf::new(), false);
        ed.work.add = Some(default());
        let ctx = e::Context::default();
        for _ in 0..3 {
            frame(&ctx, &mut ed, vec![]);
        }
        frame(&ctx, &mut ed, vec![key(e::Key::ArrowDown)]);
        assert_eq!(ed.work.add.as_ref().unwrap().selected, 1);
        frame(&ctx, &mut ed, vec![key(e::Key::Escape)]);
        assert!(ed.work.add.is_none());
        assert_eq!(ed.p, ed.saved);
    }
    #[test]
    fn types_and_shortcuts() {
        let mut picker = Picker::default();
        picker.query = "CHARACTERBODY2d".into();
        assert_eq!(picker.matches(true), vec![6]);
        picker.query = "чекпоинт".into();
        assert_eq!(picker.matches(true), vec![12]);
        assert!(picker.matches(false).is_empty());
        picker.query = "куб".into();
        assert_eq!(picker.matches(false), vec![3]);
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        picker.lists.favorites.push("Node3D".into());
        for i in [3, 0, 3] {
            picker.lists.remember(i);
        }
        picker.lists.save(&dir).unwrap();
        let data = Picker::open(&dir);
        assert_eq!(data.lists.recent, ["BoxMesh", "Node3D"]);
        assert_eq!(data.lists.favorites, ["Node3D"]);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn click_previews_double_click_creates() {
        let mut ed = Editor::new(Project::template("Click", false), PathBuf::new(), false);
        ed.work.add = Some(default());
        let ctx = e::Context::default();
        for _ in 0..3 {
            frame(&ctx, &mut ed, vec![]);
        }
        let pos = ctx
            .data(|d| d.get_temp::<e::Pos2>(e::Id::new(("row-test", "BoxMesh"))))
            .unwrap();
        for i in 0..2 {
            for pressed in [true, false] {
                frame(
                    &ctx,
                    &mut ed,
                    vec![
                        e::Event::PointerMoved(pos),
                        e::Event::PointerButton {
                            pos,
                            button: e::PointerButton::Primary,
                            pressed,
                            modifiers: default(),
                        },
                    ],
                );
            }
            if i == 0 {
                assert!(ed.scene().actors.is_empty());
                assert_eq!(ed.work.add.as_ref().unwrap().selected, 3);
            }
        }
        assert_eq!(ed.scene().actors.len(), 1);
        assert_eq!(ed.scene().actors[0].shape, Shape::Box);
        assert!(ed.work.add.is_none());
    }
    #[test]
    fn narrow_picker() {
        let mut ed = Editor::new(platform::example("Narrow"), PathBuf::new(), false);
        ed.work.add = Some(default());
        preview_test::sized("Narrow", 563, 559, |ctx| {
            super::super::draw(ctx, &mut ed);
        });
        assert_eq!(ed.p, ed.saved);
    }
}
