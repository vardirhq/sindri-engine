//! Gather compatible depth-writing models inside one opaque render run.

use std::{collections::HashMap, sync::Arc};

use glam::Mat4;

use crate::{FrameCommand, FramePass, RenderStage};

pub(super) struct Batch<'a> {
    pub pass: &'a FramePass,
    pub worlds: Vec<Mat4>,
}

pub(super) fn batches<'a>(passes: impl Iterator<Item = &'a FramePass>) -> Vec<Batch<'a>> {
    let mut batches: Vec<Batch<'_>> = Vec::new();
    let mut model_batches = HashMap::<usize, Vec<usize>>::new();
    let mut previous = None::<&FramePass>;
    for pass in passes {
        let FrameCommand::Model { asset, model } = &pass.command else {
            model_batches.clear();
            previous = None;
            batches.push(Batch {
                pass,
                worlds: Vec::new(),
            });
            continue;
        };
        if !matches!(pass.stage, RenderStage::Opaque3d | RenderStage::Visible3d)
            || pass.occluded_color.is_some()
        {
            model_batches.clear();
            previous = None;
            batches.push(Batch {
                pass,
                worlds: vec![*model],
            });
            continue;
        }
        if previous.is_some_and(|earlier| {
            earlier.stage != pass.stage
                || earlier.layer != pass.layer
                || earlier.camera != pass.camera
                || earlier.clip != pass.clip
        }) {
            model_batches.clear();
        }
        previous = Some(pass);
        let compatible = model_batches
            .entry(Arc::as_ptr(asset) as usize)
            .or_default();
        if let Some(&index) = compatible.iter().find(|&&index| {
            let first = batches[index].pass;
            first.material == pass.material && first.sidedness == pass.sidedness
        }) {
            batches[index].worlds.push(*model);
        } else {
            compatible.push(batches.len());
            batches.push(Batch {
                pass,
                worlds: vec![*model],
            });
        }
    }
    batches
}
