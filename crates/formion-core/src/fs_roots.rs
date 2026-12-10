//! Opt-in file-access roots shared by the MCP servers (`formion-mcp`, `formion-print --mcp`,
//! `formion-cad --mcp`): `--root DIR` (repeatable) or `FORMION_MCP_ROOT=DIR[:DIR]`.
//!
//! An empty root list means unrestricted (the default). With roots set, every path is
//! resolved through symlinks (including dangling links) and `..` before it is compared, so
//! neither existing nor newly-created files can escape a root.

use std::ffi::OsString;
use std::io::{self, BufRead};
use std::path::{Component, Path, PathBuf};

/// Environment variable naming the allowed roots, separated like `PATH`.
pub const ROOT_ENV: &str = "FORMION_MCP_ROOT";

/// Maximum newline-delimited JSON-RPC frame accepted by stdio MCP servers (16 MiB).
pub const MAX_MCP_FRAME_BYTES: usize = 16 * 1024 * 1024;

const MAX_SYMLINK_HOPS: usize = 40;

/// Result of reading one newline-delimited MCP JSON-RPC frame from stdio.
#[derive(Debug, PartialEq, Eq)]
pub enum McpFrame {
    Line(String),
    TooLong,
    Eof,
}

/// Read one newline-delimited JSON-RPC frame bounded by `max_bytes`.
/// Oversized frames are drained up to the next newline so subsequent requests stay aligned.
pub fn read_mcp_frame<R: BufRead>(reader: &mut R, max_bytes: usize) -> io::Result<McpFrame> {
    let mut raw: Vec<u8> = Vec::new();
    let mut too_long = false;
    loop {
        let avail = match reader.fill_buf() {
            Ok(b) => b,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        if avail.is_empty() {
            break;
        }
        let nl = avail.iter().position(|&b| b == b'\n');
        let take = nl.map_or(avail.len(), |p| p + 1);
        if !too_long {
            if raw.len().saturating_add(take) > max_bytes {
                too_long = true;
                raw = Vec::new();
            } else {
                raw.extend_from_slice(&avail[..take]);
            }
        }
        reader.consume(take);
        if nl.is_some() {
            return frame_from_bytes(raw, too_long);
        }
    }
    frame_from_bytes(raw, too_long)
}

fn frame_from_bytes(raw: Vec<u8>, too_long: bool) -> io::Result<McpFrame> {
    if too_long {
        return Ok(McpFrame::TooLong);
    }
    if raw.is_empty() {
        return Ok(McpFrame::Eof);
    }
    let line = String::from_utf8(raw)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid utf-8 in frame"))?;
    Ok(McpFrame::Line(line))
}

fn is_drive_relative(p: &Path) -> bool {
    !p.is_absolute() && matches!(p.components().next(), Some(Component::Prefix(_)))
}

#[cfg(windows)]
fn is_windows_nt_namespace(p: &Path) -> bool {
    let s = p.to_string_lossy();
    s.starts_with(r"\??\") || s.starts_with("/??/") || s.starts_with(r"\??/") || s.starts_with(r"/??\")
}

#[cfg(windows)]
fn is_unsafe_windows_component(comp: &std::ffi::OsStr) -> bool {
    let s = comp.to_string_lossy();
    s.ends_with('.') || s.ends_with(' ') || s.contains(':')
}

fn split_anchor_and_parts(p: &Path) -> (PathBuf, Vec<OsString>) {
    let mut anchor = PathBuf::new();
    let mut parts: Vec<OsString> = Vec::new();
    for comp in p.components() {
        match comp {
            Component::Prefix(pref) => anchor.push(pref.as_os_str()),
            Component::RootDir => anchor.push(comp.as_os_str()),
            Component::CurDir => {}
            Component::Normal(name) => parts.push(name.to_os_string()),
            Component::ParentDir => parts.push(OsString::from("..")),
        }
    }
    (anchor, parts)
}

/// Resolve symlinks (including dangling links and Windows junctions) component-by-component from
/// left to right so neither lexical normalization nor Win32 `GetFullPathNameW` can collapse `..`
/// past a symlink or a non-existent directory.
pub fn canonical_path(p: &Path) -> Result<PathBuf, String> {
    use std::collections::VecDeque;

    if p.as_os_str().is_empty() {
        return Err("path cannot be empty".into());
    }
    if is_drive_relative(p) {
        return Err(format!("drive-relative path '{}' is not allowed", p.display()));
    }
    #[cfg(windows)]
    if is_windows_nt_namespace(p) {
        return Err(format!("NT namespace path '{}' is not allowed", p.display()));
    }
    let abs = if p.is_absolute() {
        p.to_path_buf()
    } else {
        let cwd = std::env::current_dir()
            .map_err(|e| format!("cannot determine current directory: {e}"))?;
        cwd.join(p)
    };

    let (anchor, parts) = split_anchor_and_parts(&abs);
    if anchor.as_os_str().is_empty() {
        return Err(format!("cannot resolve path '{}'", p.display()));
    }
    let mut cur = std::fs::canonicalize(&anchor)
        .map_err(|e| format!("cannot resolve path root '{}': {e}", anchor.display()))?;
    let mut queue: VecDeque<OsString> = parts.into();
    let mut missing = false;
    let mut hops = 0usize;

    while let Some(comp) = queue.pop_front() {
        if comp == ".." {
            if missing {
                return Err(format!(
                    "path '{}' cannot contain '..' after a non-existent directory",
                    p.display()
                ));
            }
            if !cur.is_dir() {
                return Err(format!(
                    "path '{}' traverses '..' through non-directory '{}'",
                    p.display(),
                    cur.display()
                ));
            }
            cur.pop();
            continue;
        }
        #[cfg(windows)]
        if is_unsafe_windows_component(&comp) {
            return Err(format!(
                "path '{}' contains disallowed Windows path component '{}'",
                p.display(),
                comp.to_string_lossy()
            ));
        }
        if missing {
            cur.push(comp);
            continue;
        }
        let cand = cur.join(&comp);
        if let Ok(target) = std::fs::read_link(&cand) {
            hops += 1;
            if hops > MAX_SYMLINK_HOPS {
                return Err(format!(
                    "path '{}' exceeds symlink resolution limit",
                    p.display()
                ));
            }
            if is_drive_relative(&target) {
                return Err(format!(
                    "symlink '{}' points to disallowed drive-relative path '{}'",
                    cand.display(),
                    target.display()
                ));
            }
            #[cfg(windows)]
            if is_windows_nt_namespace(&target) {
                return Err(format!(
                    "symlink '{}' points to disallowed NT namespace path '{}'",
                    cand.display(),
                    target.display()
                ));
            }
            let (t_anchor, t_parts) = split_anchor_and_parts(&target);
            if target.is_absolute() {
                cur = std::fs::canonicalize(&t_anchor).map_err(|e| {
                    format!(
                        "cannot resolve symlink target root '{}': {e}",
                        t_anchor.display()
                    )
                })?;
            } else if target.has_root() {
                // Windows rooted target without drive (`\foo`) stays on `cur`'s actual canonical drive.
                let mut base = PathBuf::new();
                if let Some(Component::Prefix(pref)) = cur.components().next() {
                    base.push(pref.as_os_str());
                }
                base.push(&t_anchor);
                cur = std::fs::canonicalize(&base).map_err(|e| {
                    format!("cannot resolve symlink target root '{}': {e}", base.display())
                })?;
            }
            for seg in t_parts.into_iter().rev() {
                queue.push_front(seg);
            }
            continue;
        }
        if let Ok(real) = std::fs::canonicalize(&cand) {
            cur = real;
            continue;
        }
        match std::fs::symlink_metadata(&cand) {
            Ok(meta) => {
                if meta.file_type().is_symlink() {
                    return Err(format!("cannot read symlink '{}'", cand.display()));
                }
                return Err(format!("cannot canonicalize path '{}'", cand.display()));
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                cur = cand;
                missing = true;
            }
            Err(e) => {
                return Err(format!("cannot inspect path '{}': {e}", cand.display()));
            }
        }
    }

    Ok(cur)
}

/// Compare whether `path` lies inside `root` by path components.
/// On Windows, normalizes `\\?\` verbatim prefixes and compares components case-insensitively.
pub fn path_is_inside_root(path: &Path, root: &Path) -> bool {
    #[cfg(not(windows))]
    {
        path.starts_with(root)
    }
    #[cfg(windows)]
    {
        let p_comps = windows_norm_components(path);
        let r_comps = windows_norm_components(root);
        !r_comps.is_empty()
            && r_comps.len() <= p_comps.len()
            && r_comps.iter().zip(p_comps.iter()).all(|(r, p)| r == p)
    }
}

#[cfg(windows)]
fn windows_norm_components(path: &Path) -> Vec<String> {
    use std::path::Prefix;
    let mut out = Vec::new();
    for comp in path.components() {
        match comp {
            Component::Prefix(pref) => {
                let norm = match pref.kind() {
                    Prefix::Disk(d) | Prefix::VerbatimDisk(d) => {
                        format!("disk:{}", (d as char).to_ascii_lowercase())
                    }
                    Prefix::UNC(server, share) | Prefix::VerbatimUNC(server, share) => {
                        format!(
                            "unc:{}:{}",
                            server.to_string_lossy().to_lowercase(),
                            share.to_string_lossy().to_lowercase()
                        )
                    }
                    Prefix::Verbatim(rest) => format!("verbatim:{}", rest.to_string_lossy().to_lowercase()),
                    Prefix::DeviceNS(dev) => format!("dev:{}", dev.to_string_lossy().to_lowercase()),
                };
                out.push(norm);
            }
            Component::RootDir => out.push("/".into()),
            Component::CurDir => {}
            Component::ParentDir => out.push("..".into()),
            Component::Normal(s) => out.push(s.to_string_lossy().to_lowercase()),
        }
    }
    out
}

/// Collapse `.` and `..` that remain in the not-yet-existing tail of a path.
pub fn normalize_lexically(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in p.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Collect roots from `--root DIR` / `--root=DIR` arguments (other arguments are skipped)
/// plus the `FORMION_MCP_ROOT` value, resolved to canonical folders.
///
/// This fails closed: a bare `--root`, a blank value, a blank piece of a non-empty
/// `FORMION_MCP_ROOT` (`":"`, `"dir:"`, `"a::b"`) or a value that is not an existing folder is
/// an error, never a dropped root. Dropping one used to start the server with no limit at all,
/// or with a limit that looked set but allowed nothing. No `--root` and an unset or empty
/// `FORMION_MCP_ROOT` give an empty list: unrestricted, as before.
pub fn parse_roots_from<I, S>(args: I, env_root: Option<String>) -> Result<Vec<PathBuf>, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut raw: Vec<String> = Vec::new();
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        let s = arg.as_ref();
        if s == "--root" {
            match iter.next() {
                Some(val) => raw.push(val.as_ref().to_string()),
                None => return Err("--root needs a folder".into()),
            }
        } else if let Some(rest) = s.strip_prefix("--root=") {
            raw.push(rest.to_string());
        }
    }
    if let Some(env) = env_root.filter(|e| !e.is_empty()) {
        raw.extend(std::env::split_paths(&env).map(|p| p.to_string_lossy().into_owned()));
    }
    raw.iter()
        .map(|s| {
            let dir = s.trim();
            if dir.is_empty() || !Path::new(dir).is_dir() {
                return Err(format!("--root '{dir}' is not a folder"));
            }
            canonical_path(Path::new(dir)).map_err(|e| format!("--root '{dir}' cannot be resolved: {e}"))
        })
        .collect()
}

/// Parse the arguments that follow `--mcp` for `formion-print` / `formion-cad`: only
/// `--root DIR` and `--root=DIR` are accepted, so a typo such as `--roots` fails loudly
/// instead of starting an unrestricted server.
pub fn parse_mcp_root_args<S: AsRef<str>>(
    args: &[S],
    env_root: Option<String>,
) -> Result<Vec<PathBuf>, String> {
    let mut i = 0;
    while i < args.len() {
        let s = args[i].as_ref();
        if s == "--root" {
            match args.get(i + 1).map(AsRef::as_ref) {
                Some(v) if !v.trim().is_empty() => i += 2,
                _ => return Err("--root needs a folder".into()),
            }
        } else if let Some(rest) = s.strip_prefix("--root=") {
            if rest.trim().is_empty() {
                return Err("--root needs a folder".into());
            }
            i += 1;
        } else {
            return Err(format!("--mcp only accepts --root DIR (got '{s}')"));
        }
    }
    parse_roots_from(args.iter().map(AsRef::as_ref), env_root)
}

/// Refuse `p` when roots are set and it does not resolve inside one of them.
/// `what` names the path in the error (for example "output path" or "input path").
/// Any resolution failure collapses to the same uniform outside-root error so callers
/// cannot probe host filesystem existence/types outside `--root`.
pub fn check_inside_roots(roots: &[PathBuf], p: &str, what: &str) -> Result<(), String> {
    if roots.is_empty() {
        return Ok(());
    }
    if let Ok(real) = canonical_path(Path::new(p)) {
        if roots.iter().any(|root| path_is_inside_root(&real, root)) {
            return Ok(());
        }
    }
    let list: Vec<String> = roots.iter().map(|r| r.display().to_string()).collect();
    Err(format!(
        "{what} '{p}' is outside the allowed --root folder(s): {}",
        list.join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_root_args_reject_unknown_flags() {
        let dir = std::env::temp_dir();
        let dir_str = dir.to_str().unwrap();
        let dir2 = dir.parent().unwrap_or(dir.as_path());
        let dir2_str = dir2.to_str().unwrap();
        let root_eq = format!("--root={dir_str}");

        assert!(parse_mcp_root_args::<&str>(&[], None).unwrap().is_empty());
        assert_eq!(
            parse_mcp_root_args(&["--root", dir_str], None)
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            parse_mcp_root_args(&[root_eq.as_str(), "--root", dir2_str], None)
                .unwrap()
                .len(),
            2
        );
        assert!(parse_mcp_root_args(&["--roots", dir_str], None).is_err());
        assert!(parse_mcp_root_args(&["--root"], None).is_err());
        assert!(parse_mcp_root_args(&["--root="], None).is_err());
        assert_eq!(
            parse_mcp_root_args::<&str>(&[], Some(dir_str.into()))
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn roots_fail_closed() {
        let dir = std::env::temp_dir();
        let dir = dir.to_str().unwrap();
        let sep = if cfg!(windows) { ";" } else { ":" };
        let missing = std::env::temp_dir().join("formion-no-such-root-folder");
        let missing = missing.to_str().unwrap();

        // Unset or empty: unrestricted, as before.
        assert!(parse_roots_from::<_, &str>([], None).unwrap().is_empty());
        assert!(parse_roots_from::<_, &str>([], Some(String::new())).unwrap().is_empty());
        assert_eq!(parse_roots_from(["--root", dir], None).unwrap().len(), 1);
        assert_eq!(parse_roots_from::<_, &str>([], Some(dir.into())).unwrap().len(), 1);

        // Every way of naming no folder is an error, never a dropped root.
        for (args, env) in [
            (vec!["--root"], None),
            (vec!["--root", ""], None),
            (vec!["--root", " "], None),
            (vec!["--root="], None),
            (vec!["--root", missing], None),
            (vec!["--root", dir, "--root="], None),
            (vec![], Some(sep.to_string())),
            (vec![], Some(format!("{dir}{sep}"))),
            (vec![], Some(format!("{dir}{sep}{sep}{dir}"))),
            (vec![], Some(missing.to_string())),
        ] {
            assert!(
                parse_roots_from(args.iter(), env.clone()).is_err(),
                "{args:?} env={env:?} must be refused"
            );
            // formion-print and formion-cad read the same environment variable.
            if args.is_empty() {
                assert!(parse_mcp_root_args::<&str>(&[], env.clone()).is_err(), "--mcp env={env:?}");
            }
        }
        assert!(parse_mcp_root_args(&["--root", missing], None).is_err());
    }

    #[test]
    fn dotdot_after_missing_dir_and_drive_relative_are_refused() {
        let base = std::env::temp_dir().join(format!(
            "formion_fs_roots_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("root");
        let existing_sub = root.join("existing");
        std::fs::create_dir_all(&existing_sub).unwrap();
        let roots = parse_roots_from(["--root", root.to_str().unwrap()], None).unwrap();

        // Legitimate `..` through an existing directory resolves inside root.
        let ok_existing = existing_sub.join("..").join("ok.glb");
        assert!(check_inside_roots(&roots, ok_existing.to_str().unwrap(), "output path").is_ok());

        // `..` after a missing directory is refused (prevents symlink skip after create_dir_all).
        let sneak = root.join("nonexistent_dir").join("..").join("escape_link").join("pwn.glb");
        let canon_err = canonical_path(&sneak).unwrap_err();
        assert!(canon_err.contains("'..' after a non-existent directory"), "{canon_err}");
        let root_err = check_inside_roots(&roots, sneak.to_str().unwrap(), "output path").unwrap_err();
        assert!(root_err.contains("outside the allowed --root"), "{root_err}");

        #[cfg(unix)]
        {
            let outside = base.join("outside");
            std::fs::create_dir_all(&outside).unwrap();
            std::os::unix::fs::symlink(&outside, root.join("a")).unwrap();
            // Dangling symlink whose target uses `..` after another symlink must resolve `a` first.
            std::os::unix::fs::symlink("a/../new_outside.stl", root.join("b")).unwrap();
            let via_b = root.join("b");
            assert!(check_inside_roots(&roots, via_b.to_str().unwrap(), "output path").is_err());
        }

        #[cfg(windows)]
        {
            assert!(canonical_path(Path::new("C:relative.glb")).is_err());
            assert!(canonical_path(Path::new(r"\??\D:\outside\pwn.glb")).is_err());
            let trailing_dot = root.join("link.").join("pwn.glb");
            assert!(canonical_path(&trailing_dot).is_err());
            let trailing_space = root.join("filelink ");
            assert!(canonical_path(&trailing_space).is_err());
            let ads = root.join("file.glb:stream");
            assert!(canonical_path(&ads).is_err());
            assert!(path_is_inside_root(
                Path::new(r"\\?\C:\Sandbox\Sub\out.glb"),
                Path::new(r"c:\sandbox")
            ));
            assert!(!path_is_inside_root(
                Path::new(r"\\?\C:\SandboxEvil\out.glb"),
                Path::new(r"C:\Sandbox")
            ));
        }

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn shared_mcp_frame_reader_bounds_and_recovers() {
        let mut input = vec![b'x'; 80];
        input.push(b'\n');
        input.extend_from_slice(b"{\"id\":1}\n");
        let mut cursor = std::io::BufReader::with_capacity(7, std::io::Cursor::new(input));
        assert_eq!(read_mcp_frame(&mut cursor, 32).unwrap(), McpFrame::TooLong);
        assert_eq!(
            read_mcp_frame(&mut cursor, 32).unwrap(),
            McpFrame::Line("{\"id\":1}\n".into())
        );
        assert_eq!(read_mcp_frame(&mut cursor, 32).unwrap(), McpFrame::Eof);
    }
}
