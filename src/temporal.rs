//! Runtime camera policy. The editor and unrelated plugin cameras are left alone.
use super::*;
use bevy::{
    anti_alias::taa::TemporalAntiAliasing,
    camera::{Exposure, Hdr},
    core_pipeline::prepass::{DepthPrepass, MotionVectorPrepass},
    render::camera::{MipBias, TemporalJitter},
    window::PrimaryWindow,
};
use rill::graphics_config::{AntiAliasing as AA, Settings};

#[derive(Component)]
pub(crate) struct GameView;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Applied {
    pub aa: AA,
    pub reason: Option<&'static str>,
    pub hdr: bool,
    pub ev_tenths: i16,
}
fn resolve(s: &Settings, scene: &Scene, perspective: bool) -> Applied {
    let reason = if s.aa != AA::Temporal {
        None
    } else if !perspective || scene.flat || scene.platform.is_some() {
        Some("TAA requires a perspective scene.")
    } else if scene
        .actors
        .iter()
        .any(|a| a.particles.is_some() || a.shape == Shape::Sprite)
    {
        Some("TAA disabled for scenes with particles or transparent sprites.")
    } else {
        None
    };
    let aa = if reason.is_some() { AA::Off } else { s.aa };
    Applied {
        aa,
        reason,
        hdr: s.hdr || aa == AA::Temporal,
        ev_tenths: s.exposure_tenths,
    }
}

#[derive(Clone, Copy)]
struct Frame {
    size: UVec2,
    revision: u64,
    scene: usize,
    time: f32,
    camera: Entity,
    transform: Transform,
    fov: f32,
    applied: Applied,
}
impl Frame {
    fn cut(&self, old: &Self) -> bool {
        self.size != old.size
            || self.revision != old.revision
            || self.scene != old.scene
            || self.time < old.time
            || self.camera != old.camera
            || self.applied != old.applied
            || self
                .transform
                .translation
                .distance_squared(old.transform.translation)
                > 4.
            || self.transform.rotation.dot(old.transform.rotation).abs() < 0.965926
            || (self.fov - old.fov).abs() > 0.05
    }
}
#[derive(Default)]
pub(crate) struct History(Option<Frame>);

pub(crate) fn update(
    mut commands: Commands,
    mut graphics: ResMut<graphics_ui::Graphics>,
    ed: Res<Editor>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut cameras: Query<
        (
            Entity,
            &Transform,
            &Projection,
            &mut Msaa,
            Option<&mut TemporalAntiAliasing>,
        ),
        With<GameView>,
    >,
    mut history: Local<History>,
) {
    if !ed.standalone {
        return;
    }
    let (Ok(window), Ok((entity, xf, projection, mut msaa, taa)), Some(run)) =
        (windows.single(), cameras.single_mut(), ed.run.as_ref())
    else {
        return;
    };
    let perspective = match projection {
        Projection::Perspective(p) => Some(p.fov),
        _ => None,
    };
    let applied = resolve(&graphics.active, &run.scene, perspective.is_some());
    let current = Frame {
        size: window.resolution.physical_size(),
        revision: ed.revision,
        scene: run.index,
        time: run.time,
        camera: entity,
        transform: *xf,
        fov: perspective.unwrap_or_default(),
        applied,
    };
    let old = history.0.replace(current);
    let changed = old.is_none_or(|f| f.applied != applied || f.camera != entity);
    if changed {
        graphics.applied = Some(applied);
        let mut cam = commands.entity(entity);
        if applied.hdr {
            cam.insert(Hdr);
        } else if old.is_some_and(|f| f.applied.hdr) {
            cam.remove::<Hdr>();
        }
        cam.insert(Exposure {
            ev100: Exposure::default().ev100 - applied.ev_tenths as f32 / 10.,
        });
        *msaa = match applied.aa {
            AA::Msaa2 => Msaa::Sample2,
            AA::Msaa4 => Msaa::Sample4,
            _ => Msaa::Off,
        };
    }
    if applied.aa == AA::Temporal {
        if let Some(mut taa) = taa {
            if old.is_none_or(|f| current.cut(&f)) {
                taa.reset = true;
            }
        } else {
            // Bevy registers depth, moving-object/camera velocities, jitter and mip bias.
            commands
                .entity(entity)
                .insert(TemporalAntiAliasing::default());
        }
    } else if taa.is_some() && old.is_some_and(|f| f.applied.aa == AA::Temporal) {
        commands.entity(entity).remove::<(
            TemporalAntiAliasing,
            TemporalJitter,
            MipBias,
            DepthPrepass,
            MotionVectorPrepass,
        )>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use graphics_ui::Graphics;
    fn setup() -> (App, Entity, Entity) {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let mut g = Graphics::new(&dir, true);
        g.active.aa = AA::Temporal;
        let mut project = Project::template("Test", false);
        project.scenes[0].flat = false;
        let mut app = App::new();
        app.insert_resource(g)
            .insert_resource(Editor::new(project, dir, true))
            .add_systems(Update, update);
        let cam = app
            .world_mut()
            .spawn((
                GameView,
                Camera3d::default(),
                Transform::default(),
                Msaa::Sample4,
            ))
            .id();
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        (app, cam, window)
    }
    fn reset(app: &mut App, cam: Entity) -> bool {
        app.update();
        std::mem::take(
            &mut app
                .world_mut()
                .get_mut::<TemporalAntiAliasing>(cam)
                .unwrap()
                .reset,
        )
    }
    #[test]
    fn history_survives_smooth_motion_only() {
        let (mut app, cam, window) = setup();
        assert!(reset(&mut app, cam));
        app.world_mut()
            .get_mut::<Transform>(cam)
            .unwrap()
            .translation
            .x += 0.01;
        assert!(!reset(&mut app, cam));
        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .resolution
            .set(800., 600.);
        assert!(reset(&mut app, cam));
        app.world_mut()
            .get_mut::<Transform>(cam)
            .unwrap()
            .translation
            .x += 4.;
        assert!(reset(&mut app, cam));
        app.world_mut()
            .resource_mut::<Graphics>()
            .active
            .exposure_tenths = 10;
        assert!(reset(&mut app, cam));
        assert_eq!(
            app.world().get::<Exposure>(cam).unwrap().ev100,
            Exposure::default().ev100 - 1.
        );
        app.world_mut().resource_mut::<Editor>().revision += 1;
        assert!(reset(&mut app, cam));
        assert!(!reset(&mut app, cam));
    }
    #[test]
    fn temporal_components_follow_mode() {
        let (mut app, cam, _) = setup();
        app.update();
        let c = app.world().entity(cam);
        assert!(
            c.contains::<TemporalJitter>()
                && c.contains::<DepthPrepass>()
                && c.contains::<MotionVectorPrepass>()
                && c.contains::<MipBias>()
                && c.contains::<Hdr>()
        );
        assert_eq!(*c.get::<Msaa>().unwrap(), Msaa::Off);
        app.world_mut().resource_mut::<Graphics>().active.aa = AA::Msaa4;
        app.update();
        let c = app.world().entity(cam);
        assert!(
            !c.contains::<TemporalAntiAliasing>()
                && !c.contains::<TemporalJitter>()
                && !c.contains::<DepthPrepass>()
                && !c.contains::<MotionVectorPrepass>()
                && !c.contains::<MipBias>()
                && !c.contains::<Hdr>()
        );
        assert_eq!(*c.get::<Msaa>().unwrap(), Msaa::Sample4);
    }
    #[test]
    fn flat_scene_falls_back_and_restores_request() {
        let (mut app, cam, _) = setup();
        app.update();
        app.world_mut()
            .resource_mut::<Editor>()
            .run
            .as_mut()
            .unwrap()
            .scene
            .flat = true;
        app.update();
        let g = app.world().resource::<Graphics>();
        assert!(g.applied.unwrap().reason.is_some());
        assert_eq!(g.active.aa, AA::Temporal);
        assert!(app.world().get::<TemporalAntiAliasing>(cam).is_none());
        app.world_mut()
            .resource_mut::<Editor>()
            .run
            .as_mut()
            .unwrap()
            .scene
            .flat = false;
        assert!(reset(&mut app, cam));
    }
    #[test]
    fn leave_editor_and_other_cameras_untouched() {
        let (mut app, cam, _) = setup();
        let other = app.world_mut().spawn(Camera3d::default()).id();
        app.world_mut().resource_mut::<Editor>().standalone = false;
        app.update();
        assert!(app.world().get::<TemporalAntiAliasing>(cam).is_none());
        app.world_mut().resource_mut::<Editor>().standalone = true;
        assert!(reset(&mut app, cam));
        assert!(app.world().get::<TemporalAntiAliasing>(other).is_none());
    }
}
