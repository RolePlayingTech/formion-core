//! formion-server: Zero-dependency multi-threaded headless HTTP/1.1 3D microservice.
//!
//! Designed as a lightweight (~1.3 MB, <5 MB scratch container) drop-in runtime service
//! replacing heavy headless cloud Blender workers for procedural 3D synthesis and runtime
//! asset processing (import .glb/.obj/.stl -> decimate/transform/boolean -> export).
//!
//! Endpoints:
//!   GET  /health                              -> {"status":"ok","version":"...","workers":N}
//!   GET  /spec[?dialect=compact|gbnf=1|topic=] -> Formion-Pipe/DSL spec, topic spec, or GBNF grammar
//!   POST /v1/eval                             -> Evaluate Formion-Pipe with optional base64 `assets` and `unit` (default m)
//!   POST /v1/process                          -> Direct asset processor (import -> scale/center_z0/decimate -> export; optional `unit`)

use formion_core::{MeshInvariants, Scene};
use formion_lang::{eval_script, spec_topic, Dialect, SPEC_COMPACT, SPEC_PIPE, SPEC_PIPE_GBNF};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX_BODY_BYTES: usize = 16 * 1024 * 1024; // 16 MB request cap
const MAX_HEADER_LINE_BYTES: usize = 16 * 1024; // 16 KB per HTTP request/header line
const REQUEST_READ_DEADLINE: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReadLineError {
    TooLong,
    InvalidUtf8,
    TimedOut,
    Io,
}

impl ReadLineError {
    fn as_str(self) -> &'static str {
        match self {
            Self::TooLong => "header line exceeds limit",
            Self::InvalidUtf8 => "invalid utf-8 in header",
            Self::TimedOut => "request read timeout",
            Self::Io => "read error",
        }
    }
}

#[cfg(test)]
fn read_line_limited<R: BufRead>(reader: &mut R, buf: &mut String, max_bytes: usize) -> Result<usize, ReadLineError> {
    read_line_limited_with_hook(reader, buf, max_bytes, |_| true)
}

fn read_line_limited_with_hook<R: BufRead, F: FnMut(&mut R) -> bool>(
    reader: &mut R,
    buf: &mut String,
    max_bytes: usize,
    mut before_fill: F,
) -> Result<usize, ReadLineError> {
    buf.clear();
    let mut raw: Vec<u8> = Vec::new();
    loop {
        if !before_fill(reader) {
            return Err(ReadLineError::TimedOut);
        }
        let avail = match reader.fill_buf() {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e)
                if e.kind() == std::io::ErrorKind::TimedOut
                    || e.kind() == std::io::ErrorKind::WouldBlock =>
            {
                return Err(ReadLineError::TimedOut);
            }
            Err(_) => return Err(ReadLineError::Io),
        };
        if avail.is_empty() {
            break;
        }
        let nl_pos = avail.iter().position(|&b| b == b'\n');
        let take = nl_pos.map_or(avail.len(), |p| p + 1);
        if raw.len() + take > max_bytes {
            return Err(ReadLineError::TooLong);
        }
        raw.extend_from_slice(&avail[..take]);
        reader.consume(take);
        if nl_pos.is_some() {
            break;
        }
    }
    let total = raw.len();
    let s = String::from_utf8(raw).map_err(|_| ReadLineError::InvalidUtf8)?;
    *buf = s;
    Ok(total)
}

fn parse_worker_count(raw: Option<&str>, default_workers: usize) -> usize {
    raw.and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(default_workers)
        .clamp(1, 64)
}

struct Config {
    bind: String,
    workers: usize,
}

fn parse_args() -> Config {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut bind = std::env::var("FORMION_BIND").unwrap_or_else(|_| "127.0.0.1:8080".into());
    let default_workers = thread::available_parallelism()
        .map(|n| n.get().clamp(1, 8))
        .unwrap_or(4);
    let env_workers = std::env::var("FORMION_WORKERS").ok();
    let mut workers = parse_worker_count(env_workers.as_deref(), default_workers);

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--bind" | "-b" if i + 1 < args.len() => {
                bind = args[i + 1].clone();
                i += 2;
            }
            "--workers" | "-w" if i + 1 < args.len() => {
                workers = args[i + 1].parse().unwrap_or(default_workers).clamp(1, 64);
                i += 2;
            }
            "-h" | "--help" => {
                println!(
                    "formion-server {VERSION} — headless pure-Rust 3D HTTP microservice\n\
                     USAGE: formion-server [--bind 127.0.0.1:8080] [--workers 4]\n\
                     ENDPOINTS:\n\
                       GET  /health\n\
                       GET  /spec[?dialect=compact|gbnf=1|topic=deform|curves|uv|normals|remesh|scene|assert|anim|stdlib]\n\
                       POST /v1/eval\n\
                       POST /v1/process"
                );
                std::process::exit(0);
            }
            _ => i += 1,
        }
    }
    Config { bind, workers }
}

/// Minimal pure-Rust RFC 4648 base64 decoder (zero external crates).
fn base64_decode(input: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0u8;
    for b in input.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        if b == b'=' {
            break;
        }
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return Err(format!("invalid base64 byte 0x{b:02x}")),
        };
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    Ok(out)
}

struct HttpResponse {
    status: u16,
    reason: &'static str,
    content_type: &'static str,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl HttpResponse {
    fn json(status: u16, reason: &'static str, val: Value) -> Self {
        Self {
            status,
            reason,
            content_type: "application/json; charset=utf-8",
            headers: Vec::new(),
            body: val.to_string().into_bytes(),
        }
    }

    fn text(status: u16, reason: &'static str, body: String) -> Self {
        Self {
            status,
            reason,
            content_type: "text/plain; charset=utf-8",
            headers: Vec::new(),
            body: body.into_bytes(),
        }
    }

    fn write_to(&self, stream: &mut TcpStream) {
        let mut head = format!(
            "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n",
            self.status,
            self.reason,
            self.content_type,
            self.body.len()
        );
        for (k, v) in &self.headers {
            head.push_str(&format!("{k}: {v}\r\n"));
        }
        head.push_str("\r\n");
        let _ = stream.write_all(head.as_bytes());
        let _ = stream.write_all(&self.body);
        let _ = stream.flush();
    }
}

fn content_type_for(fmt: &str) -> &'static str {
    match fmt {
        "glb" => "model/gltf-binary",
        "obj" => "text/plain; charset=utf-8",
        "stl" => "model/stl",
        "3mf" => "model/3mf",
        "step" | "stp" => "application/step",
        "png" => "image/png",
        "svg" => "image/svg+xml",
        _ => "application/octet-stream",
    }
}

fn parse_opt_bool(req: &Value, field: &str, default: bool) -> Result<bool, String> {
    match req.get(field) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v
            .as_bool()
            .ok_or_else(|| format!("'{field}' must be a boolean")),
    }
}

fn parse_opt_size(req: &Value) -> Result<usize, String> {
    match req.get("size") {
        None | Some(Value::Null) => Ok(512),
        Some(v) => v
            .as_u64()
            .map(|n| n.clamp(128, 2048) as usize)
            .ok_or_else(|| "'size' must be a non-negative integer".into()),
    }
}

fn export_error_status(err: &str) -> (u16, &'static str) {
    let lower = err.to_ascii_lowercase();
    if lower.starts_with("unknown ")
        || lower.starts_with("unsupported ")
        || lower.starts_with("invalid ")
    {
        (400, "Bad Request")
    } else {
        (422, "Unprocessable Entity")
    }
}

fn handle_eval(body: &[u8]) -> HttpResponse {
    let t0 = Instant::now();
    let req: Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(e) => return HttpResponse::json(400, "Bad Request", json!({ "ok": false, "error": format!("invalid JSON: {e}") })),
    };
    let Some(code) = req.get("code").and_then(|v| v.as_str()) else {
        return HttpResponse::json(400, "Bad Request", json!({ "ok": false, "error": "missing 'code' string" }));
    };
    let strict = match parse_opt_bool(&req, "strict", true) {
        Ok(b) => b,
        Err(e) => return HttpResponse::json(400, "Bad Request", json!({ "ok": false, "error": e })),
    };
    let dialect_s = req.get("dialect").and_then(|v| v.as_str()).unwrap_or("pipe");
    let dialect = match Dialect::parse_name(dialect_s) {
        Ok(d) => d,
        Err(e) => return HttpResponse::json(400, "Bad Request", json!({ "ok": false, "error": e })),
    };
    let format = req
        .get("format")
        .and_then(|v| v.as_str())
        .unwrap_or("json")
        .trim_start_matches('.')
        .to_lowercase();
    let size = match parse_opt_size(&req) {
        Ok(s) => s,
        Err(e) => return HttpResponse::json(400, "Bad Request", json!({ "ok": false, "error": e })),
    };
    let part = match req.get("part") {
        None | Some(Value::Null) => None,
        Some(v) => match v.as_str() {
            Some(s) => Some(s),
            None => return HttpResponse::json(400, "Bad Request", json!({ "ok": false, "error": "'part' must be a string" })),
        },
    };
    let export_scene = match parse_opt_bool(&req, "scene", false) {
        Ok(b) => b,
        Err(e) => return HttpResponse::json(400, "Bad Request", json!({ "ok": false, "error": e })),
    };
    if export_scene && part.is_some() {
        return HttpResponse::json(
            400,
            "Bad Request",
            json!({ "ok": false, "error": "'scene: true' cannot be combined with 'part'" }),
        );
    }
    let view = req.get("view").and_then(|v| v.as_str()).unwrap_or("quad");
    let clip = match req.get("clip") {
        None | Some(Value::Null) => None,
        Some(v) => match v.as_str() {
            Some(s) if !s.trim().is_empty() => Some(s),
            _ => return HttpResponse::json(400, "Bad Request", json!({ "ok": false, "error": "'clip' must be a non-empty string" })),
        },
    };
    let eval_time = match req.get("time") {
        None | Some(Value::Null) => None,
        Some(v) => match v.as_f64() {
            Some(t) if t.is_finite() && t >= 0.0 => Some(t),
            _ => {
                return HttpResponse::json(
                    400,
                    "Bad Request",
                    json!({ "ok": false, "error": "'time' must be a finite non-negative number" }),
                )
            }
        },
    };
    let view_lower = view.trim().to_ascii_lowercase();
    let is_anim_view = view_lower == "anim" || view_lower.starts_with("anim:") || view_lower.starts_with("anim@");
    if eval_time.is_some() && matches!(format.as_str(), "json" | "text") {
        return HttpResponse::json(
            400,
            "Bad Request",
            json!({ "ok": false, "error": "'time' is only supported for geometry/render formats (glb, step, 3mf, stl, obj, png, svg), not 'json'/'text'" }),
        );
    }
    if eval_time.is_some() && format == "png" && is_anim_view {
        return HttpResponse::json(
            400,
            "Bad Request",
            json!({ "ok": false, "error": "'time' cannot be combined with view='anim*' (use a static view or view='anim@<sec>')" }),
        );
    }
    let mut effective_view = view.to_string();
    if let Some(clip_name) = clip {
        if eval_time.is_none() {
            if format == "png" && view_lower == "anim" {
                effective_view = format!("anim:{clip_name}");
            } else {
                return HttpResponse::json(
                    400,
                    "Bad Request",
                    json!({ "ok": false, "error": "'clip' requires 'time' (or format='png' with view='anim')" }),
                );
            }
        }
    }

    let mut scene = Scene::new();
    scene.strict_manifold = strict;
    if let Some(u) = req.get("unit").and_then(|v| v.as_str()) {
        match formion_core::Unit::parse(u) {
            Ok(unit) => scene.unit = unit,
            Err(e) => return HttpResponse::json(400, "Bad Request", json!({ "ok": false, "error": e })),
        }
    }
    scene.allow_fs_import = false; // Zero host filesystem access in multi-tenant server!
    scene.max_statements = 1_024;

    // Attach any uploaded in-memory base64 assets (for `load("item.glb")` inside scripts)
    if let Some(assets) = req.get("assets").and_then(|v| v.as_object()) {
        for (k, v) in assets {
            if let Some(b64) = v.as_str() {
                match base64_decode(b64) {
                    Ok(bytes) => scene.insert_asset(k.clone(), bytes),
                    Err(e) => {
                        return HttpResponse::json(
                            400,
                            "Bad Request",
                            json!({ "ok": false, "error": format!("asset '{k}' base64 decode: {e}") }),
                        )
                    }
                }
            }
        }
    }

    let obs = match eval_script(&mut scene, dialect, code) {
        Ok(o) => o,
        Err(e) => return HttpResponse::json(422, "Unprocessable Entity", json!({ "ok": false, "error": e })),
    };
    let ms = t0.elapsed().as_secs_f64() * 1000.0;

    if format == "text" {
        let mut resp = HttpResponse::text(200, "OK", obs.text);
        resp.headers.push(("X-Formion-Exec-Ms".into(), format!("{ms:.2}")));
        return resp;
    }
    if format == "json" {
        let mut resp = HttpResponse::json(200, "OK", json!({
            "ok": obs.ok,
            "elapsed_ms": (ms * 100.0).round() / 100.0,
            "text": obs.text,
            "parts": obs.parts,
            "diff": obs.diff,
            "warnings": obs.warnings,
        }));
        resp.headers.push(("X-Formion-Exec-Ms".into(), format!("{ms:.2}")));
        return resp;
    }

    if let Some(t) = eval_time {
        scene = match scene.scene_at(clip, t) {
            Ok(posed) => posed,
            Err(e) => {
                return HttpResponse::json(
                    422,
                    "Unprocessable Entity",
                    json!({ "ok": false, "error": e.to_string() }),
                )
            }
        };
    }

    let mesh_for_inv = if export_scene || (format == "png" && is_anim_view) {
        scene.merged_scene_mesh()
    } else {
        scene.merged_mesh(part)
    };
    let mesh = match mesh_for_inv {
        Ok(m) => m,
        Err(e) => return HttpResponse::json(422, "Unprocessable Entity", json!({ "ok": false, "error": e.to_string() })),
    };
    let inv = MeshInvariants::compute(&mesh);
    let out_bytes: Result<Vec<u8>, String> = if export_scene {
        match format.as_str() {
            "png" => scene
                .render_preview_scene_view_bytes(size, &effective_view)
                .map_err(|e| e.to_string()),
            "svg" => scene
                .export_blueprint_svg_scene_string()
                .map(String::into_bytes)
                .map_err(|e| e.to_string()),
            other => scene.export_scene_bytes(other).map_err(|e| e.to_string()),
        }
    } else {
        match format.as_str() {
            "png" => scene
                .render_preview_view_bytes(part, size, &effective_view)
                .map_err(|e| e.to_string()),
            "svg" => formion_core::render::render_blueprint_svg_string_with_unit(&mesh, part.unwrap_or("FORMION PART"), scene.unit)
                .map(String::into_bytes),
            other => scene.export_mesh_bytes(&mesh, other),
        }
    };
    match out_bytes {
        Ok(bytes) => HttpResponse {
            status: 200,
            reason: "OK",
            content_type: content_type_for(&format),
            headers: vec![
                ("X-Formion-Exec-Ms".into(), format!("{:.2}", t0.elapsed().as_secs_f64() * 1000.0)),
                ("X-Formion-Watertight".into(), inv.watertight.to_string()),
                ("X-Formion-NonManifold".into(), inv.non_manifold_edges.to_string()),
                ("X-Formion-Verts".into(), inv.verts.to_string()),
                ("X-Formion-Faces".into(), inv.faces.to_string()),
            ],
            body: bytes,
        },
        Err(e) => {
            let (status, reason) = export_error_status(&e);
            HttpResponse::json(status, reason, json!({ "ok": false, "error": e }))
        }
    }
}

fn handle_process(body: &[u8]) -> HttpResponse {
    let t0 = Instant::now();
    let req: Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(e) => return HttpResponse::json(400, "Bad Request", json!({ "ok": false, "error": format!("invalid JSON: {e}") })),
    };
    let Some(b64) = req.get("asset_base64").and_then(|v| v.as_str()) else {
        return HttpResponse::json(400, "Bad Request", json!({ "ok": false, "error": "missing 'asset_base64'" }));
    };
    let in_fmt = req.get("input_format").and_then(|v| v.as_str()).unwrap_or("glb");
    let out_fmt = req
        .get("output_format")
        .and_then(|v| v.as_str())
        .unwrap_or("glb")
        .trim_start_matches('.')
        .to_lowercase();
    let size = match parse_opt_size(&req) {
        Ok(s) => s,
        Err(e) => return HttpResponse::json(400, "Bad Request", json!({ "ok": false, "error": e })),
    };
    let view = req.get("view").and_then(|v| v.as_str()).unwrap_or("quad");

    let raw = match base64_decode(b64) {
        Ok(b) => b,
        Err(e) => return HttpResponse::json(400, "Bad Request", json!({ "ok": false, "error": e })),
    };
    let yup = req.get("yup").and_then(|v| v.as_bool());
    let mut mesh = match formion_core::import::import_mesh_bytes_with_opts(&raw, in_fmt, yup) {
        Ok(m) => m,
        Err(e) => return HttpResponse::json(422, "Unprocessable Entity", json!({ "ok": false, "error": e })),
    };
    let out_unit = match req.get("unit").and_then(|v| v.as_str()) {
        Some(u) => match formion_core::Unit::parse(u) {
            Ok(unit) => unit,
            Err(e) => return HttpResponse::json(400, "Bad Request", json!({ "ok": false, "error": e })),
        },
        None => formion_core::Unit::default(),
    };
    // glTF positions are always metres (and `.glb` export scales back to metres), so
    // convert them to the requested unit like `load()` does. `.obj`/`.stl` carry no
    // unit and are read as model units, matching their export.
    let k = out_unit.meters_per_unit();
    if in_fmt.trim_start_matches('.').eq_ignore_ascii_case("glb") && k != 1.0 {
        mesh.scale(formion_core::math::Vec3::new(1.0 / k, 1.0 / k, 1.0 / k));
    }

    if let Some(scale_val) = req.get("scale") {
        let scale_vec = if let Some(s) = scale_val.as_f64() {
            Some((s, s, s))
        } else if let Some(arr) = scale_val.as_array().filter(|a| a.len() == 3) {
            match (arr[0].as_f64(), arr[1].as_f64(), arr[2].as_f64()) {
                (Some(sx), Some(sy), Some(sz)) => Some((sx, sy, sz)),
                _ => None,
            }
        } else {
            None
        };
        let Some((sx, sy, sz)) = scale_vec else {
            return HttpResponse::json(
                400,
                "Bad Request",
                json!({ "ok": false, "error": "'scale' must be a non-zero number or 3-element array [sx, sy, sz]" }),
            );
        };
        if !sx.is_finite() || !sy.is_finite() || !sz.is_finite() || sx.abs() <= 1e-9 || sy.abs() <= 1e-9 || sz.abs() <= 1e-9 {
            return HttpResponse::json(
                400,
                "Bad Request",
                json!({ "ok": false, "error": "'scale' values must be finite and non-zero" }),
            );
        }
        mesh.scale(formion_core::math::Vec3::new(sx, sy, sz));
    }
    if req.get("center_z0").and_then(|v| v.as_bool()).unwrap_or(false) {
        let bb = mesh.aabb();
        let c = bb.center();
        mesh.translate(formion_core::math::Vec3::new(-c.x, -c.y, -bb.min.z));
    }
    if !mesh.verts.iter().all(|v| v.is_finite()) {
        return HttpResponse::json(
            422,
            "Unprocessable Entity",
            json!({ "ok": false, "error": "mesh transform produced non-finite vertex coordinates" }),
        );
    }
    let decimate_ratio = req.get("decimate").and_then(|v| v.as_f64());
    let target_faces = req.get("target_faces").and_then(|v| v.as_u64()).map(|n| n as usize);
    if decimate_ratio.is_some() || target_faces.is_some() {
        let ratio = decimate_ratio.unwrap_or(1.0);
        mesh = match formion_core::ops::decimate_mesh(&mesh, ratio, target_faces, 1) {
            Ok(m) => m,
            Err(e) => return HttpResponse::json(422, "Unprocessable Entity", json!({ "ok": false, "error": e })),
        };
    }

    let inv = MeshInvariants::compute(&mesh);
    let out_bytes = match out_fmt.as_str() {
        "png" => formion_core::render::render_view_png_bytes_with_unit(&mesh, size, view, out_unit),
        "svg" => formion_core::render::render_blueprint_svg_string_with_unit(&mesh, "PROCESSED ITEM", out_unit)
            .map(|s| s.into_bytes()),
        other => formion_core::export::export_mesh_bytes_with_unit(&mesh, other, out_unit),
    };
    match out_bytes {
        Ok(bytes) => HttpResponse {
            status: 200,
            reason: "OK",
            content_type: content_type_for(&out_fmt),
            headers: vec![
                ("X-Formion-Exec-Ms".into(), format!("{:.2}", t0.elapsed().as_secs_f64() * 1000.0)),
                ("X-Formion-Watertight".into(), inv.watertight.to_string()),
                ("X-Formion-NonManifold".into(), inv.non_manifold_edges.to_string()),
                ("X-Formion-Verts".into(), inv.verts.to_string()),
                ("X-Formion-Faces".into(), inv.faces.to_string()),
            ],
            body: bytes,
        },
        Err(e) => {
            let (status, reason) = export_error_status(&e);
            HttpResponse::json(status, reason, json!({ "ok": false, "error": e }))
        }
    }
}

fn send_read_line_error(err: ReadLineError, is_header: bool, stream: &mut TcpStream) {
    match err {
        ReadLineError::TimedOut => {
            HttpResponse::json(408, "Request Timeout", json!({ "error": err.as_str() })).write_to(stream);
        }
        ReadLineError::TooLong if is_header => {
            HttpResponse::json(431, "Request Header Fields Too Large", json!({ "error": err.as_str() }))
                .write_to(stream);
        }
        _ => {
            HttpResponse::json(400, "Bad Request", json!({ "error": err.as_str() })).write_to(stream);
        }
    }
}

fn apply_remaining_deadline(reader: &mut BufReader<TcpStream>, deadline: Instant) -> bool {
    match deadline.checked_duration_since(Instant::now()) {
        Some(rem) if !rem.is_zero() => {
            let _ = reader.get_ref().set_read_timeout(Some(rem));
            true
        }
        _ => false,
    }
}

fn handle_connection(mut stream: TcpStream, workers: usize) {
    let deadline = Instant::now() + REQUEST_READ_DEADLINE;
    let _ = stream.set_read_timeout(Some(REQUEST_READ_DEADLINE));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));

    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });

    let mut req_line = String::new();
    match read_line_limited_with_hook(&mut reader, &mut req_line, MAX_HEADER_LINE_BYTES, |r| {
        apply_remaining_deadline(r, deadline)
    }) {
        Ok(0) => return,
        Ok(_) => {}
        Err(err) => {
            send_read_line_error(err, false, &mut stream);
            return;
        }
    }
    let parts: Vec<&str> = req_line.split_whitespace().collect();
    if parts.len() < 2 {
        HttpResponse::json(400, "Bad Request", json!({ "error": "malformed HTTP request" })).write_to(&mut stream);
        return;
    }
    let method = parts[0];
    let target = parts[1];
    let path = target.split('?').next().unwrap_or(target);

    let mut headers: HashMap<String, String> = HashMap::new();
    let mut header_lines = 0usize;
    loop {
        let mut line = String::new();
        match read_line_limited_with_hook(&mut reader, &mut line, MAX_HEADER_LINE_BYTES, |r| {
            apply_remaining_deadline(r, deadline)
        }) {
            Ok(0) => break,
            Ok(_) => {}
            Err(err) => {
                send_read_line_error(err, true, &mut stream);
                return;
            }
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        header_lines += 1;
        if header_lines > 128 {
            HttpResponse::json(431, "Request Header Fields Too Large", json!({ "error": "too many headers" })).write_to(&mut stream);
            return;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim().to_string();
            if key == "content-length" && headers.contains_key("content-length") {
                HttpResponse::json(400, "Bad Request", json!({ "error": "duplicate Content-Length header" }))
                    .write_to(&mut stream);
                return;
            }
            headers.insert(key, val);
        }
        if headers.len() > 64 {
            HttpResponse::json(431, "Request Header Fields Too Large", json!({ "error": "too many headers" })).write_to(&mut stream);
            return;
        }
    }

    if headers.contains_key("transfer-encoding") {
        HttpResponse::json(501, "Not Implemented", json!({ "error": "transfer-encoding not supported; send Content-Length" })).write_to(&mut stream);
        return;
    }

    let content_len: usize = match headers.get("content-length") {
        None => 0,
        Some(raw) => match raw.parse::<usize>() {
            Ok(n) => n,
            Err(_) => {
                HttpResponse::json(400, "Bad Request", json!({ "error": "invalid Content-Length header" }))
                    .write_to(&mut stream);
                return;
            }
        },
    };
    if content_len > MAX_BODY_BYTES {
        HttpResponse::json(413, "Payload Too Large", json!({ "error": format!("payload exceeds {MAX_BODY_BYTES} bytes") })).write_to(&mut stream);
        return;
    }
    if content_len > 0
        && headers
            .get("expect")
            .is_some_and(|e| e.eq_ignore_ascii_case("100-continue"))
        && (stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n").is_err() || stream.flush().is_err())
    {
        return;
    }
    let mut body: Vec<u8> = Vec::with_capacity(content_len.min(64 * 1024));
    if content_len > 0 {
        let mut chunk = [0u8; 16 * 1024];
        while body.len() < content_len {
            if !apply_remaining_deadline(&mut reader, deadline) {
                HttpResponse::json(408, "Request Timeout", json!({ "error": "request body read timeout" }))
                    .write_to(&mut stream);
                return;
            }
            let want = (content_len - body.len()).min(chunk.len());
            match reader.read(&mut chunk[..want]) {
                Ok(0) => {
                    HttpResponse::json(400, "Bad Request", json!({ "error": "incomplete request body" }))
                        .write_to(&mut stream);
                    return;
                }
                Ok(n) => body.extend_from_slice(&chunk[..n]),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e)
                    if e.kind() == std::io::ErrorKind::TimedOut
                        || e.kind() == std::io::ErrorKind::WouldBlock =>
                {
                    HttpResponse::json(408, "Request Timeout", json!({ "error": "request body read timeout" }))
                        .write_to(&mut stream);
                    return;
                }
                Err(_) => {
                    HttpResponse::json(400, "Bad Request", json!({ "error": "incomplete request body" }))
                        .write_to(&mut stream);
                    return;
                }
            }
        }
    }

    let resp = catch_unwind(AssertUnwindSafe(|| match (method, path) {
        ("GET", "/health") => HttpResponse::json(200, "OK", json!({
            "status": "ok",
            "version": VERSION,
            "workers": workers,
        })),
        ("GET", "/spec") => {
            let query = target.split_once('?').map(|(_, q)| q).unwrap_or("");
            let topic_val = query.split('&').find_map(|kv| kv.strip_prefix("topic="));
            if let Some(topic) = topic_val.filter(|s| !s.is_empty()) {
                match spec_topic(topic) {
                    Ok(s) => HttpResponse::text(200, "OK", s.to_string()),
                    Err(e) => HttpResponse::json(400, "Bad Request", json!({ "ok": false, "error": e })),
                }
            } else if query.split('&').any(|kv| kv == "gbnf=1") {
                HttpResponse::text(200, "OK", SPEC_PIPE_GBNF.to_string())
            } else if query.split('&').any(|kv| kv == "dialect=compact") {
                HttpResponse::text(200, "OK", SPEC_COMPACT.to_string())
            } else {
                HttpResponse::text(200, "OK", SPEC_PIPE.to_string())
            }
        }
        ("POST", "/v1/eval") => handle_eval(&body),
        ("POST", "/v1/process") => handle_process(&body),
        _ => HttpResponse::json(
            404,
            "Not Found",
            json!({
                "ok": false,
                "error": format!("unknown route {method} {target}; valid endpoints: GET /health, GET /spec, POST /v1/eval, POST /v1/process")
            }),
        ),
    }))
    .unwrap_or_else(|payload| {
        let msg = payload
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| payload.downcast_ref::<String>().map(|s| s.as_str()))
            .unwrap_or("unknown panic");
        eprintln!("ERR: worker panic recovered on {method} {path}: {msg}");
        HttpResponse::json(500, "Internal Server Error", json!({ "ok": false, "error": "internal worker panic recovered" }))
    });

    resp.write_to(&mut stream);
}

fn send_503(mut s: TcpStream, reason: &'static str) {
    let _ = s.set_write_timeout(Some(Duration::from_millis(250)));
    let mut resp = HttpResponse::json(503, "Service Unavailable", json!({ "ok": false, "error": reason }));
    resp.headers.push(("Retry-After".to_string(), "1".to_string()));
    resp.write_to(&mut s);
}

fn main() {
    let cfg = parse_args();
    let listener = TcpListener::bind(&cfg.bind).unwrap_or_else(|e| {
        eprintln!("ERR: failed to bind {}: {e}", cfg.bind);
        std::process::exit(1);
    });
    eprintln!("formion-server {VERSION} listening on http://{} (workers={})", cfg.bind, cfg.workers);

    // Bounded worker pool using standard library channels (zero external crates)
    let (tx, rx) = mpsc::sync_channel::<TcpStream>(cfg.workers * 8);
    let rx = Arc::new(Mutex::new(rx));
    let n_workers = cfg.workers;
    for _ in 0..n_workers {
        let r = Arc::clone(&rx);
        thread::spawn(move || loop {
            let conn = {
                let guard = match r.lock() {
                    Ok(g) => g,
                    Err(_) => break,
                };
                match guard.recv() {
                    Ok(s) => s,
                    Err(_) => break,
                }
            };
            let _ = catch_unwind(AssertUnwindSafe(|| handle_connection(conn, n_workers)));
        });
    }
    // Drop main's copy of rx so Disconnected fires if all workers ever exit.
    drop(rx);

    for incoming in listener.incoming() {
        match incoming {
            Ok(stream) => match tx.try_send(stream) {
                Ok(()) => {}
                Err(mpsc::TrySendError::Full(s)) => send_503(s, "worker queue saturated"),
                Err(mpsc::TrySendError::Disconnected(s)) => send_503(s, "worker pool unavailable"),
            },
            Err(e) => {
                eprintln!("WARN: accept failed: {e}");
                thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn read_line_limited_handles_multibyte_utf8_across_buffer_chunks() {
        // Split a 3-byte UTF-8 char ('€' = E2 82 AC) across 2-byte BufReader chunks.
        let payload = "X-Test: €uro\r\n".as_bytes();
        let mut reader = BufReader::with_capacity(2, Cursor::new(payload));
        let mut line = String::new();
        let n = read_line_limited(&mut reader, &mut line, 1024).expect("must decode split UTF-8");
        assert_eq!(n, payload.len());
        assert_eq!(line, "X-Test: €uro\r\n");
    }

    #[test]
    fn read_line_limited_distinguishes_too_long_and_invalid_utf8() {
        let mut line = String::new();
        let mut r1 = BufReader::new(Cursor::new(b"abcdef\n"));
        assert_eq!(read_line_limited(&mut r1, &mut line, 4), Err(ReadLineError::TooLong));

        let mut r2 = BufReader::new(Cursor::new(b"\xff\xfe\n"));
        assert_eq!(read_line_limited(&mut r2, &mut line, 32), Err(ReadLineError::InvalidUtf8));
    }

    #[test]
    fn parse_worker_count_clamps_zero_and_huge_values() {
        assert_eq!(parse_worker_count(Some("0"), 4), 1);
        assert_eq!(parse_worker_count(Some("999999"), 4), 64);
        assert_eq!(parse_worker_count(Some("abc"), 4), 4);
        assert_eq!(parse_worker_count(None, 4), 4);
        assert_eq!(parse_worker_count(Some("8"), 4), 8);
    }

    fn base64_encode(bytes: &[u8]) -> String {
        const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let n = chunk.iter().enumerate().fold(0u32, |n, (i, &b)| n | (u32::from(b) << (16 - 8 * i)));
            for i in 0..4 {
                if i <= chunk.len() {
                    out.push(ALPHABET[((n >> (18 - 6 * i)) & 63) as usize] as char);
                } else {
                    out.push('=');
                }
            }
        }
        out
    }

    #[test]
    fn process_converts_glb_metres_to_the_requested_unit() {
        use formion_core::export::export_mesh_bytes;
        use formion_core::math::Vec3;
        use formion_core::primitives::make_box;

        let process = |in_fmt: &str, asset: &[u8], out_fmt: &str, unit: &str| {
            let body = json!({
                "asset_base64": base64_encode(asset),
                "input_format": in_fmt,
                "output_format": out_fmt,
                "unit": unit,
            });
            let resp = handle_process(body.to_string().as_bytes());
            assert_eq!(resp.status, 200, "{in_fmt}->{out_fmt} unit={unit}");
            formion_core::import::import_mesh_bytes(&resp.body, out_fmt).unwrap().aabb().size()
        };
        let close = |a: Vec3, b: Vec3| (a - b).len() < 1e-6 * b.len();

        // A GLB is in metres on both ends, so GLB -> GLB keeps its size for every unit.
        let glb = export_mesh_bytes(&make_box(0.1, 0.2, 0.3, 1), "glb").unwrap();
        let metres = formion_core::import::read_glb_bytes(&glb).unwrap().aabb().size();
        for unit in ["m", "cm", "mm", "in"] {
            let size = process("glb", &glb, "glb", unit);
            assert!(close(size, metres), "unit={unit}: {size:?} != {metres:?}");
        }
        // Unit-less STL output carries the model in the requested unit.
        assert!(close(process("glb", &glb, "stl", "mm"), metres * 1000.0));
        // Unit-less STL input is already in model units and is left alone.
        let stl = export_mesh_bytes(&make_box(10.0, 20.0, 30.0, 1), "stl").unwrap();
        let size = process("stl", &stl, "stl", "mm");
        assert!(close(size, Vec3::new(10.0, 20.0, 30.0)), "{size:?}");
    }

    #[test]
    fn handle_connection_supports_expect_100_continue_and_rejects_bad_content_length() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();

        let srv = thread::spawn(move || {
            for _ in 0..2 {
                let (stream, _) = listener.accept().unwrap();
                handle_connection(stream, 2);
            }
        });

        // 1. Expect: 100-continue POST /v1/eval
        let mut c1 = TcpStream::connect(addr).unwrap();
        c1.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let body = r#"{"code":"p = box(1,1,1)"}"#;
        write!(
            c1,
            "POST /v1/eval HTTP/1.1\r\nHost: localhost\r\nExpect: 100-continue\r\nContent-Length: {}\r\n\r\n",
            body.len()
        )
        .unwrap();
        let mut interim = [0u8; 25];
        c1.read_exact(&mut interim).unwrap();
        assert_eq!(&interim, b"HTTP/1.1 100 Continue\r\n\r\n");
        c1.write_all(body.as_bytes()).unwrap();
        let mut resp1 = String::new();
        c1.read_to_string(&mut resp1).unwrap();
        assert!(resp1.starts_with("HTTP/1.1 200 OK\r\n"), "got: {resp1}");

        // 2. Malformed Content-Length -> 400 Bad Request
        let mut c2 = TcpStream::connect(addr).unwrap();
        c2.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        c2.write_all(b"POST /v1/eval HTTP/1.1\r\nHost: localhost\r\nContent-Length: nope\r\n\r\n")
            .unwrap();
        let mut resp2 = String::new();
        c2.read_to_string(&mut resp2).unwrap();
        assert!(resp2.starts_with("HTTP/1.1 400 Bad Request\r\n"), "got: {resp2}");

        srv.join().unwrap();
    }

    #[test]
    fn handle_connection_rejects_duplicate_content_length_and_transfer_encoding() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();

        let srv = thread::spawn(move || {
            for _ in 0..2 {
                let (stream, _) = listener.accept().unwrap();
                handle_connection(stream, 2);
            }
        });

        let mut c1 = TcpStream::connect(addr).unwrap();
        c1.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        c1.write_all(
            b"POST /v1/eval HTTP/1.1\r\nHost: localhost\r\nContent-Length: 2\r\nContent-Length: 4\r\n\r\n{}",
        )
        .unwrap();
        let mut resp1 = String::new();
        c1.read_to_string(&mut resp1).unwrap();
        assert!(resp1.starts_with("HTTP/1.1 400 Bad Request\r\n"), "got: {resp1}");

        let mut c2 = TcpStream::connect(addr).unwrap();
        c2.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        c2.write_all(b"POST /v1/eval HTTP/1.1\r\nHost: localhost\r\nTransfer-Encoding: gzip\r\n\r\n")
            .unwrap();
        let mut resp2 = String::new();
        c2.read_to_string(&mut resp2).unwrap();
        assert!(resp2.starts_with("HTTP/1.1 501 Not Implemented\r\n"), "got: {resp2}");

        srv.join().unwrap();
    }

    #[test]
    fn eval_supports_scene_animated_glb_diagnostic_views_and_time_pose() {
        let script = r#"
units("mm")
base = box(30, 20, 4, z0=0) | mat("steel", color=(0.5, 0.6, 0.7))
lid = box(30, 20, 3, z0=4) | pivot((0, -10, 4)) | mat("red", color=(0.8, 0.2, 0.2))
anim("open", lid, rot=[(0, (0, 0, 0)), (1.0, (90, 0, 0))], interp="smooth")
"#;
        // 1. Multi-part animated GLB via scene: true
        let glb_req = json!({ "code": script, "format": "glb", "scene": true });
        let glb_resp = handle_eval(glb_req.to_string().as_bytes());
        assert_eq!(glb_resp.status, 200);
        assert!(glb_resp.body.len() > 24 && &glb_resp.body[..4] == b"glTF");
        let jlen = u32::from_le_bytes([
            glb_resp.body[12],
            glb_resp.body[13],
            glb_resp.body[14],
            glb_resp.body[15],
        ]) as usize;
        let gltf: Value = serde_json::from_slice(&glb_resp.body[20..20 + jlen]).unwrap();
        assert_eq!(gltf["animations"].as_array().map(Vec::len), Some(1));

        // 2. Storyboard & diagnostic PNG views
        for view in ["anim", "wire", "section", "scale"] {
            let png_req = json!({ "code": script, "format": "png", "scene": true, "view": view, "size": 128 });
            let png_resp = handle_eval(png_req.to_string().as_bytes());
            assert_eq!(png_resp.status, 200, "view={view} failed");
            assert!(png_resp.body.starts_with(b"\x89PNG\r\n\x1a\n"), "view={view} not PNG");
        }

        // 3. Static posed export at time=0.5 strips animations and rejects conflict with view="anim"
        let posed_req = json!({ "code": script, "format": "glb", "scene": true, "time": 0.5, "clip": "open" });
        let posed_resp = handle_eval(posed_req.to_string().as_bytes());
        assert_eq!(posed_resp.status, 200);
        let pjlen = u32::from_le_bytes([
            posed_resp.body[12],
            posed_resp.body[13],
            posed_resp.body[14],
            posed_resp.body[15],
        ]) as usize;
        let pgltf: Value = serde_json::from_slice(&posed_resp.body[20..20 + pjlen]).unwrap();
        assert!(pgltf.get("animations").is_none());

        let bad_req = json!({ "code": script, "format": "png", "scene": true, "time": 0.5, "view": "anim" });
        assert_eq!(handle_eval(bad_req.to_string().as_bytes()).status, 400);
        let neg_time = json!({ "code": script, "format": "glb", "time": -1.0 });
        assert_eq!(handle_eval(neg_time.to_string().as_bytes()).status, 400);
        // Strict validation: clip without time routes to anim:<clip> on PNG, rejected otherwise;
        // time on json/text, scene+part conflict, and negative size all return HTTP 400.
        let clip_anim = json!({ "code": script, "format": "png", "scene": true, "view": "anim", "clip": "open", "size": 128 });
        assert_eq!(handle_eval(clip_anim.to_string().as_bytes()).status, 200);
        let clip_missing = json!({ "code": script, "format": "png", "scene": true, "view": "anim", "clip": "nonexistent", "size": 128 });
        assert_eq!(handle_eval(clip_missing.to_string().as_bytes()).status, 422);
        let clip_glb = json!({ "code": script, "format": "glb", "scene": true, "clip": "open" });
        assert_eq!(handle_eval(clip_glb.to_string().as_bytes()).status, 400);
        let time_json = json!({ "code": script, "format": "json", "time": 0.5 });
        assert_eq!(handle_eval(time_json.to_string().as_bytes()).status, 400);
        let scene_and_part = json!({ "code": script, "format": "glb", "scene": true, "part": "base" });
        assert_eq!(handle_eval(scene_and_part.to_string().as_bytes()).status, 400);
        let neg_size = json!({ "code": script, "format": "png", "scene": true, "size": -50 });
        assert_eq!(handle_eval(neg_size.to_string().as_bytes()).status, 400);
    }

    #[test]
    fn process_supports_diagnostic_views_and_clamps_size() {
        let glb = formion_core::export::export_mesh_bytes(&formion_core::primitives::make_box(2.0, 2.0, 2.0, 1), "glb").unwrap();
        let req = json!({
            "asset_base64": base64_encode(&glb),
            "input_format": "glb",
            "output_format": "png",
            "view": "wire",
            "size": 0,
        });
        let resp = handle_process(req.to_string().as_bytes());
        assert_eq!(resp.status, 200);
        assert!(resp.body.starts_with(b"\x89PNG\r\n\x1a\n"));
        // Verify width clamped to 128 in PNG IHDR chunk (bytes 16..20)
        let w = u32::from_be_bytes([resp.body[16], resp.body[17], resp.body[18], resp.body[19]]);
        assert_eq!(w, 128);
    }
}
