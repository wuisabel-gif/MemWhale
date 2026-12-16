use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct ScopeContext {
    pub workspace: Option<PathBuf>,
    pub workspace_source: Option<&'static str>,
    pub workspace_error: Option<String>,
    pub requires_explicit_project_path: bool,
}

impl ScopeContext {
    pub fn no_roots() -> Self {
        Self {
            workspace: None,
            workspace_source: None,
            workspace_error: None,
            requires_explicit_project_path: false,
        }
    }

    pub fn pending() -> Self {
        Self {
            workspace: None,
            workspace_source: None,
            workspace_error: Some("roots/list request is pending".to_string()),
            requires_explicit_project_path: false,
        }
    }

    pub fn roots_error(reason: impl Into<String>) -> Self {
        Self {
            workspace: None,
            workspace_source: None,
            workspace_error: Some(reason.into()),
            requires_explicit_project_path: false,
        }
    }

    pub fn resolved(path: PathBuf) -> Self {
        Self {
            workspace: Some(path),
            workspace_source: Some("roots"),
            workspace_error: None,
            requires_explicit_project_path: false,
        }
    }

    pub fn http_required() -> Self {
        Self {
            workspace: None,
            workspace_source: None,
            workspace_error: Some("HTTP MCP requires an explicit project_path".to_string()),
            requires_explicit_project_path: true,
        }
    }
}

pub fn normalize_absolute_path(path: &Path) -> Result<PathBuf, String> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        let cwd = std::env::current_dir()
            .map_err(|e| format!("could not resolve current directory: {e}"))?;
        cwd.join(path)
    };
    resolve_existing_ancestor(&absolute)
}

fn normalize_components(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

pub fn path_is_within(root: &Path, candidate: &Path) -> bool {
    let Ok(root) = normalize_absolute_path(root) else {
        return false;
    };
    path_is_within_normalized(&root, candidate)
}

/// Like [`path_is_within`], but the caller has already normalized `root`.
pub fn path_is_within_normalized(root: &Path, candidate: &Path) -> bool {
    if !candidate.is_absolute() {
        return false;
    }
    let Ok(candidate) = normalize_absolute_path(candidate) else {
        return false;
    };
    candidate.starts_with(root)
}

fn resolve_existing_ancestor(path: &Path) -> Result<PathBuf, String> {
    match std::fs::canonicalize(path) {
        Ok(canonical) => return Ok(canonical),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(format!(
                "could not resolve path {}: {error}",
                path.display()
            ));
        }
    }

    let mut existing = path;
    let mut suffix = Vec::new();
    loop {
        match std::fs::canonicalize(existing) {
            Ok(mut canonical) => {
                for component in suffix.iter().rev() {
                    canonical.push(component);
                }
                return Ok(normalize_components(&canonical));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                match std::fs::symlink_metadata(existing) {
                    Ok(_) => {
                        return Err(format!(
                            "could not resolve existing path component {}: {error}",
                            existing.display()
                        ));
                    }
                    Err(metadata_error)
                        if metadata_error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(metadata_error) => {
                        return Err(format!(
                            "could not inspect path component {}: {metadata_error}",
                            existing.display()
                        ));
                    }
                }
                let Some(name) = existing.file_name() else {
                    return Err(format!(
                        "could not resolve absolute path: {}",
                        path.display()
                    ));
                };
                suffix.push(name.to_os_string());
                let Some(parent) = existing.parent() else {
                    return Err(format!(
                        "could not resolve absolute path: {}",
                        path.display()
                    ));
                };
                if parent == existing {
                    return Err(format!(
                        "could not resolve absolute path: {}",
                        path.display()
                    ));
                }
                existing = parent;
            }
            Err(error) => {
                return Err(format!(
                    "could not resolve path component {}: {error}",
                    existing.display()
                ));
            }
        }
    }
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn percent_decode(value: &str) -> Result<String, String> {
    let bytes = value.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err("malformed percent escape".to_string());
            }
            let high =
                hex_value(bytes[i + 1]).ok_or_else(|| "malformed percent escape".to_string())?;
            let low =
                hex_value(bytes[i + 2]).ok_or_else(|| "malformed percent escape".to_string())?;
            out.push((high << 4) | low);
            i += 3;
        } else {
            let ch = value.as_bytes()[i];
            out.push(ch);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| "URI path is not valid UTF-8".to_string())
}

pub fn parse_file_root(uri: &str) -> Result<PathBuf, String> {
    let Some(rest) = uri.strip_prefix("file://") else {
        return Err("root URI must use the file:// scheme".to_string());
    };
    let rest = if let Some(path) = rest.strip_prefix("localhost/") {
        format!("/{path}")
    } else if rest.starts_with('/') {
        rest.to_string()
    } else {
        return Err("root URI must not contain a remote authority".to_string());
    };
    if rest.contains('?') || rest.contains('#') {
        return Err("root URI must not contain a query or fragment".to_string());
    }
    if rest.is_empty() || !rest.starts_with('/') {
        return Err("root URI must contain an absolute path".to_string());
    }
    let decoded = percent_decode(&rest)?;
    #[cfg(windows)]
    let decoded = if decoded.len() >= 3
        && decoded.starts_with('/')
        && decoded.as_bytes().get(2) == Some(&b':')
    {
        decoded[1..].to_string()
    } else {
        decoded
    };
    let path = PathBuf::from(decoded);
    if !path.is_absolute() {
        return Err("root URI path must be absolute".to_string());
    }
    let canonical = normalize_absolute_path(&path)
        .map_err(|e| format!("could not normalize root path: {e}"))?;
    if !canonical.is_dir() {
        return Err(format!(
            "root directory does not exist: {}",
            canonical.display()
        ));
    }
    Ok(canonical)
}

pub fn resolve_roots_result(result: &Value) -> ScopeContext {
    let Some(roots) = result.get("roots").and_then(Value::as_array) else {
        return ScopeContext::roots_error("roots/list returned no roots array");
    };
    match roots.len() {
        0 => ScopeContext::roots_error("client returned zero roots"),
        1 => {
            let root = &roots[0];
            let Some(uri) = root.get("uri").and_then(Value::as_str) else {
                return ScopeContext::roots_error("root is missing a uri");
            };
            match parse_file_root(uri) {
                Ok(path) => ScopeContext::resolved(path),
                Err(reason) => ScopeContext::roots_error(format!("invalid root: {reason}")),
            }
        }
        _ => ScopeContext::roots_error(format!(
            "multiple roots are ambiguous ({} roots); provide project_path",
            roots.len()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);

    fn test_directory(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "{name}-{}-{}",
            std::process::id(),
            NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ))
    }

    fn file_uri_path(path: &Path) -> String {
        let path = path.to_string_lossy().replace('\\', "/");
        if path.starts_with('/') {
            path
        } else {
            format!("/{path}")
        }
    }

    fn file_uri(path: &Path) -> String {
        format!("file://{}", file_uri_path(path))
    }

    #[test]
    fn roots_states_are_explicit() {
        assert!(ScopeContext::no_roots().workspace_error.is_none());
        assert!(ScopeContext::pending()
            .workspace_error
            .unwrap()
            .contains("pending"));
        assert!(resolve_roots_result(&json!({"roots": []}))
            .workspace_error
            .is_some());
        assert!(resolve_roots_result(&json!({"roots": [
            {"uri":"https://example.test/work"},
            {"uri":"file:///tmp"}
        ]}))
        .workspace_error
        .unwrap()
        .contains("multiple"));
        for malformed in [
            json!({}),
            json!({"roots": null}),
            json!({"roots": {}}),
            json!({"roots": [{"uri": 123}]}),
        ] {
            assert!(
                resolve_roots_result(&malformed).workspace_error.is_some(),
                "{malformed}"
            );
        }
    }

    #[test]
    fn component_path_matching_is_directory_boundary_aware() {
        let root = test_directory("mw-path-scope-root");
        std::fs::create_dir_all(&root).unwrap();
        let root = normalize_absolute_path(&root).unwrap();
        assert!(path_is_within(&root, &root));
        assert!(path_is_within(&root, &root.join("src")));
        assert!(path_is_within_normalized(&root, &root.join("src")));
        assert!(!path_is_within(
            &root,
            &root.with_file_name(format!(
                "{}-backup",
                root.file_name().unwrap().to_string_lossy()
            ))
        ));
        assert!(!path_is_within(
            &root,
            &root.parent().unwrap().join("other")
        ));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn roots_reject_invalid_schemes_relative_paths_and_malformed_uris() {
        assert!(parse_file_root("https://example.test/work").is_err());
        assert!(parse_file_root("file://relative/work").is_err());
        assert!(parse_file_root("file:///tmp/bad%").is_err());
        assert!(parse_file_root("file:///tmp/work?x=1").is_err());
        assert!(parse_file_root("file:///tmp/%é").is_err());
    }

    #[test]
    fn relative_database_candidate_is_rejected() {
        assert!(!path_is_within(
            Path::new("/work/app"),
            Path::new("relative/candidate")
        ));
    }

    #[test]
    fn one_valid_directory_root_resolves_and_zero_roots_do_not() {
        let dir = test_directory("mw-one-valid-root");
        std::fs::create_dir_all(&dir).unwrap();
        let uri = file_uri(&dir);
        let resolved = resolve_roots_result(&json!({"roots":[{"uri":uri}]}));
        let normalized = normalize_absolute_path(&dir).unwrap();
        assert_eq!(resolved.workspace.as_deref(), Some(normalized.as_path()));
        assert_eq!(resolved.workspace_source, Some("roots"));
        assert!(resolve_roots_result(&json!({"roots":[]}))
            .workspace
            .is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn percent_encoded_file_root_is_decoded() {
        let dir = test_directory("mw-percent-root");
        std::fs::create_dir_all(&dir).unwrap();
        let uri = file_uri(&dir).replace(' ', "%20");
        let resolved = resolve_roots_result(&json!({"roots":[{"uri":uri}]}));
        let normalized = normalize_absolute_path(&dir).unwrap();
        assert_eq!(resolved.workspace.as_deref(), Some(normalized.as_path()));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn percent_encoded_utf8_resolves_successfully() {
        let dir = test_directory("mw-percent-utf8-é");
        std::fs::create_dir_all(&dir).unwrap();
        let uri = file_uri(&dir).replace('é', "%C3%A9");
        assert!(resolve_roots_result(&json!({"roots":[{"uri":uri}]}))
            .workspace
            .is_some());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn percent_encoded_uri_characters_remain_path_characters() {
        let dir = test_directory("mw-percent-char-+");
        std::fs::create_dir_all(&dir).unwrap();
        let uri = file_uri(&dir).replace('+', "%2B");
        assert!(resolve_roots_result(&json!({"roots":[{"uri":uri}]}))
            .workspace
            .is_some());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn localhost_is_accepted_and_remote_authority_is_rejected() {
        let dir = test_directory("mw-localhost-root");
        std::fs::create_dir_all(&dir).unwrap();
        let uri = format!("file://localhost{}", file_uri_path(&dir));
        assert!(parse_file_root(&uri).is_ok());
        assert!(parse_file_root("file://remote-host/tmp").is_err());
        for malformed in [
            "file://localhost.evil/tmp",
            "file://localhost:8080/tmp",
            "file://localhostevil/tmp",
        ] {
            assert!(parse_file_root(malformed).is_err(), "{malformed}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[test]
    fn existing_and_nonexistent_candidates_below_outside_symlink_are_rejected() {
        let base = test_directory("mw-symlink-scope");
        let outside = base.join("outside");
        let project = base.join("project");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::create_dir_all(outside.join("existing-project")).unwrap();
        std::fs::create_dir_all(&project).unwrap();
        std::os::unix::fs::symlink(&outside, project.join("link")).unwrap();

        assert!(!path_is_within(
            &project,
            &project.join("link").join("existing-project")
        ));
        assert!(!path_is_within(
            &project,
            &project.join("link").join("new-project")
        ));
        let _ = std::fs::remove_dir_all(base);
    }

    #[cfg(unix)]
    #[test]
    fn parent_components_are_resolved_after_symlinks() {
        let base = test_directory("mw-dotdot-scope");
        let outside = base.join("outside");
        let root = base.join("root");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::create_dir_all(&root).unwrap();
        std::os::unix::fs::symlink(&outside, root.join("external")).unwrap();

        assert!(!path_is_within(
            &root,
            &root.join("external").join("..").join("candidate")
        ));
        let _ = std::fs::remove_dir_all(base);
    }

    #[cfg(unix)]
    #[test]
    fn unresolved_existing_symlink_fails_closed() {
        let base = test_directory("mw-dangling-scope");
        let root = base.join("root");
        std::fs::create_dir_all(&root).unwrap();
        std::os::unix::fs::symlink(base.join("missing-target"), root.join("dangling")).unwrap();

        assert!(!path_is_within(
            &root,
            &root.join("dangling").join("candidate")
        ));
        let _ = std::fs::remove_dir_all(base);
    }

    #[cfg(unix)]
    #[test]
    fn symlink_loop_fails_closed() {
        let base = test_directory("mw-loop-scope");
        let root = base.join("root");
        std::fs::create_dir_all(&root).unwrap();
        std::os::unix::fs::symlink(root.join("loop"), root.join("loop")).unwrap();

        assert!(!path_is_within(&root, &root.join("loop").join("candidate")));
        let _ = std::fs::remove_dir_all(base);
    }
}
