//! Clips: how a model's nodes move over time, as it was animated.

use gltf::{
    accessor::{DataType, Dimensions},
    animation::{Interpolation, Property, util::ReadOutputs},
};

use super::{ModelAnimation, ModelChannel, ModelKeys, ModelNode, parse::invalid};
use crate::{AssetBytes, AssetDecodeError};

/// A clip, with what of it is left out added to `warnings`: a model that was
/// drawable before clips were read must not stop being so over one of them.
pub(super) fn animation(
    bytes: &AssetBytes,
    blob: &[u8],
    animation: &gltf::Animation<'_>,
    nodes: &[ModelNode],
    warnings: &mut Vec<String>,
) -> Result<ModelAnimation, AssetDecodeError> {
    let name = animation.name().map(str::to_owned);
    let label = name
        .clone()
        .unwrap_or_else(|| format!("#{}", animation.index()));
    let mut channels = Vec::new();
    let mut ignored = std::collections::BTreeSet::new();
    for channel in animation.channels() {
        let node = channel.target().node().index();
        let interpolation = channel.sampler().interpolation();
        if channel.target().property() == Property::MorphTargetWeights {
            ignored.insert("morph target weights");
        } else if interpolation == Interpolation::CubicSpline {
            ignored.insert("cubic spline curves; export it sampled or linear");
        } else if nodes.get(node).is_some_and(|node| node.rest.is_none()) {
            ignored.insert("a node placed by a matrix");
        } else {
            channels.push(read(bytes, blob, &channel, node, &label)?);
        }
    }
    warnings.extend(
        ignored
            .into_iter()
            .map(|what| format!("animation '{label}': ignored {what}")),
    );
    let duration = channels
        .iter()
        .filter_map(|channel| channel.times.last().copied())
        .fold(0.0, f32::max);
    Ok(ModelAnimation {
        name,
        duration,
        channels,
    })
}

fn read(
    bytes: &AssetBytes,
    blob: &[u8],
    channel: &gltf::animation::Channel<'_>,
    node: usize,
    label: &str,
) -> Result<ModelChannel, AssetDecodeError> {
    let bad = |what: &str| invalid(bytes, format!("animation '{label}', node {node}: {what}"));
    let sampler = channel.sampler();
    if sampler.input().data_type() != DataType::F32
        || sampler.input().dimensions() != Dimensions::Scalar
        || sampler.input().normalized()
    {
        return Err(bad("key times must be float scalars"));
    }
    let output = sampler.output();
    let valid = match channel.target().property() {
        Property::Rotation => {
            output.dimensions() == Dimensions::Vec4
                && match output.data_type() {
                    DataType::F32 => !output.normalized(),
                    DataType::U32 => false,
                    _ => output.normalized(),
                }
        }
        _ => {
            output.dimensions() == Dimensions::Vec3
                && output.data_type() == DataType::F32
                && !output.normalized()
        }
    };
    if !valid {
        return Err(bad("key values have the wrong format"));
    }
    let reader = channel.reader(|_| Some(blob));
    let times: Vec<f32> = reader
        .read_inputs()
        .ok_or_else(|| bad("unreadable key times"))?
        .collect();
    let keys = match reader
        .read_outputs()
        .ok_or_else(|| bad("unreadable key values"))?
    {
        ReadOutputs::Translations(values) => ModelKeys::Translation(values.collect()),
        ReadOutputs::Scales(values) => ModelKeys::Scale(values.collect()),
        ReadOutputs::Rotations(values) => ModelKeys::Rotation(values.into_f32().collect()),
        ReadOutputs::MorphTargetWeights(_) => return Err(bad("unexpected morph weights")),
    };
    if times.is_empty()
        || !times.iter().all(|time| time.is_finite() && *time >= 0.0)
        || times.windows(2).any(|pair| pair[0] >= pair[1])
    {
        return Err(bad("key times must be finite and increasing"));
    }
    let (count, finite) = match &keys {
        ModelKeys::Translation(values) | ModelKeys::Scale(values) => (
            values.len(),
            values.iter().flatten().all(|value| value.is_finite()),
        ),
        ModelKeys::Rotation(values) => (
            values.len(),
            values.iter().all(|value| {
                let length: f32 = value.iter().map(|part| part * part).sum();
                length.is_finite() && length > 0.0
            }),
        ),
    };
    if count != times.len() || !finite {
        return Err(bad("each key time needs one usable value"));
    }
    Ok(ModelChannel {
        node,
        times,
        keys,
        step: sampler.interpolation() == Interpolation::Step,
    })
}
