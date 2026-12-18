//! Laser Slicer: the one command (world `command-plugin`) that does everything. While the form is
//! open, SolidCraft previews it live (on a scratch copy of the design): the slices are built as
//! plates, standing where they go, in a new part. Run writes the DXF sheets and the STL parts
//! into the folder the user approved at install (`files.write-file`), and keeps the plates if
//! asked. One Undo takes the plates back; SolidCraft writes the files only if the run succeeds.

use crate::*;
use serde_json::{Value, json};

wit_bindgen::generate!({ path: "wit", world: "command-plugin" });

use craft::plugin::{commands, files};
use craft::plugin::types::{CommandFailure, FieldFailure, PluginError};

struct Plugin;

/// The host calls one run may make: `runtime.limits.host_calls` in plugin.json,
/// read when building, so changing that one number changes both. SolidCraft installs the plugin
/// only if Preferences › Plugins › Max plugin host calls is at least that much.
fn host_calls() -> usize {
    const MANIFEST: &str = include_str!("../plugin.json");
    serde_json::from_str::<Value>(MANIFEST)
        .ok()
        .and_then(|m| m["runtime"]["limits"]["host_calls"].as_u64())
        .unwrap_or(256) as usize
}

fn invalid(field: &str, reason: impl ToString) -> PluginError {
    PluginError::InvalidInput(FieldFailure {
        field: field.into(),
        reason: reason.to_string(),
    })
}

fn failed(command: &str, reason: impl ToString) -> PluginError {
    PluginError::CommandFailed(CommandFailure {
        command: command.into(),
        reason: reason.to_string(),
    })
}

fn run(command: &str, args: Value) -> Result<Value, PluginError> {
    let reply = commands::run(command, &args.to_string())?;
    Ok(serde_json::from_str(&reply).unwrap_or(Value::Null))
}

impl exports::craft::plugin::entry::Guest for Plugin {
    fn execute(entry: String, params: String) -> Result<String, PluginError> {
        if entry != "slice" {
            return Err(invalid("entry", format!("no entry `{entry}`")));
        }
        let o = parse_options(&params).map_err(|(f, r)| invalid(&f, r))?;
        let run_opts = parse_run_options(&params).map_err(|(f, r)| invalid(&f, r))?;
        let mut calls = 0usize;

        // A live preview simplifies outlines more, so it redraws quickly; kept plates get more detail.
        let preview = run("plugin.preview", json!({}))?["preview"]
            .as_bool()
            .unwrap_or(false);
        calls += 1;
        let detail = if preview { 0.2 } else { 0.05 };
        let write = !preview && (run_opts.write_dxf || run_opts.write_stl);
        let build = preview || run_opts.keep_plates;
        if !write && !build {
            return Err(invalid(
                "write_dxf",
                "turn on writing the DXF or STL files, or keeping the plates: Run has nothing to do",
            ));
        }

        let inspect = run(
            "document.inspect",
            json!({"timeline": false, "measure": true}),
        )?;
        calls += 1;
        let all =
            bodies_from_inspect(&inspect.to_string()).map_err(|e| failed("document.inspect", e))?;
        let wanted = pick_bodies(&all, &o.bodies).map_err(|(f, r)| invalid(&f, r))?;
        if wanted.is_empty() {
            return Err(PluginError::Unsupported(
                "the design has no bodies to slice".into(),
            ));
        }
        let names: Vec<&str> = wanted.iter().map(|b| b.name.as_str()).collect();

        let mut meshes = Vec::new();
        for b in &wanted {
            let (args, _) = mesh_args(b, o.mesh_tolerance);
            let reply = commands::run("model.mesh", &args)?;
            calls += 1;
            meshes.push(mesh_from_reply(&reply).map_err(|e| failed("model.mesh", e))?);
        }
        let r = slicer::slice(&meshes, &o.slicer).map_err(PluginError::Unsupported)?;

        // The files, made before anything is written or built, so the budget is known.
        let output = if write {
            Some(output_files(&meshes, &r, &o, &run_opts).map_err(PluginError::Unsupported)?)
        } else {
            None
        };
        let writes = output.as_ref().map_or(0, |out| out.files.len());

        let taken: Vec<String> = all.iter().map(|b| b.name.clone()).collect();
        let plates = if build {
            preview_plates(&r, &o.slicer, &taken, detail)
        } else {
            vec![]
        };
        if build && plates.is_empty() {
            return Err(PluginError::Unsupported(
                "no plates came out: check the thickness and spacing".into(),
            ));
        }
        // Every command and every file written counts against the run's host calls, and running
        // out fails the run, so check the whole job first.
        let need = calls + writes + if build { preview_calls(&plates) } else { 0 };
        let budget = host_calls();
        if need > budget {
            let field = match o.slicer.mode {
                slicer::Mode::Stacked => "thickness",
                slicer::Mode::Radial => "radial_count",
                slicer::Mode::Interlocked => "spacing_x",
            };
            let advice = if preview {
                "Widen the spacing to preview. To just write the files, turn off Keep the plates and Run.".to_string()
            } else if build {
                "Turn off Keep the plates to write the files, or widen the spacing.".to_string()
            } else {
                format!("Write the DXF and the STL files in two runs ({writes} files now).")
            };
            return Err(invalid(
                field,
                format!(
                    "{} parts are too many for one run: it needs about {need} commands and a plugin may make {budget}. {advice}",
                    r.pieces.len()
                ),
            ));
        }

        // Written for real only once the whole run succeeds.
        let mut written = Vec::new();
        let mut file_warnings = Vec::new();
        if let Some(out) = output {
            for (path, bytes) in &out.files {
                files::write_file("exports", path, bytes)?;
                written.push(path.clone());
            }
            file_warnings = out.warnings;
        }
        let mut warnings = r.warnings.clone();
        warnings.extend(file_warnings);
        if !build {
            return Ok(json!({"parts": r.pieces.len(), "written": written, "notes": r.notes, "warnings": warnings}).to_string());
        }

        let hide: Vec<&str> = if o.hide_original {
            names.clone()
        } else {
            vec![]
        };
        let mut sketch = Value::Null;
        for (command, mut args) in preview_commands(&plates, &hide, Some("Laser slices")) {
            if command == "solid.extrude" && !sketch.is_null() {
                args["sketch"] = sketch.clone();
            }
            let reply = run(command, args)?;
            if command == "sketch.create" {
                sketch = reply["sketch"].clone();
            }
        }
        let made: Vec<&str> = plates.iter().map(|p| p.name.as_str()).collect();
        Ok(json!({"plates": made.len(), "bodies": made, "crossings": r.crossings, "written": written, "notes": r.notes, "warnings": warnings}).to_string())
    }
}

export!(Plugin);
