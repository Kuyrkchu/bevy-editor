use super::*;
use bevy_hanabi::prelude::*;
use bevy_hanabi::{EffectSimulation, EffectSimulationTime};
use rill::particle_config::Settings;

pub fn effect(settings: &Settings) -> EffectAsset {
    let writer = ExprWriter::new();
    let position = SetPositionSphereModifier {
        center: writer.lit(Vec3::ZERO).expr(),
        radius: writer.lit(settings.radius).expr(),
        dimension: ShapeDimension::Volume,
    };
    let velocity = SetVelocitySphereModifier {
        center: writer.lit(Vec3::ZERO).expr(),
        speed: writer.lit(settings.speed).expr(),
    };
    let age = SetAttributeModifier::new(Attribute::AGE, writer.lit(0.).expr());
    let lifetime =
        SetAttributeModifier::new(Attribute::LIFETIME, writer.lit(settings.lifetime).expr());
    let accel = AccelModifier::new(writer.lit(Vec3::Y * settings.acceleration).expr());
    let [r, g, b] = settings.color;
    let color = Color::srgb_u8(r, g, b).to_linear();
    let mut gradient = bevy_hanabi::Gradient::new();
    gradient.add_key(0., Vec4::new(color.red, color.green, color.blue, 1.));
    gradient.add_key(1., Vec4::new(color.red, color.green, color.blue, 0.));
    EffectAsset::new(
        settings.capacity(),
        SpawnerSettings::rate(settings.rate.into()),
        writer.finish(),
    )
    .with_name("Bevy Editor emitter")
    .init(position)
    .init(velocity)
    .init(age)
    .init(lifetime)
    .update(accel)
    .render(ColorOverLifetimeModifier {
        gradient,
        blend: ColorBlendMode::Overwrite,
        mask: ColorBlendMask::RGBA,
    })
    .render(SizeOverLifetimeModifier {
        gradient: bevy_hanabi::Gradient::constant(Vec3::splat(settings.size)),
        screen_space_size: false,
    })
}

pub fn clock(ed: Res<Editor>, mut clock: ResMut<Time<EffectSimulation>>) {
    if ed.run.as_ref().is_some_and(|run| !run.paused && !run.won) {
        clock.unpause();
    } else {
        clock.pause();
    }
}

pub fn draw(u: &mut e::Ui, ed: &mut Editor) {
    let Some(node) = ed.sel.and_then(|i| ed.p.scenes[ed.index].actors.get_mut(i)) else {
        u.label(tr("Выберите узел в дереве сцены"));
        return;
    };
    u.strong(format!("Hanabi GPU · {}", node.name));
    let mut enabled = node.particles.is_some();
    if u.checkbox(&mut enabled, tr("Эмиттер частиц")).changed() {
        node.particles = enabled.then(Settings::default);
    }
    let Some(settings) = &mut node.particles else {
        return;
    };
    u.horizontal_wrapped(|u| {
        for (i, label) in ["Glow", "Smoke", "Sparks"].iter().enumerate() {
            if u.button(*label).clicked() {
                *settings = Settings::preset(i);
            }
        }
        u.color_edit_button_srgb(&mut settings.color);
    });
    u.horizontal_wrapped(|u| {
        u.add(e::Slider::new(&mut settings.rate, 1.0..=500.).text(tr("Частиц в секунду")));
        u.add(e::Slider::new(&mut settings.lifetime, 0.1..=5.).text(tr("Время жизни")));
        u.add(e::Slider::new(&mut settings.speed, 0.0..=20.).text(tr("Скорость")));
        u.add(e::Slider::new(&mut settings.radius, 0.01..=5.).text(tr("Радиус")));
        u.add(e::Slider::new(&mut settings.size, 0.01..=1.).text(tr("Размер")));
        u.add(e::Slider::new(&mut settings.acceleration, -20.0..=20.).text(tr("Ускорение Y")));
    });
    u.weak(format!("{}: {}", tr("Ёмкость"), settings.capacity()));
    u.weak(tr("F5: просмотр частиц. До 64 эмиттеров в сцене."));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn effect_assets_construct() {
        for i in 0..3 {
            let _ = effect(&Settings::preset(i));
        }
    }
}
