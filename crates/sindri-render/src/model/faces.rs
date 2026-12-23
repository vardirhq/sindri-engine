//! Which sides of a surface are drawn, decided before its pixels are.
//!
//! A shader that may `discard` costs more than the pixels it drops. What is
//! dropped has been shaded first, and a GPU cannot settle what hides what until
//! the shader has had its say, which in a phone is most of how it keeps up. So
//! the back of a surface is culled where it can be, and only a surface with
//! holes in it, or one drawn mirrored and not at once, is decided in the shader.

use super::instance::ModelInstance;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) struct Faces {
    pub cull: Option<wgpu::Face>,
    /// Whether the shader has to drop pixels itself.
    pub cut: bool,
}

impl Faces {
    /// `skinned` because joints may turn a surface inside out vertex by vertex,
    /// which only the vertex shader sees.
    pub fn of(instances: &[ModelInstance], double_sided: bool, holes: bool, skinned: bool) -> Self {
        if double_sided {
            return Self {
                cull: None,
                cut: holes,
            };
        }
        let mirrored = instances.iter().filter(|one| one.mirrored()).count();
        let cull = match mirrored {
            _ if skinned => None,
            0 => Some(wgpu::Face::Back),
            all if all == instances.len() => Some(wgpu::Face::Front),
            _ => None,
        };
        Self {
            cull,
            cut: holes || cull.is_none(),
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::{Mat4, Vec3};

    use super::*;

    /// Every choice left to the shader.
    const CUT: Faces = Faces {
        cull: None,
        cut: true,
    };

    fn standing(scales: &[Vec3]) -> Vec<ModelInstance> {
        let worlds: Vec<_> = scales.iter().copied().map(Mat4::from_scale).collect();
        ModelInstance::collect(&worlds, Mat4::IDENTITY).unwrap()
    }

    #[test]
    fn the_back_is_culled_whichever_way_round_a_model_stands() {
        let mirror = Vec3::new(-1.0, 1.0, 1.0);
        let plain = Faces::of(&standing(&[Vec3::ONE, Vec3::ONE]), false, false, false);
        assert_eq!((plain.cull, plain.cut), (Some(wgpu::Face::Back), false));
        let mirrored = Faces::of(&standing(&[mirror]), false, false, false);
        assert_eq!(
            (mirrored.cull, mirrored.cut),
            (Some(wgpu::Face::Front), false)
        );
    }

    #[test]
    fn the_shader_decides_only_what_culling_cannot() {
        let mirror = Vec3::new(-1.0, 1.0, 1.0);
        let both_ways = standing(&[Vec3::ONE, mirror]);
        assert_eq!(Faces::of(&both_ways, false, false, false), CUT);
        let one = standing(&[Vec3::ONE]);
        assert_eq!(Faces::of(&one, false, false, true), CUT);
        assert!(Faces::of(&one, false, true, false).cut, "holes are cut");
        let open = Faces::of(&both_ways, true, false, true);
        assert_eq!((open.cull, open.cut), (None, false), "both sides are seen");
    }
}
