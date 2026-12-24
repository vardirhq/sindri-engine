//! `Mesh.*`: a script building geometry while the game runs.

use decay_ir::Path;
use decay_runtime::{RuntimeError, Value};

use super::WorldHost;
use super::convert::{as_f32, number};
use crate::surface::mesh::MeshCall;

fn wrong(path: &Path, takes: &str) -> RuntimeError {
    RuntimeError::Host(format!("{} takes {takes}", path.dotted()))
}

fn point(path: &Path, value: &Value) -> Result<[f32; 3], RuntimeError> {
    match value {
        Value::Vec3(parts) => Ok(parts.map(as_f32)),
        _ => Err(wrong(path, "places as Vec3")),
    }
}

fn points<const N: usize>(path: &Path, args: &[Value]) -> Result<[[f32; 3]; N], RuntimeError> {
    let mut out = [[0.0; 3]; N];
    for (slot, index) in out.iter_mut().zip(0..) {
        *slot = point(path, args.get(index).unwrap_or(&Value::Null))?;
    }
    Ok(out)
}

fn rgb(path: &Path, value: Option<&Value>) -> Result<[f32; 3], RuntimeError> {
    match value {
        Some(Value::Color([red, green, blue, _])) => Ok([*red, *green, *blue].map(as_f32)),
        _ => Err(wrong(path, "a Color")),
    }
}

impl WorldHost<'_> {
    pub(super) fn mesh_call(
        &mut self,
        call: MeshCall,
        path: &Path,
        args: &[Value],
    ) -> Result<Value, RuntimeError> {
        let entity = match call {
            MeshCall::Finish | MeshCall::Glow | MeshCall::Remove => {
                Some(self.entity_argument(path, args, 0, "the mesh")?)
            }
            _ => None,
        };
        let failed = |error: sindri_scene::MeshBuildError| {
            RuntimeError::Host(format!("{}: {error}", path.dotted()))
        };
        let scalar =
            |index: usize| number(path, args.get(index).unwrap_or(&Value::Null)).map(as_f32);
        let Some(meshes) = self.meshes.as_deref_mut() else {
            return Err(RuntimeError::Host(format!(
                "{}: this host draws no built meshes",
                path.dotted()
            )));
        };
        if let Some(entity) = entity {
            return match call {
                MeshCall::Finish =>
                {
                    #[allow(clippy::cast_precision_loss)]
                    meshes
                        .finish(entity)
                        .map(|triangles| Value::Number(triangles as f64))
                        .map_err(failed)
                }
                MeshCall::Glow => {
                    let strength = scalar(2)?;
                    let color = rgb(path, args.get(1))?.map(|channel| channel * strength);
                    meshes
                        .set_glow(entity, color)
                        .map(Value::Bool)
                        .map_err(failed)
                }
                _ => Ok(Value::Bool(meshes.remove(entity))),
            };
        }
        if matches!(call, MeshCall::Begin) {
            meshes.begin();
            return Ok(Value::Unit);
        }
        let mesh = meshes.building().map_err(failed)?;
        match call {
            MeshCall::Paint => mesh.paint(rgb(path, args.first())?, scalar(1)?),
            MeshCall::Triangle => mesh.triangle(points(path, args)?),
            MeshCall::Quad => mesh.quad(points(path, args)?),
            MeshCall::ShadedQuad => mesh.shaded_quad(
                points(path, args)?,
                [scalar(4)?, scalar(5)?, scalar(6)?, scalar(7)?],
            ),
            MeshCall::Box => {
                let [origin, along, up, from, to] = points(path, args)?;
                mesh.cuboid([origin, along, up], [from, to])
            }
            _ => {
                let Some(Value::Array(rings)) = args.get(1) else {
                    return Err(wrong(path, "a list of Vec2, each a radius and a height"));
                };
                let profile = rings
                    .iter()
                    .map(|ring| match ring {
                        Value::Vec2(parts) => Ok(parts.map(as_f32)),
                        _ => Err(wrong(path, "a list of Vec2, each a radius and a height")),
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let sides = scalar(2)?.clamp(0.0, 1000.0) as u32;
                mesh.lathe(
                    point(path, args.first().unwrap_or(&Value::Null))?,
                    &profile,
                    sides,
                )
            }
        }
        .map(|()| Value::Unit)
        .map_err(failed)
    }
}
