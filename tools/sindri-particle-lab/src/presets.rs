use sindri_scene::{EmissionShape, Landing, ParticleBlend, ParticlesComponent};

pub const NAMES: [&str; 8] = [
    "Dust", "Smoke", "Sparks", "Bubbles", "Rain", "Magic", "Snow", "Embers",
];

pub fn preset(index: usize) -> ParticlesComponent {
    let mut p = ParticlesComponent {
        texture: String::new(),
        ..ParticlesComponent::default()
    };
    match index {
        0 => {
            p.rate = 24.0;
            p.speed = 0.8;
            p.spread = 120.0;
            p.lifetime = 0.8;
            p.size = 0.16;
            p.size_end = 0.38;
            p.gravity = [0.0, -0.4];
            p.colors = vec![[0.68, 0.53, 0.34, 0.7], [0.6, 0.48, 0.35, 0.0]];
        }
        1 => {
            p.rate = 18.0;
            p.speed = 0.65;
            p.spread = 25.0;
            p.lifetime = 2.5;
            p.size = 0.2;
            p.size_end = 0.8;
            p.size_spread = 0.3;
            p.turbulence = 0.35;
            p.turbulence_scale = 1.2;
            p.colors = vec![[0.45, 0.45, 0.48, 0.7], [0.35, 0.35, 0.38, 0.0]];
        }
        2 => {
            p.rate = 30.0;
            p.speed = 4.0;
            p.spread = 100.0;
            p.lifetime = 2.5;
            p.gravity = [0.0, -9.0];
            p.trail = 0.05;
            p.landing = Landing::Bounce;
            p.blend = ParticleBlend::Add;
            p.size = 0.11;
            p.size_end = 0.02;
            p.colors = vec![[1.0, 0.85, 0.3, 1.0], [1.0, 0.2, 0.02, 0.0]];
        }
        _ => drifting(index, &mut p),
    }
    p
}

/// The rest of them: what floats or falls.
fn drifting(index: usize, p: &mut ParticlesComponent) {
    match index {
        3 => {
            p.rate = 12.0;
            p.speed = 0.8;
            p.spread = 18.0;
            p.lifetime = 2.5;
            p.size = 0.08;
            p.size_end = 0.2;
            p.colors = vec![[0.5, 0.8, 1.0, 0.65], [0.7, 0.9, 1.0, 0.0]];
        }
        4 => {
            p.rate = 80.0;
            p.speed = 4.0;
            p.direction = 270.0;
            p.spread = 8.0;
            p.shape = EmissionShape::Box;
            p.shape_size = [6.0, 0.1];
            p.offset = [0.0, 2.0];
            p.lifetime = 2.0;
            p.trail = 0.05;
            p.landing = Landing::Vanish;
            p.size = 0.04;
            p.colors = vec![[0.6, 0.75, 1.0, 0.8], [0.6, 0.75, 1.0, 0.0]];
        }
        6 => {
            p.rate = 40.0;
            p.speed = 0.7;
            p.speed_spread = 0.5;
            p.direction = 270.0;
            p.spread = 20.0;
            p.shape = EmissionShape::Box;
            p.shape_size = [9.0, 0.1];
            p.offset = [0.0, 2.4];
            p.lifetime = 8.0;
            p.size = 0.09;
            p.size_end = 0.09;
            p.size_spread = 0.6;
            p.wind = [0.3, 0.0];
            p.turbulence = 0.4;
            p.landing = Landing::Settle;
            p.colors = vec![
                [1.0, 1.0, 1.0, 0.9],
                [1.0, 1.0, 1.0, 0.9],
                [1.0, 1.0, 1.0, 0.0],
            ];
        }
        7 => {
            p.rate = 24.0;
            p.speed = 1.0;
            p.spread = 30.0;
            p.shape = EmissionShape::Circle;
            p.shape_size = [0.6, 0.6];
            p.offset = [0.0, -1.6];
            p.lifetime = 2.4;
            p.lifetime_spread = 0.5;
            p.size = 0.07;
            p.size_end = 0.02;
            p.size_spread = 0.5;
            p.turbulence = 0.9;
            p.turbulence_scale = 0.8;
            p.turbulence_speed = 0.4;
            p.trail = 0.08;
            p.blend = ParticleBlend::Add;
            p.colors = vec![
                [1.0, 0.85, 0.5, 1.0],
                [1.0, 0.45, 0.1, 1.0],
                [0.6, 0.08, 0.02, 0.0],
            ];
        }
        _ => {
            p.rate = 20.0;
            p.speed = 0.6;
            p.spread = 360.0;
            p.shape = EmissionShape::Ring;
            p.shape_size = [1.0, 1.0];
            p.lifetime = 1.6;
            p.size = 0.1;
            p.size_end = 0.02;
            p.blend = ParticleBlend::Add;
            p.colors = vec![[0.5, 0.3, 1.0, 1.0], [0.1, 0.9, 1.0, 0.0]];
        }
    }
}
