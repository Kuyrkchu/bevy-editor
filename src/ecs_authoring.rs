//! Generate opt-in Bevy ECS source modules without editing existing code.
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FieldType {
    #[default]
    Float,
    Integer,
    Boolean,
    Text,
    Vector3,
}

impl FieldType {
    pub const ALL: [Self; 5] = [
        Self::Float,
        Self::Integer,
        Self::Boolean,
        Self::Text,
        Self::Vector3,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Float => "f32",
            Self::Integer => "i32",
            Self::Boolean => "bool",
            Self::Text => "String",
            Self::Vector3 => "Vec3",
        }
    }
}

#[derive(Clone, Default)]
pub struct Field {
    pub name: String,
    pub kind: FieldType,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Schedule {
    Startup,
    #[default]
    Update,
    FixedUpdate,
}

impl Schedule {
    pub const ALL: [Self; 3] = [Self::Startup, Self::Update, Self::FixedUpdate];

    pub fn label(self) -> &'static str {
        match self {
            Self::Startup => "Startup",
            Self::Update => "Update",
            Self::FixedUpdate => "FixedUpdate",
        }
    }
}

pub struct Spec {
    pub module: String,
    pub component: String,
    pub fields: Vec<Field>,
    pub system: bool,
    pub mutable: bool,
    pub schedule: Schedule,
}

impl Default for Spec {
    fn default() -> Self {
        Self {
            module: "health".into(),
            component: "Health".into(),
            fields: vec![Field {
                name: "value".into(),
                kind: FieldType::Float,
            }],
            system: true,
            mutable: false,
            schedule: Schedule::Update,
        }
    }
}

fn identifier(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && s.len() <= 64
        && s != "_"
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && ![
            "as",
            "break",
            "const",
            "continue",
            "crate",
            "else",
            "enum",
            "extern",
            "false",
            "fn",
            "for",
            "if",
            "impl",
            "in",
            "let",
            "loop",
            "match",
            "mod",
            "move",
            "mut",
            "pub",
            "ref",
            "return",
            "self",
            "Self",
            "static",
            "struct",
            "super",
            "trait",
            "true",
            "type",
            "unsafe",
            "use",
            "where",
            "while",
            "async",
            "await",
            "dyn",
            "abstract",
            "become",
            "box",
            "do",
            "final",
            "macro",
            "override",
            "priv",
            "typeof",
            "unsized",
            "virtual",
            "yield",
            "try",
            "gen",
            "union",
            "macro_rules",
        ]
        .contains(&s)
}

fn module_name(s: &str) -> bool {
    identifier(s)
        && s.starts_with(|c: char| c.is_ascii_lowercase())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        && !["main", "lib", "mod", "aux", "con", "nul", "prn"].contains(&s)
        && !(s.len() == 4
            && (s.starts_with("com") || s.starts_with("lpt"))
            && s.as_bytes()[3].is_ascii_digit())
}

impl Spec {
    pub fn render(&self) -> Result<String> {
        if !module_name(&self.module) {
            return Err("Module must be a non-reserved snake_case identifier".into());
        }
        if !identifier(&self.component)
            || !self.component.starts_with(|c: char| c.is_ascii_uppercase())
            || [
                "App",
                "Plugin",
                "Component",
                "Reflect",
                "Default",
                "Clone",
                "Debug",
                "String",
                "Vec3",
                "Query",
                "Startup",
                "Update",
                "FixedUpdate",
                "GeneratedPlugin",
            ]
            .contains(&self.component.as_str())
        {
            return Err("Choose a non-conflicting PascalCase component name".into());
        }
        if self.fields.len() > 16 {
            return Err("At most 16 component fields".into());
        }
        let mut names = BTreeSet::new();
        for field in &self.fields {
            if !identifier(&field.name) || !names.insert(&field.name) {
                return Err("Fields must have unique valid Rust identifiers".into());
            }
        }
        let mut out =
            String::from("// Generated by Bevy Editor. Edit freely.\nuse bevy::prelude::*;\n\n");
        writeln!(out, "#[derive(Component, Reflect, Default, Clone, Debug)]").unwrap();
        writeln!(out, "#[reflect(Component)]").unwrap();
        writeln!(out, "pub struct {} {{", self.component).unwrap();
        for field in &self.fields {
            writeln!(out, "    pub {}: {},", field.name, field.kind.label()).unwrap();
        }
        out.push_str("}\n\n");
        if self.system {
            let access = if self.mutable { "&mut" } else { "&" };
            let binding = if self.mutable { "mut " } else { "" };
            writeln!(
                out,
                "pub fn update_component(mut query: Query<{access} {}>) {{",
                self.component
            )
            .unwrap();
            writeln!(out, "    for {binding}component in &mut query {{").unwrap();
            out.push_str("        // TODO: Add gameplay behavior here.\n");
            out.push_str("        let _ = &component;\n    }\n}\n\n");
        }
        out.push_str("pub struct GeneratedPlugin;\n\nimpl Plugin for GeneratedPlugin {\n    fn build(&self, app: &mut App) {\n");
        writeln!(out, "        app.register_type::<{}>();", self.component).unwrap();
        if self.system {
            writeln!(
                out,
                "        app.add_systems({}, update_component);",
                self.schedule.label()
            )
            .unwrap();
        }
        out.push_str("    }\n}\n");
        Ok(out)
    }

    pub fn create(&self, root: &Path) -> Result<PathBuf> {
        let code = self.render()?;
        let root = root.canonicalize().map_err(|e| e.to_string())?;
        if !root.join("Cargo.toml").is_file() {
            return Err("Choose an existing Cargo workspace".into());
        }
        let src = root.join("src");
        let meta = fs::symlink_metadata(&src).map_err(|e| e.to_string())?;
        if !meta.is_dir() || meta.file_type().is_symlink() {
            return Err("Workspace needs a regular src directory".into());
        }
        let path = src.join(format!("{}.rs", self.module));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|e| format!("Cannot create source (existing files are preserved): {e}"))?;
        if let Err(e) = file
            .write_all(code.as_bytes())
            .and_then(|_| file.sync_all())
        {
            drop(file);
            let _ = fs::remove_file(&path);
            return Err(e.to_string());
        }
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_names_and_generates_component() {
        let mut spec = Spec::default();
        let code = spec.render().unwrap();
        assert!(code.contains("pub struct Health"));
        assert!(code.contains("pub value: f32"));
        assert!(code.contains("app.register_type::<Health>()"));
        spec.mutable = true;
        spec.schedule = Schedule::FixedUpdate;
        let code = spec.render().unwrap();
        assert!(code.contains("Query<&mut Health>"));
        assert!(code.contains("add_systems(FixedUpdate,"));
        spec.fields.push(spec.fields[0].clone());
        assert!(spec.render().is_err());
        spec.fields.pop();
        spec.module = "../outside".into();
        assert!(spec.render().is_err());
        spec.module = "gen".into();
        assert!(spec.render().is_err());
    }

    #[test]
    fn creates_new_source_without_overwriting() {
        let root = std::env::temp_dir().join(format!("rill-ecs-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("Cargo.toml"), "[workspace]\n").unwrap();
        let spec = Spec::default();
        let path = spec.create(&root).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), spec.render().unwrap());
        fs::write(&path, "// existing").unwrap();
        assert!(spec.create(&root).is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "// existing");
        fs::remove_dir_all(root).unwrap();
    }
}
