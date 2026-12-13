//! Bounded visual event/action graphs compiled to the existing deterministic Rhai runtime.
use crate::{Result, scripts};
use serde::{Deserialize, Serialize};

const MARKER: &str = "// bevy-editor:graph-v1 ";
pub const MAX_RULES: usize = 8;
pub const MAX_ACTIONS: usize = 6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    Start,
    #[default]
    Entered,
    Left,
    PressedInside,
    Landed,
    Tick,
}
impl Event {
    pub const ALL: [Self; 6] = [
        Self::Start,
        Self::Entered,
        Self::Left,
        Self::PressedInside,
        Self::Landed,
        Self::Tick,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Start => "On start",
            Self::Entered => "On enter",
            Self::Left => "On leave",
            Self::PressedInside => "Action inside",
            Self::Landed => "On land",
            Self::Tick => "Every tick",
        }
    }
    fn condition(self) -> &'static str {
        match self {
            Self::Start => "frame == 1",
            Self::Entered => "entered",
            Self::Left => "left",
            Self::PressedInside => "inside && pressed",
            Self::Landed => "landed",
            Self::Tick => "true",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActionKind {
    #[default]
    Emit,
    Show,
    Hide,
    Toggle,
    Increment,
    Speed,
    Spin,
}
impl ActionKind {
    pub const ALL: [Self; 7] = [
        Self::Emit,
        Self::Show,
        Self::Hide,
        Self::Toggle,
        Self::Increment,
        Self::Speed,
        Self::Spin,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Emit => "Emit signal",
            Self::Show => "Show node",
            Self::Hide => "Hide node",
            Self::Toggle => "Toggle visibility",
            Self::Increment => "Increment state",
            Self::Speed => "Set speed",
            Self::Spin => "Set spin",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Action {
    pub kind: ActionKind,
    pub value: f32,
}
impl Action {
    fn statement(&self) -> Result<String> {
        if !self.value.is_finite() {
            return Err("Invalid action value".into());
        }
        Ok(match self.kind {
            ActionKind::Emit => "emit = true;".into(),
            ActionKind::Show => "visible = true;".into(),
            ActionKind::Hide => "visible = false;".into(),
            ActionKind::Toggle => "visible = !visible;".into(),
            ActionKind::Increment => "state += 1;".into(),
            ActionKind::Speed if (0.0..=32.).contains(&self.value) => {
                format!("speed = {:.3};", self.value)
            }
            ActionKind::Spin if (-3600.0..=3600.).contains(&self.value) => {
                format!("spin = {:.3};", self.value)
            }
            _ => return Err("Action value out of range".into()),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub event: Event,
    pub actions: Vec<Action>,
}
impl Default for Rule {
    fn default() -> Self {
        Self {
            event: Event::Entered,
            actions: vec![Action::default()],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Graph {
    pub rules: Vec<Rule>,
}
impl Default for Graph {
    fn default() -> Self {
        Self {
            rules: vec![Rule::default()],
        }
    }
}

impl Graph {
    pub fn source(&self) -> Result<String> {
        if self.rules.is_empty() || self.rules.len() > MAX_RULES {
            return Err("Expected one to eight event chains".into());
        }
        let mut code = format!(
            "{MARKER}{}\n",
            serde_json::to_string(self).map_err(crate::err)?
        );
        for rule in &self.rules {
            if rule.actions.is_empty() || rule.actions.len() > MAX_ACTIONS {
                return Err("Expected one to six actions per event".into());
            }
            code.push_str(&format!("if {} {{\n", rule.event.condition()));
            for action in &rule.actions {
                code.push_str("    ");
                code.push_str(&action.statement()?);
                code.push('\n');
            }
            code.push_str("}\n");
        }
        scripts::check(&code)?;
        Ok(code)
    }

    /// Hand-edited source is never treated as a lossless editable graph.
    pub fn from_source(source: &str) -> Option<Self> {
        if source.len() > scripts::MAX_BYTES {
            return None;
        }
        let json = source.lines().next()?.strip_prefix(MARKER)?;
        let graph: Self = serde_json::from_str(json).ok()?;
        (graph.source().ok()?.as_str() == source).then_some(graph)
    }
}

/// A tiny hysteresis controller: actual movement refreshes the move state for 0.12 s.
/// This avoids switching to idle between fixed simulation ticks.
#[derive(Clone, Copy, Debug, Default)]
pub struct MotionState {
    remaining: f32,
}
impl MotionState {
    pub fn update(&mut self, running: bool, distance: f32, delta: f32) -> bool {
        if !running {
            self.remaining = 0.;
        } else if distance.is_finite() && distance > 0.0001 {
            self.remaining = 0.12;
        } else if delta.is_finite() {
            self.remaining = (self.remaining - delta.max(0.)).max(0.);
        }
        self.remaining > 0.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Node, Scene, Shape,
        scripts::{Inputs, Runtime},
    };

    #[test]
    fn graph_roundtrip_and_runtime() {
        let graph = Graph {
            rules: vec![Rule {
                event: Event::Entered,
                actions: vec![
                    Action {
                        kind: ActionKind::Hide,
                        value: 0.,
                    },
                    Action {
                        kind: ActionKind::Increment,
                        value: 0.,
                    },
                    Action {
                        kind: ActionKind::Speed,
                        value: 4.5,
                    },
                    Action::default(),
                ],
            }],
        };
        let source = graph.source().unwrap();
        assert_eq!(Graph::from_source(&source), Some(graph));
        assert!(Graph::from_source(&(source.clone() + "// edited")).is_none());
        let mut scene = Scene::blank("Graph");
        let mut node = Node::new(Shape::Box);
        node.script = source;
        scene.actors.push(node);
        let mut runtime = Runtime::new(&scene);
        runtime.begin();
        assert!(runtime.step(
            0,
            &mut scene.actors[0],
            Inputs {
                inside: true,
                ..Default::default()
            }
        ));
        assert!(!scene.actors[0].visible);
        assert_eq!(scene.actors[0].speed, 4.5);
        assert_eq!(runtime.memory(0).unwrap().state, 1);
    }

    #[test]
    fn invalid_graph_and_motion_grace() {
        let mut graph = Graph::default();
        graph.rules[0].actions[0].value = f32::NAN;
        assert!(graph.source().is_err());
        let mut state = MotionState::default();
        assert!(state.update(true, 0.1, 0.016));
        assert!(state.update(true, 0., 0.016));
        assert!(!state.update(true, 0., 0.2));
        assert!(state.update(true, 0.1, 0.016));
        assert!(!state.update(false, 0.1, 0.016));
    }
}
