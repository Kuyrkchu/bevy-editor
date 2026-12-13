# Rill 0.7

[Forma: генерация 3D-моделей и Scout](docs/Forma.md)

[Каталог узлов и управление редактором](docs/Interface.md)

![Создание узла](docs/Nodes.png)

[Платформер за пять минут](docs/Platformer.md) · Шаблоны → Платформер → F5. Для движения используйте A и D, для прыжка нажмите пробел.

![Skyline](docs/Skyline.png)

Independent desktop game editor and runtime built with Rust, Bevy 0.20.1 and egui. Early alpha with a Russian interface. Launch Rill to create an empty scene or open an existing project. To try the demo, choose Шаблоны → First Light, create a project, then press F5. Collect three gold objects using WASD and reach the purple portal.

Нажмите Ctrl+A для добавления дочернего узла. Выберите корень сцены, чтобы создать объект верхнего уровня. Режимы «2D · План», «3D» и «Скрипт» переключаются сверху. Значок глаза меняет активность объекта и в игре.

[Как написать скрипт и проверить его в игре](docs/Scripting.md)

![Rhai](docs/Scripts.png)

[Практикум по анимации, сигналам и импорту Godot](docs/Studio.md)

![Timeline](docs/Timeline.png)

![Rill scene plan](docs/Rill.png)

## Первый проект

В Linux распакуйте архив в доступную для записи папку. Из неё запустите `./rill`. При запуске открывается менеджер проектов. До подтверждения создания он ничего не записывает на диск. В этой версии нужен рабочий графический сеанс с драйвером Vulkan и поддержкой Wayland.

1. На вкладке «Создать» введите название, выберите родительскую папку и нажмите «Создать проект». По умолчанию сцена пустая. Вкладка «Открыть» принимает папку проекта или файл project.json. Во вкладке «Шаблоны» доступны «Платформер», «Таймер», «Шлюз», First Light, «Витрина» и «Эстафета».
2. Выберите «План» для раскладки по XZ. В панели снизу добавьте сферу. В инспекторе назначьте ей роль Player. Добавьте куб с ролью Pickup и цилиндр с ролью Exit. Раздвиньте их мышью, оставив одинаковую высоту. Если используете пол, назначьте ему Decoration.
3. Откройте «Сцена → Свойства мира». Здесь меняются заголовок, фон, камера, музыка и стартовая сцена. Новая сцена добавляется в конец списка. Exit переводит игрока в следующую сцену после сбора всех активных Pickup. На последней сцене игра завершается. Solid блокирует движение, Reset перезапускает текущую сцену.
4. Нажмите F5 для теста текущей сцены. WASD двигает игрока, R возвращает к началу теста, Esc останавливает его. При запуске экспортированной игры используется назначенная стартовая сцена.
5. Сохраните проект через Ctrl+S. «Проект → Экспорт игры» создаёт новый каталог Build-* внутри проекта с Game, project.json, run.rill и используемыми ресурсами. Передавайте всю папку. Экспорт использует текущую платформу и копирует исполняемый файл редактора в режиме игры. Для распространения учитывайте лицензии зависимостей и своих ресурсов.

## Редактор

- ЛКМ выделяет и перемещает объект. В 3D правая кнопка вращает камеру, средняя перемещает, колесо масштабирует. F фокусирует выделение.
- Ctrl+D создаёт копию одного объекта. Ctrl+Shift+D или «Копировать с детьми» копирует выделенный объект со всеми потомками и сдвигает всю копию на метр по X. Delete удаляет, Ctrl+Z и Ctrl+Y управляют историей. Изменения в режиме игры изолированы. Закрытие окна не гарантирует сохранение. Каждые 30 секунд изменённый корректный проект копируется в .recovery. Восстановление доступно через «Проект → Менеджер проектов».
- Импортируйте файлы перетаскиванием в окно или поместите в assets и нажмите «Обновить». Поддерживаются автономные .glb со сценой 0, текстуры .png и фоновая музыка .ogg Vorbis. Используйте расширения в нижнем регистре и простые имена без подкаталогов. Имена при перетаскивании не перезаписываются.
- Родители передают смещение. Масштаб, ориентация и видимость индивидуальны. Удаление родителя сохраняет мировое положение детей. Вращение вокруг Y и периодическое смещение задаются численно. План показывает габариты без поворота.

## Build and CLI

Use Rust stable with Cargo, a C/C++ toolchain and the committed lockfile. Linux build dependencies are listed in .github/workflows/build.yml. Windows uses the MSVC toolchain. See GitHub Actions for per-commit Windows results. The Linux archive uses a development build with optimized dependencies.

```sh
cargo test --locked --all-targets
cargo run --locked
cargo run --locked -- --new Projects/Empty
cargo run --locked -- --demo Projects/Stars
cargo run --locked -- --edit Projects/Stars
cargo run --locked -- --play Projects/Stars
cargo run --locked -- --check Projects/Stars
cargo run --locked -- --export Projects/Stars out
./tools/pack-linux.sh
```

The check command validates JSON structure and references between nodes. Export checks referenced file availability. Neither command validates the contents of media files. Use RILL_PREVIEW with an existing directory when running cargo test to rasterize the plan layout on CPU.

## Scope

src/lib.rs contains scene data, validation, export and 60 Hz simulation. src/main.rs connects Bevy input, rendering and audio. src/ui.rs implements editing. tests/engine.rs includes a full deterministic playthrough.

The editor targets small top-down games and side-view platformers. Gravity and a swept axis-aligned character controller are available in XY mode. The XZ plan retains top-down movement. Further milestones include a sprite and tile pipeline, physics integration, expanded animation controls, linked prefabs, a UI designer and breakpoints. Rill is an independent project. The upstream Bevy project does not publish this editor.

## Editor assets

The 65 Godot PNGs in icons/ were rasterized at 32 × 32 with rsvg-convert from the matching SVGs in [Godot 4.8 editor/icons](https://github.com/godotengine/godot/tree/6b1d9928daae3867beddb1110a99468b4b09cf34/editor/icons). See [Godot MIT notice](docs/Godot-LICENSE.txt). The editor layout draws on Godot's scene tree, file system and inspector docks. The Rill mark in icons/Rill.svg was drawn separately. Rill implements these controls in Rust with egui and uses its own project format.
