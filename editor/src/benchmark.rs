//! What a benchmark run of the editor is asked to do, and what it writes.
//!
//! `sindri-editor <scene or project> --benchmark <report.json>` opens the
//! scene the way a person would, waits for its assets, records frames of the
//! editor at rest, presses Play, records frames of the run, and writes every
//! frame's phases to the report before closing. `scripts/frame-benchmark.py`
//! runs it beside the standalone host and compares the two; this module is
//! only the editor's half, kept apart from the window so a test can read what
//! it parses and what it writes.
//!
//! A report is raw frames rather than averages, beside the console's errors, so what is made of them —
//! percentiles, ratios, the table in `docs/editor-update.md` — can change
//! without running anything again.

use std::path::PathBuf;

use serde_json::{Map, Value, json};

use crate::profiler::{Frame, MeshCounters, Phase};

/// How many frames each section records unless told otherwise.
pub const DEFAULT_FRAMES: usize = 600;
/// How many frames are let pass before a section starts recording.
pub const DEFAULT_SETTLE: usize = 60;

/// A benchmark the command line asked for.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BenchmarkPlan {
    /// Where the report is written.
    pub report: PathBuf,
    /// How many frames each section records.
    pub frames: usize,
    /// How many frames pass before each section records, so loading and the
    /// first run's warm-up are not measured as steady state.
    pub settle: usize,
}

impl BenchmarkPlan {
    /// Reads `--benchmark <report> [--frames N] [--settle N]` from the
    /// arguments after the path being opened. `None` when no benchmark is
    /// asked for; an error names what was malformed.
    pub fn from_args(args: &[String]) -> Result<Option<Self>, String> {
        let mut report = None;
        let mut frames = DEFAULT_FRAMES;
        let mut settle = DEFAULT_SETTLE;
        let mut rest = args.iter();
        while let Some(arg) = rest.next() {
            let mut value = |name: &str| {
                rest.next()
                    .cloned()
                    .ok_or_else(|| format!("{name} needs a value"))
            };
            match arg.as_str() {
                "--benchmark" => report = Some(PathBuf::from(value("--benchmark")?)),
                "--frames" => frames = count(&value("--frames")?, "--frames")?,
                "--settle" => settle = count(&value("--settle")?, "--settle")?,
                other => return Err(format!("unknown argument {other}")),
            }
        }
        let Some(report) = report else {
            return if args.is_empty() {
                Ok(None)
            } else {
                Err("--frames and --settle only mean something with --benchmark".to_owned())
            };
        };
        if frames == 0 {
            return Err("--frames must be at least 1".to_owned());
        }
        Ok(Some(Self {
            report,
            frames,
            settle,
        }))
    }
}

fn count(text: &str, name: &str) -> Result<usize, String> {
    text.parse()
        .map_err(|_| format!("{name} wants a whole number, not {text:?}"))
}

/// One frame as a report holds it: its steps, and each phase in microseconds.
pub fn frame_json(frame: &Frame) -> Value {
    let phases: Map<String, Value> = Phase::ALL
        .iter()
        .map(|phase| {
            let micros = u64::try_from(frame.phase(*phase).as_micros()).unwrap_or(u64::MAX);
            (phase.key().to_owned(), Value::from(micros))
        })
        .collect();
    let micros =
        |duration: std::time::Duration| u64::try_from(duration.as_micros()).unwrap_or(u64::MAX);
    let mut written = json!({
        "steps": frame.steps, "phases": phases,
        "gpu_execution_us": frame.gpu_execution.map(micros),
        "scene_gpu_execution_us": frame.scene_gpu_execution.map(micros),
    });
    for (key, counters) in [
        ("mesh_counters", frame.mesh_counters),
        ("scene_mesh_counters", frame.scene_mesh_counters),
    ] {
        if let Some(counters) = counters {
            written[key] = mesh_json(counters);
        }
    }
    for (key, counters) in [
        ("batch_counters", frame.batch_counters),
        ("scene_batch_counters", frame.scene_batch_counters),
    ] {
        if let Some(counters) = counters {
            written[key] = batch_json(counters);
        }
    }
    written
}

fn batch_json(counters: sindri_render::BatchDrawStats) -> Value {
    json!({
        "draw_calls": counters.draw_calls,
        "render_passes": counters.render_passes,
        "instances": counters.instances,
        "buffer_writes": counters.buffer_writes,
        "uniform_bytes": counters.uniform_bytes,
        "instance_bytes": counters.instance_bytes,
    })
}

fn mesh_json(counters: MeshCounters) -> Value {
    json!({
        "draw_calls": counters.meshes.draw_calls,
        "render_passes": counters.meshes.render_passes,
        "uniform_writes": counters.meshes.uniform_writes,
        "uniform_bytes": counters.meshes.uniform_bytes,
        "transient_geometry_uploads": counters.meshes.transient_geometry_uploads,
        "model_uploads": counters.model_uploads,
        "cached_geometry_uploads": counters.cached_geometry_uploads,
    })
}

/// A whole report: what was opened, how the editor was built, and each
/// section's frames.
pub fn report_json(
    opened: &str,
    window: [f32; 2],
    rest: Option<(f32, usize)>,
    editing: &[Frame],
    playing: &[Frame],
    errors: &[String],
) -> Value {
    json!({
        "host": "editor",
        "opened": opened,
        "optimized": !cfg!(debug_assertions),
        "window": window,
        // Frames drawn while the editor was left untouched for so many
        // seconds before measuring: an editor at rest should draw none.
        "rest": rest.map(|(seconds, frames)| json!({ "seconds": seconds, "frames": frames })),
        // What the console held as errors when the run ended: a run that
        // measured fast because its scripts failed should say so.
        "errors": errors,
        "sections": {
            "editing": editing.iter().map(frame_json).collect::<Vec<_>>(),
            "playing": playing.iter().map(frame_json).collect::<Vec<_>>(),
        },
    })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{BenchmarkPlan, DEFAULT_SETTLE, frame_json, report_json};
    use crate::profiler::{Frame, Phase};

    fn args(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| (*word).to_owned()).collect()
    }

    #[test]
    fn no_arguments_is_no_benchmark() {
        assert_eq!(BenchmarkPlan::from_args(&[]), Ok(None));
    }

    #[test]
    fn a_benchmark_reads_its_report_and_counts() {
        let plan = BenchmarkPlan::from_args(&args(&["--benchmark", "out.json", "--frames", "90"]))
            .unwrap()
            .unwrap();
        assert_eq!(plan.report.to_str(), Some("out.json"));
        assert_eq!(plan.frames, 90);
        assert_eq!(plan.settle, DEFAULT_SETTLE);
    }

    #[test]
    fn malformed_arguments_say_what_is_wrong() {
        for (words, said) in [
            (&["--benchmark"][..], "needs a value"),
            (
                &["--benchmark", "a.json", "--frames", "lots"],
                "whole number",
            ),
            (&["--benchmark", "a.json", "--frames", "0"], "at least 1"),
            (&["--frames", "10"], "only mean something"),
            (&["--fast"], "unknown argument"),
        ] {
            let error = BenchmarkPlan::from_args(&args(words)).unwrap_err();
            assert!(error.contains(said), "{words:?}: {error}");
        }
    }

    #[test]
    fn a_report_holds_every_phase_of_every_frame_in_microseconds() {
        let mut frame = Frame {
            steps: 2,
            ..Frame::default()
        };
        frame.phases[1] = Duration::from_micros(1500);
        let written = frame_json(&frame);
        assert_eq!(written["steps"], 2);
        assert_eq!(written["phases"][Phase::Effects.key()], 1500);
        assert_eq!(
            written["phases"].as_object().unwrap().len(),
            Phase::ALL.len()
        );
        let errors = ["Hero: no such field".to_owned()];
        let report = report_json(
            "fixtures/platformer",
            [1440.0, 1024.0],
            Some((3.0, 0)),
            &[],
            &[frame],
            &errors,
        );
        assert_eq!(report["rest"]["frames"], 0);
        assert_eq!(report["host"], "editor");
        assert_eq!(report["sections"]["playing"].as_array().unwrap().len(), 1);
        assert!(report["sections"]["editing"].as_array().unwrap().is_empty());
        assert_eq!(report["errors"][0], "Hero: no such field");
    }
}

#[cfg(test)]
mod mesh_tests {
    use super::frame_json;
    use crate::profiler::{Frame, MeshCounters};

    #[test]
    fn absent_views_are_omitted_and_measured_zero_views_are_kept() {
        let frame = Frame::default();
        let absent = frame_json(&frame);
        assert!(absent.get("mesh_counters").is_none());
        assert!(absent.get("scene_mesh_counters").is_none());
        assert!(absent["gpu_execution_us"].is_null());
        assert!(absent["scene_gpu_execution_us"].is_null());
        assert!(absent.get("batch_counters").is_none());
        assert!(absent.get("scene_batch_counters").is_none());
        let drawn = Frame {
            batch_counters: Some(sindri_render::BatchDrawStats::default()),
            scene_batch_counters: Some(sindri_render::BatchDrawStats {
                draw_calls: 5,
                ..Default::default()
            }),
            gpu_execution: Some(std::time::Duration::ZERO),
            scene_gpu_execution: Some(std::time::Duration::from_micros(23)),
            mesh_counters: Some(MeshCounters::default()),
            scene_mesh_counters: Some(MeshCounters {
                meshes: sindri_render::MeshDrawStats {
                    draw_calls: 3,
                    ..Default::default()
                },
                model_uploads: 2,
                ..Default::default()
            }),
            ..frame
        };
        let written = frame_json(&drawn);
        assert_eq!(written["batch_counters"]["draw_calls"], 0);
        assert_eq!(written["scene_batch_counters"]["draw_calls"], 5);
        assert_eq!(written["gpu_execution_us"], 0);
        assert_eq!(written["scene_gpu_execution_us"], 23);
        assert_eq!(written["mesh_counters"]["draw_calls"], 0);
        assert_eq!(written["scene_mesh_counters"]["draw_calls"], 3);
        assert_eq!(written["scene_mesh_counters"]["model_uploads"], 2);
        assert_eq!(written["mesh_counters"].as_object().unwrap().len(), 7);
    }
}
