//! Data-only reader. No script evaluation, external resource loading or Godot process.
use super::*;
use glam::Mat3;
use std::collections::HashMap;
#[derive(Default)]
struct Section<'a> {
    header: &'a str,
    props: HashMap<&'a str, &'a str>,
}
impl<'a> Section<'a> {
    fn attr(&self, key: &str) -> Option<&'a str> {
        self.header
            .split_once(&format!(" {key}=\""))?
            .1
            .split_once('"')
            .map(|x| x.0)
    }
    fn ty(&self) -> &str {
        self.attr("type").unwrap_or("instance")
    }
    fn prop(&self, key: &str) -> Option<&'a str> {
        self.props.get(key).copied()
    }
    fn scalar(&self, key: &str, default: f32) -> Result<f32> {
        match self.prop(key) {
            None => Ok(default),
            Some(s) => number(s),
        }
    }
    fn sub(&self, key: &str) -> Option<&'a str> {
        self.prop(key)?
            .strip_prefix("SubResource(\"")?
            .strip_suffix("\")")
    }
}
fn number(s: &str) -> Result<f32> {
    s.trim()
        .parse::<f32>()
        .ok()
        .filter(|x| x.is_finite())
        .ok_or_else(|| format!("Некорректное число {s}"))
}
fn values<const N: usize>(s: &str, ty: &str) -> Result<[f32; N]> {
    let fields = s
        .strip_prefix(ty)
        .and_then(|v| v.strip_prefix('('))
        .and_then(|v| v.strip_suffix(')'))
        .ok_or_else(|| format!("Ожидается {ty}"))?;
    fields
        .split(',')
        .map(number)
        .collect::<Result<Vec<_>>>()?
        .try_into()
        .map_err(|_| format!("Ожидается {N} значений"))
}
fn vec3(s: &str) -> Result<Vec3> {
    Ok(Vec3::from_array(values(s, "Vector3")?))
}
fn color(s: &str) -> Result<[u8; 3]> {
    let [r, g, b, _] = values(s, "Color")?;
    Ok([r, g, b].map(|x| (255. * x.clamp(0., 1.)).round() as u8))
}
pub fn read(path: &Path) -> Result<(Scene, Vec<String>)> {
    if !path.is_file() || path.metadata().map_err(err)?.len() > 8 * 1024 * 1024 {
        return Err("Укажите текстовую сцену или материал до 8 МБ".into());
    }
    parse(&fs::read_to_string(path).map_err(err)?)
}
pub fn parse(text: &str) -> Result<(Scene, Vec<String>)> {
    let mut sections: Vec<Section> = vec![];
    let mut notes = vec![];
    for (no, line) in text.lines().enumerate() {
        let line = line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            sections.push(Section {
                header: line,
                ..Default::default()
            })
        } else if let Some((k, v)) = line.split_once('=')
            && let Some(s) = sections.last_mut()
        {
            s.props.insert(k.trim(), v.trim());
        } else {
            notes.push(format!("Строка {} пропущена", no + 1))
        }
    }
    let head = sections.first().ok_or("Пустой файл")?;
    let material = head.header.starts_with("[gd_resource ") && head.ty() == "StandardMaterial3D";
    if !head.header.starts_with("[gd_scene ") && !material {
        return Err("Поддерживаются gd_scene и StandardMaterial3D".into());
    }
    let mut scene = Scene::blank("Godot");
    let mut paths = HashMap::<String, usize>::new();
    let mut resources = HashMap::new();
    let mut bases = Vec::<Mat3>::new();
    for sec in &sections {
        let header = sec.header;
        if header.starts_with("[sub_resource ") {
            resources.insert(sec.attr("id").ok_or("Нет ID ресурса")?, sec);
        } else if header.starts_with("[ext_resource ")
            || header.starts_with("[connection ")
            || header.starts_with("[editable ")
        {
            notes.push(format!(
                "Пропущено: {}",
                header.chars().take(100).collect::<String>()
            ));
        }
    }
    if material {
        let m = sections
            .iter()
            .find(|s| s.header == "[resource]")
            .ok_or("Нет [resource]")?;
        let mut n = Node::new(Shape::Sphere);
        apply_material(&mut n, m, &mut notes)?;
        n.name = "Material".into();
        scene.name = "Material".into();
        scene.actors.push(n);
    }
    for s in sections.iter().filter(|s| s.header.starts_with("[node ")) {
        let name = s.attr("name").ok_or("Узел без имени")?;
        let mut a = Node::new(Shape::Group);
        a.name = name.into();
        a.pos = Vec3::ZERO;
        let id = scene.actors.len();
        if id >= MAX_SCENE_ACTORS {
            return Err("Слишком много объектов".into());
        }
        let path = if let Some(p) = s.attr("parent") {
            a.parent = Some(
                *paths
                    .get(p)
                    .ok_or_else(|| format!("Не найден родитель {p}"))?,
            );
            if p == "." {
                name.into()
            } else {
                format!("{p}/{name}")
            }
        } else {
            scene.name = name.into();
            ".".to_owned()
        };
        if paths.insert(path, id).is_some() {
            return Err("Повтор пути узла".into());
        }
        let inherited = a.parent.map_or(Mat3::IDENTITY, |p| bases[p]);
        let mut basis = Mat3::IDENTITY;
        if let Some(v) = s.prop("transform") {
            let t: [f32; 12] = values(v, "Transform3D")?;
            basis = Mat3::from_cols_array(&t[..9].try_into().unwrap()).transpose();
            a.pos = Vec3::new(t[9], t[10], t[11]);
        }
        if let Some(v) = s.prop("position") {
            a.pos = vec3(v)?
        }
        if let Some(v) = s.prop("rotation") {
            let r = vec3(v)?;
            basis = Mat3::from_euler(glam::EulerRot::YXZ, r.y, r.x, r.z);
        }
        if let Some(v) = s.prop("scale") {
            basis *= Mat3::from_diagonal(vec3(v)?)
        }
        a.pos = inherited * a.pos;
        basis = inherited * basis;
        bases.push(basis);
        a.yaw = basis.z_axis.x.atan2(basis.z_axis.z).to_degrees();
        a.size = Vec3::new(
            basis.x_axis.length(),
            basis.y_axis.length(),
            basis.z_axis.length(),
        );
        if !(Mat3::from_rotation_y(a.yaw.to_radians()) * Mat3::from_diagonal(a.size))
            .abs_diff_eq(basis, 0.001)
        {
            notes.push(format!("{name}: наклон или сдвиг осей упрощён"))
        }
        a.visible = s.prop("visible") != Some("false");
        match s.ty() {
            "Node" | "Node3D" | "Marker3D" => {}
            "OmniLight3D" => {
                a.shape = Shape::Light;
                if let Some(c) = s.prop("light_color") {
                    a.tint = color(c)?
                }
            }
            "MeshInstance3D" => {
                if let Some(mesh) = s.sub("mesh").and_then(|k| resources.get(k)) {
                    match mesh.ty() {
                        "BoxMesh" => {
                            a.shape = Shape::Box;
                            if let Some(v) = mesh.prop("size") {
                                a.size *= vec3(v)?
                            }
                        }
                        "SphereMesh" | "CylinderMesh" => {
                            let sphere = mesh.ty() == "SphereMesh";
                            a.shape = if sphere {
                                Shape::Sphere
                            } else {
                                Shape::Cylinder
                            };
                            let diameter = 2.
                                * mesh.scalar(if sphere { "radius" } else { "top_radius" }, 0.5)?;
                            if !sphere
                                && (mesh.scalar("bottom_radius", 0.5)? * 2. - diameter).abs()
                                    > 0.001
                            {
                                notes.push(format!("{name}: цилиндр приведён к одному радиусу"))
                            }
                            a.size *= Vec3::new(
                                diameter,
                                mesh.scalar("height", if sphere { 1. } else { 2. })?,
                                diameter,
                            );
                        }
                        other => notes.push(format!("{name}: {other} заменён группой")),
                    }
                    if let Some(m) = s
                        .sub("material_override")
                        .or_else(|| mesh.sub("material"))
                        .and_then(|id| resources.get(id))
                    {
                        if m.ty() == "StandardMaterial3D" {
                            apply_material(&mut a, m, &mut notes)?
                        } else {
                            notes.push(format!("{name}: пропущен материал {}", m.ty()))
                        }
                    }
                } else {
                    notes.push(format!(
                        "{name}: внешняя или отсутствующая сетка, создана группа"
                    ))
                }
            }
            other => notes.push(format!("{name}: {other} заменён группой")),
        }
        for key in s.props.keys() {
            if !matches!(
                *key,
                "position"
                    | "transform"
                    | "rotation"
                    | "scale"
                    | "visible"
                    | "mesh"
                    | "material_override"
                    | "light_color"
            ) {
                notes.push(format!("{name}: пропущено {key}"))
            }
        }
        scene.actors.push(a)
    }
    if scene.actors.is_empty() {
        return Err("Нет узлов для импорта".into());
    }
    let mut project = Project::template("Import", false);
    project.scenes[0] = scene;
    project.validate()?;
    let scene = project.scenes.remove(0);
    notes.insert(
        0,
        format!(
            "{} · узлов {} · предупреждений {}",
            scene.name,
            scene.actors.len(),
            notes.len()
        ),
    );
    Ok((scene, notes))
}
fn apply_material(a: &mut Node, m: &Section, notes: &mut Vec<String>) -> Result<()> {
    if let Some(v) = m.prop("albedo_color") {
        a.tint = color(v)?
    }
    a.metallic = m.scalar("metallic", 0.)?.clamp(0., 1.);
    a.roughness = m.scalar("roughness", 1.)?.clamp(0., 1.);
    for key in m.props.keys() {
        if !matches!(*key, "albedo_color" | "roughness" | "metallic") {
            notes.push(format!("Материал: пропущено {key}"))
        }
    }
    Ok(())
}
