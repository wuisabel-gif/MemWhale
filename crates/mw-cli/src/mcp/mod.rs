//! Shared MCP protocol dispatch for `mw-mcp` (stdio) and `mw-serve` (`POST /mcp`).
//!
//! HTTP is one JSON-RPC object per POST (not an SSE session). Clients that
//! speak `2026-07-28` send `_meta` on each request. Clients that still
//! handshake (Rho `streamable_http`) send `initialize`, then `tools/list`
//! without `_meta`; HTTP accepts that path without keeping session state.

mod project;
mod prompts;
pub mod scope;
mod tools;

pub use tools::{review_search, SearchReview};

use serde_json::{json, Value};
use std::io::{BufRead, Write};
use tools::{call_tool, call_tool_scoped, is_known_tool, tool_defs, Caller, TOOL_NAMES};

const CURRENT_PROTOCOL_VERSION: &str = "2026-07-28";
const LEGACY_PROTOCOL_VERSIONS: [&str; 2] = ["2025-11-25", "2024-11-05"];
const CACHE_TTL_MS: u64 = 3_600_000;

#[derive(Debug)]
struct RpcError {
    code: i64,
    message: String,
    data: Option<Value>,
}

impl RpcError {
    fn new(code: i64, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            data: None,
        }
    }
}

/// Use the actual MCP text renderer. New tools must opt in after review.
pub fn preview(name: &str, args: &Value) -> Result<String, String> {
    if !matches!(
        name,
        "recent_errors" | "search_memory" | "get_context" | "similar_failures" | "stats"
    ) {
        return Err("preview supports only get_context, search_memory, recent_errors, similar_failures and stats".into());
    }
    if !args.is_object() {
        return Err("tool arguments must be a JSON object".into());
    }
    if (name == "get_context" && args.get("handoff").and_then(Value::as_bool) == Some(true))
        || (name == "similar_failures" && args.get("project").is_some())
    {
        return call_tool(name, args, Caller::default());
    }
    let dir = crate::data_dir()?;
    if !dir.exists() {
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        crate::restrict_path_permissions(&dir, true)?;
    }
    // A preview is run by a person in their project, so the playbook view can
    // use the directory they are in.
    let here = std::env::current_dir()
        .ok()
        .and_then(|path| path.to_str().map(ToOwned::to_owned));
    // A local preview has no advertised Roots. Preserve the legacy defaults
    // for reports and explicit playbook directories.
    let workspace =
        if matches!(name, "recent_errors" | "similar_failures") || args.get("view").is_some() {
            None
        } else {
            std::env::current_dir().ok()
        };
    call_tool_scoped(
        name,
        args,
        Caller {
            name: None,
            dir: here.as_deref(),
            preview: true,
        },
        &workspace
            .map(scope::ScopeContext::resolved)
            .unwrap_or_else(scope::ScopeContext::no_roots),
    )
}

pub fn tool_names() -> Vec<String> {
    TOOL_NAMES.iter().map(|name| (*name).to_string()).collect()
}

/// JSON-RPC reply for one HTTP POST. `status` is an HTTP status line such as
/// `200 OK`. An empty `body` is a notification (`202`).
pub struct HttpMcpReply {
    pub status: &'static str,
    pub body: String,
}

/// One JSON-RPC object per POST. Modern `_meta` and a stateless initialize
/// handshake are both accepted.
pub fn handle_http_rpc(body: &str) -> HttpMcpReply {
    let msg: Value = match serde_json::from_str(body.trim()) {
        Ok(v) => v,
        Err(_) => {
            return HttpMcpReply {
                status: "400 Bad Request",
                body: error_response(Value::Null, RpcError::new(-32700, "Parse error")).to_string(),
            };
        }
    };
    if msg.is_array() {
        return HttpMcpReply {
            status: "400 Bad Request",
            body: error_response(
                Value::Null,
                RpcError::new(-32600, "JSON-RPC batches are not supported"),
            )
            .to_string(),
        };
    }
    match rpc_reply(&msg, dispatch_http) {
        None => HttpMcpReply {
            status: "202 Accepted",
            body: String::new(),
        },
        Some(reply) => HttpMcpReply {
            status: "200 OK",
            body: reply.to_string(),
        },
    }
}

struct StdioSession {
    initialized: bool,
    client_name: Option<String>,
    dir: Option<String>,
    roots_advertised: bool,
    roots_list_changed: bool,
    roots_request_id: Option<Value>,
    roots_refresh_requested: bool,
    next_roots_request_id: u64,
    scope: scope::ScopeContext,
}

pub fn serve_stdio<R: BufRead, W: Write>(input: R, mut output: W) {
    // Client name from the `initialize` handshake (e.g. "Claude Code"), used to
    // attribute agent-written memories. One process serves one client, so a
    // single mutable slot is enough.
    let mut session = StdioSession {
        initialized: false,
        client_name: None,
        dir: std::env::current_dir()
            .ok()
            .and_then(|path| path.to_str().map(ToOwned::to_owned)),
        roots_advertised: false,
        roots_list_changed: false,
        roots_request_id: None,
        roots_refresh_requested: false,
        next_roots_request_id: 1,
        scope: scope::ScopeContext::no_roots(),
    };
    for line in input.lines() {
        let Ok(line) = line else { break };
        // Windows PowerShell 5.1 prefixes piped stdin with a UTF-8 BOM (twice,
        // when $OutputEncoding carries a preamble); a BOM is never valid JSON,
        // so dropping leading ones is harmless on every line.
        let line = line.trim_start_matches('\u{feff}');
        if line.trim().is_empty() {
            continue;
        }
        let msg: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(_) => {
                write_error(
                    &mut output,
                    Value::Null,
                    RpcError::new(-32700, "Parse error"),
                );
                continue;
            }
        };
        if msg.get("method").is_none() && msg.get("id").is_some() {
            if session.roots_request_id.as_ref() == msg.get("id") {
                if let Some(result) = msg.get("result") {
                    session.scope = scope::resolve_roots_result(result);
                } else if let Some(error) = msg.get("error") {
                    let message = error
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or("client returned an MCP roots/list error");
                    session.scope = scope::ScopeContext::roots_error(format!(
                        "roots/list request failed: {message}"
                    ));
                } else {
                    session.scope = scope::ScopeContext::roots_error(
                        "roots/list returned neither a result nor an error",
                    );
                }
                session.roots_request_id = None;
                if session.roots_refresh_requested {
                    session.roots_refresh_requested = false;
                    session.scope = scope::ScopeContext::pending();
                    let request_id = session.next_roots_request_id;
                    session.next_roots_request_id = session.next_roots_request_id.saturating_add(1);
                    let id = Value::from(request_id);
                    session.roots_request_id = Some(id.clone());
                    let request = json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "method": "roots/list",
                        "params": {}
                    });
                    let _ = writeln!(output, "{request}");
                    let _ = output.flush();
                }
            }
            continue;
        }
        let method = msg.get("method").and_then(Value::as_str);
        let is_initialize = method == Some("initialize");
        if method == Some("notifications/initialized")
            && session.roots_advertised
            && session.roots_request_id.is_none()
        {
            session.scope = scope::ScopeContext::pending();
            let request_id = session.next_roots_request_id;
            session.next_roots_request_id = session.next_roots_request_id.saturating_add(1);
            let id = Value::from(request_id);
            session.roots_request_id = Some(id.clone());
            let request = json!({
                "jsonrpc": "2.0",
                "id": id,
                "method": "roots/list",
                "params": {}
            });
            let _ = writeln!(output, "{request}");
            let _ = output.flush();
        }
        if method == Some("notifications/roots/list_changed")
            && session.roots_advertised
            && session.roots_list_changed
        {
            if session.roots_request_id.is_some() {
                session.roots_refresh_requested = true;
                session.scope = scope::ScopeContext::pending();
            } else {
                session.scope = scope::ScopeContext::pending();
                let request_id = session.next_roots_request_id;
                session.next_roots_request_id = session.next_roots_request_id.saturating_add(1);
                let id = Value::from(request_id);
                session.roots_request_id = Some(id.clone());
                let request = json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "method": "roots/list",
                    "params": {}
                });
                let _ = writeln!(output, "{request}");
                let _ = output.flush();
            }
            continue;
        }
        if let Some(reply) = rpc_reply(&msg, |method, params| {
            dispatch_stdio(method, params, &mut session)
        }) {
            let _ = writeln!(output, "{reply}");
            let _ = output.flush();
            if is_initialize {
                let roots = msg
                    .pointer("/params/capabilities/roots")
                    .and_then(Value::as_object);
                let advertised = roots.is_some();
                if advertised {
                    session.roots_advertised = true;
                    session.roots_list_changed = roots
                        .and_then(|roots| roots.get("listChanged"))
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    session.scope = scope::ScopeContext::pending();
                }
            }
        }
    }
}

fn rpc_reply(
    msg: &Value,
    dispatch: impl FnOnce(&str, &Value) -> Result<Value, RpcError>,
) -> Option<Value> {
    let Some(method) = msg.get("method").and_then(Value::as_str) else {
        let id = msg.get("id").cloned().unwrap_or(Value::Null);
        return Some(error_response(
            id,
            RpcError::new(-32600, "Invalid JSON-RPC request"),
        ));
    };
    if msg.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        let id = msg.get("id").cloned().unwrap_or(Value::Null);
        return Some(error_response(
            id,
            RpcError::new(-32600, "Invalid JSON-RPC request"),
        ));
    }
    let params = msg.get("params").cloned().unwrap_or(json!({}));
    // Notifications (no `id`) get no reply.
    let id = msg.get("id").cloned()?;
    Some(match dispatch(method, &params) {
        Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
        Err(error) => error_response(id, error),
    })
}

fn dispatch_http(method: &str, params: &Value) -> Result<Value, RpcError> {
    let params_object = require_params_object(params)?;
    if method == "initialize" {
        // HTTP is one POST at a time: the name cannot follow to later calls.
        let (result, _) = initialize_handshake(params_object)?;
        return Ok(result);
    }
    let scope_context = scope::ScopeContext::http_required();
    match classify_protocol(params)? {
        ProtocolClass::Modern { client_name } => handle(
            method,
            params,
            Caller {
                name: client_name,
                dir: None,
                preview: false,
            },
            true,
            &scope_context,
        ),
        ProtocolClass::Legacy => handle(method, params, Caller::default(), false, &scope_context),
    }
}

fn dispatch_stdio(
    method: &str,
    params: &Value,
    session: &mut StdioSession,
) -> Result<Value, RpcError> {
    let params_object = require_params_object(params)?;
    if method == "initialize" {
        let (result, client_name) = initialize_handshake(params_object)?;
        session.client_name = client_name;
        session.initialized = true;
        return Ok(result);
    }

    match classify_protocol(params)? {
        ProtocolClass::Modern { client_name } => handle(
            method,
            params,
            Caller {
                name: client_name,
                dir: session.dir.as_deref(),
                preview: false,
            },
            true,
            &session.scope,
        ),
        ProtocolClass::Legacy if session.initialized => handle(
            method,
            params,
            Caller {
                name: session.client_name.as_deref(),
                dir: session.dir.as_deref(),
                preview: false,
            },
            false,
            &session.scope,
        ),
        ProtocolClass::Legacy => Err(RpcError::new(
            -32602,
            "Request requires 2026-07-28 _meta or a legacy initialize handshake",
        )),
    }
}

fn require_params_object(params: &Value) -> Result<&serde_json::Map<String, Value>, RpcError> {
    params
        .as_object()
        .ok_or_else(|| RpcError::new(-32602, "Request params must be an object"))
}

fn initialize_handshake(
    params_object: &serde_json::Map<String, Value>,
) -> Result<(Value, Option<String>), RpcError> {
    let requested = params_object
        .get("protocolVersion")
        .and_then(Value::as_str)
        .ok_or_else(|| RpcError::new(-32602, "initialize requires protocolVersion"))?;
    let negotiated = if LEGACY_PROTOCOL_VERSIONS.contains(&requested) {
        requested
    } else {
        LEGACY_PROTOCOL_VERSIONS[0]
    };
    if params_object
        .get("capabilities")
        .is_some_and(|value| !value.is_object())
    {
        return Err(RpcError::new(
            -32602,
            "initialize capabilities must be an object",
        ));
    }
    if params_object
        .get("clientInfo")
        .is_some_and(|value| !value.is_object())
    {
        return Err(RpcError::new(
            -32602,
            "initialize clientInfo must be an object",
        ));
    }
    let client_name = params_object
        .get("clientInfo")
        .and_then(|client| client.get("name"))
        .and_then(Value::as_str)
        .filter(|name| !name.is_empty())
        .map(str::to_string);
    Ok((
        json!({
            "protocolVersion": negotiated,
            "capabilities": {"tools": {"listChanged": false}, "prompts":{"listChanged":false}},
            "serverInfo": server_info()
        }),
        client_name,
    ))
}

enum ProtocolClass<'a> {
    Legacy,
    Modern { client_name: Option<&'a str> },
}

fn classify_protocol(params: &Value) -> Result<ProtocolClass<'_>, RpcError> {
    let Some(requested) = requested_modern_protocol(params) else {
        return Ok(ProtocolClass::Legacy);
    };
    if requested != CURRENT_PROTOCOL_VERSION {
        return Err(unsupported_protocol(requested));
    }
    validate_modern_meta(params)?;
    Ok(ProtocolClass::Modern {
        client_name: modern_client_name(params),
    })
}

fn handle(
    method: &str,
    params: &Value,
    caller: Caller<'_>,
    modern: bool,
    scope_context: &scope::ScopeContext,
) -> Result<Value, RpcError> {
    match method {
        "server/discover" if modern => Ok(json!({
            "resultType": "complete",
            "supportedVersions": [
                CURRENT_PROTOCOL_VERSION,
                LEGACY_PROTOCOL_VERSIONS[0],
                LEGACY_PROTOCOL_VERSIONS[1]
            ],
            "capabilities": {"tools": {"listChanged": false}, "prompts":{"listChanged":false}},
            "_meta": server_meta(),
            "instructions": "MemoryWhale provides local development memory retrieval and explicit note storage.",
            "ttlMs": CACHE_TTL_MS,
            "cacheScope": "public"
        })),
        "tools/list" if modern => Ok(json!({
            "resultType": "complete",
            "tools": tool_defs(),
            "_meta": server_meta(),
            "ttlMs": CACHE_TTL_MS,
            "cacheScope": "public"
        })),
        "tools/list" => Ok(json!({"tools": tool_defs()})),
        "prompts/list" | "prompts/get" => {
            let mut result = if method == "prompts/list" {
                prompts::list()
            } else {
                prompts::get(params)?
            };
            if modern {
                result["resultType"] = json!("complete");
                result["_meta"] = server_meta();
            }
            Ok(result)
        }
        "ping" => Ok(json!({})),
        "tools/call" => {
            let name = params
                .get("name")
                .and_then(Value::as_str)
                .ok_or_else(|| RpcError::new(-32602, "tools/call requires a tool name"))?;
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            if !args.is_object() {
                return Err(RpcError::new(
                    -32602,
                    "tools/call arguments must be an object",
                ));
            }
            if !is_known_tool(name) {
                return Err(RpcError::new(-32602, format!("Unknown tool: {name}")));
            }
            match call_tool_scoped(name, &args, caller, scope_context) {
                Ok(text) if modern => Ok(json!({
                    "resultType": "complete",
                    "content": [{"type": "text", "text": text}],
                    "isError": false,
                    "_meta": server_meta()
                })),
                Ok(text) => Ok(json!({"content": [{"type": "text", "text": text}]})),
                Err(message) if modern => Ok(json!({
                    "resultType": "complete",
                    "content": [{"type": "text", "text": message}],
                    "isError": true,
                    "_meta": server_meta()
                })),
                Err(message) => Err(RpcError::new(-32603, message)),
            }
        }
        _ => Err(RpcError::new(-32601, format!("Method not found: {method}"))),
    }
}

fn requested_modern_protocol(params: &Value) -> Option<&str> {
    params
        .get("_meta")?
        .get("io.modelcontextprotocol/protocolVersion")?
        .as_str()
}

fn validate_modern_meta(params: &Value) -> Result<(), RpcError> {
    let meta = params
        .get("_meta")
        .and_then(Value::as_object)
        .ok_or_else(|| RpcError::new(-32602, "Request _meta must be an object"))?;
    if !meta
        .get("io.modelcontextprotocol/clientCapabilities")
        .is_some_and(Value::is_object)
    {
        return Err(RpcError::new(
            -32602,
            "Request _meta requires clientCapabilities object",
        ));
    }
    if meta
        .get("io.modelcontextprotocol/clientInfo")
        .is_some_and(|value| !value.is_object())
    {
        return Err(RpcError::new(
            -32602,
            "Request _meta clientInfo must be an object",
        ));
    }
    Ok(())
}

fn modern_client_name(params: &Value) -> Option<&str> {
    params
        .get("_meta")?
        .get("io.modelcontextprotocol/clientInfo")?
        .get("name")?
        .as_str()
        .filter(|name| !name.is_empty())
}

fn server_info() -> Value {
    json!({"name": "memorywhale", "version": env!("CARGO_PKG_VERSION")})
}

fn server_meta() -> Value {
    json!({"io.modelcontextprotocol/serverInfo": server_info()})
}

fn unsupported_protocol(requested: &str) -> RpcError {
    RpcError {
        code: -32022,
        message: "Unsupported protocol version".to_string(),
        data: Some(json!({
            "supported": [
                CURRENT_PROTOCOL_VERSION,
                LEGACY_PROTOCOL_VERSIONS[0],
                LEGACY_PROTOCOL_VERSIONS[1]
            ],
            "requested": requested
        })),
    }
}

fn error_response(id: Value, error: RpcError) -> Value {
    let mut body = json!({"code": error.code, "message": error.message});
    if let Some(data) = error.data {
        body["data"] = data;
    }
    json!({"jsonrpc": "2.0", "id": id, "error": body})
}

fn write_error<W: Write>(output: &mut W, id: Value, error: RpcError) {
    let _ = writeln!(output, "{}", error_response(id, error));
    let _ = output.flush();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn protocol_responses(lines: &[Value]) -> Vec<Value> {
        let mut input = lines
            .iter()
            .map(|value| value.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        input.push('\n');
        let mut output = Vec::new();
        serve_stdio(Cursor::new(input), &mut output);
        String::from_utf8(output)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn modern_params() -> Value {
        json!({"_meta": {
            "io.modelcontextprotocol/protocolVersion": CURRENT_PROTOCOL_VERSION,
            "io.modelcontextprotocol/clientInfo": {"name": "test", "version": "1"},
            "io.modelcontextprotocol/clientCapabilities": {"roots": {}}
        }})
    }

    #[test]
    fn current_protocol_discovers_capabilities() {
        let responses = protocol_responses(&[json!({
            "jsonrpc": "2.0", "id": 1, "method": "server/discover",
            "params": modern_params()
        })]);
        assert_eq!(responses[0]["result"]["resultType"], "complete");
        assert_eq!(
            responses[0]["result"]["supportedVersions"][0],
            CURRENT_PROTOCOL_VERSION
        );
        assert!(responses[0]["result"]["capabilities"]["tools"].is_object());
    }

    #[test]
    fn legacy_protocols_initialize_and_list_tools() {
        for protocol in LEGACY_PROTOCOL_VERSIONS {
            let responses = protocol_responses(&[
                json!({
                    "jsonrpc": "2.0", "id": 1, "method": "initialize",
                    "params": {
                        "protocolVersion": protocol,
                        "capabilities": {},
                        "clientInfo": {"name": "legacy-test", "version": "1"}
                    }
                }),
                json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
                json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}}),
            ]);
            assert_eq!(responses[0]["result"]["protocolVersion"], protocol);
            assert_eq!(responses[1]["result"]["tools"].as_array().unwrap().len(), 6);
            assert!(responses[1]["result"].get("resultType").is_none());
        }
    }

    #[test]
    fn unsupported_protocol_returns_negotiation_error() {
        let mut params = modern_params();
        params["_meta"]["io.modelcontextprotocol/protocolVersion"] = json!("2099-01-01");
        let responses = protocol_responses(&[json!({
            "jsonrpc": "2.0", "id": 1, "method": "server/discover", "params": params
        })]);
        assert_eq!(responses[0]["error"]["code"], -32022);
        assert_eq!(responses[0]["error"]["data"]["requested"], "2099-01-01");
        assert_eq!(
            responses[0]["error"]["data"]["supported"][0],
            CURRENT_PROTOCOL_VERSION
        );
    }

    #[test]
    fn pending_roots_fails_search_closed() {
        let _lock = crate::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let dir =
            std::env::temp_dir().join(format!("mw-roots-pending-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let previous = std::env::var_os("MEMORYWHALE_DATA_DIR");
        std::env::set_var("MEMORYWHALE_DATA_DIR", &dir);

        let input = [
            json!({
                "jsonrpc":"2.0","id":1,"method":"initialize","params":{
                    "protocolVersion":"2025-11-25",
                    "capabilities":{"roots":{"listChanged":true}},
                    "clientInfo":{"name":"roots-test","version":"1"}
                }
            }),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            json!({
                "jsonrpc":"2.0","id":2,"method":"tools/call",
                "params":{
                    "name":"search_memory",
                    "arguments":{"query":"secret"}
                }
            }),
        ];
        let mut input = input
            .iter()
            .map(|value| value.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        input.push('\n');
        let mut output = Vec::new();
        serve_stdio(Cursor::new(input), &mut output);
        let responses: Vec<Value> = String::from_utf8(output)
            .unwrap()
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect();
        let search = responses
            .iter()
            .find(|value| value["id"] == json!(2))
            .unwrap_or_else(|| panic!("missing search response: {responses:?}"));
        let text = search["result"]["content"][0]["text"]
            .as_str()
            .or_else(|| search["error"]["message"].as_str())
            .unwrap_or_else(|| panic!("unexpected search response: {search:?}"));
        assert!(text.contains("roots/list request is pending"), "{text}");
        assert!(!text.contains("secret memory"), "{text}");

        match previous {
            Some(value) => std::env::set_var("MEMORYWHALE_DATA_DIR", value),
            None => std::env::remove_var("MEMORYWHALE_DATA_DIR"),
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn roots_request_error_clears_pending_state() {
        let _lock = crate::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("mw-roots-error-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let previous = std::env::var_os("MEMORYWHALE_DATA_DIR");
        std::env::set_var("MEMORYWHALE_DATA_DIR", &dir);
        let input = vec![
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {
                    "protocolVersion": "2025-11-25",
                    "capabilities": {"roots": {"listChanged": true}},
                    "clientInfo": {"name": "roots-test", "version": "1"}
                }
            }),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "error": {"code": -32603, "message": "roots unavailable"}
            }),
            json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/call",
                "params": {"name": "stats", "arguments": {}}
            }),
        ];
        let mut input = input
            .into_iter()
            .map(|value| value.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        input.push('\n');
        let mut output = Vec::new();
        serve_stdio(Cursor::new(input), &mut output);
        let responses: Vec<Value> = String::from_utf8(output)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert!(responses
            .iter()
            .any(|v| { v.get("method").and_then(Value::as_str) == Some("roots/list") }));
        let stats = responses
            .iter()
            .find(|v| v["id"] == json!(2))
            .unwrap_or_else(|| panic!("missing stats response: {responses:?}"));
        let text = stats["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_else(|| panic!("unexpected stats response: {stats:?}"));
        assert!(text.contains("roots/list request failed"));
        match previous {
            Some(value) => std::env::set_var("MEMORYWHALE_DATA_DIR", value),
            None => std::env::remove_var("MEMORYWHALE_DATA_DIR"),
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn roots_are_not_requested_before_initialized_notification() {
        let input = [json!({
            "jsonrpc":"2.0","id":1,"method":"initialize","params":{
                "protocolVersion":"2025-11-25",
                "capabilities":{"roots":{}},
                "clientInfo":{"name":"roots-test","version":"1"}
            }
        })];
        let mut input = input
            .iter()
            .map(|value| value.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        input.push('\n');
        let mut output = Vec::new();
        serve_stdio(Cursor::new(input), &mut output);
        let responses: Vec<Value> = String::from_utf8(output)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert!(!responses
            .iter()
            .any(|v| { v.get("method").and_then(Value::as_str) == Some("roots/list") }));
    }

    #[test]
    fn multiple_roots_changes_while_pending_are_serialized() {
        let input = [
            json!({
                "jsonrpc":"2.0","id":1,"method":"initialize","params":{
                    "protocolVersion":"2025-11-25",
                    "capabilities":{"roots":{"listChanged":true}},
                    "clientInfo":{"name":"roots-test","version":"1"}
                }
            }),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            json!({"jsonrpc":"2.0","method":"notifications/roots/list_changed"}),
            json!({"jsonrpc":"2.0","method":"notifications/roots/list_changed"}),
            json!({"jsonrpc":"2.0","id":1,"result":{"roots":[{"uri":"file:///tmp"}]}}),
            json!({"jsonrpc":"2.0","id":2,"result":{"roots":[{"uri":"file:///tmp"}]}}),
        ];
        let mut input = input
            .iter()
            .map(|value| value.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        input.push('\n');
        let mut output = Vec::new();
        serve_stdio(Cursor::new(input), &mut output);
        let responses: Vec<Value> = String::from_utf8(output)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let requests: Vec<&Value> = responses
            .iter()
            .filter(|v| v.get("method").and_then(Value::as_str) == Some("roots/list"))
            .collect();
        assert_eq!(requests.len(), 2);
    }

    #[test]
    fn roots_list_changed_requests_again_and_updates_scope() {
        let _lock = crate::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let dir =
            std::env::temp_dir().join(format!("mw-roots-changed-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let previous = std::env::var_os("MEMORYWHALE_DATA_DIR");
        std::env::set_var("MEMORYWHALE_DATA_DIR", &dir);
        let input = [
            json!({
                "jsonrpc":"2.0","id":1,"method":"initialize","params":{
                    "protocolVersion":"2025-11-25",
                    "capabilities":{"roots":{"listChanged":true}},
                    "clientInfo":{"name":"roots-test","version":"1"}
                }
            }),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            json!({"jsonrpc":"2.0","id":1,"result":{"roots":[{"uri":"file:///tmp"}]}}),
            json!({"jsonrpc":"2.0","method":"notifications/roots/list_changed"}),
            json!({"jsonrpc":"2.0","id":2,"result":{"roots":[{"uri":"https://invalid.example/root"}]}}),
            json!({
                "jsonrpc":"2.0","id":3,"method":"tools/call",
                "params":{"name":"stats","arguments":{}}
            }),
        ];
        let mut input = input
            .iter()
            .map(|value| value.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        input.push('\n');
        let mut output = Vec::new();
        serve_stdio(Cursor::new(input), &mut output);
        let responses: Vec<Value> = String::from_utf8(output)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let requests: Vec<&Value> = responses
            .iter()
            .filter(|v| v.get("method").and_then(Value::as_str) == Some("roots/list"))
            .collect();
        assert_eq!(requests.len(), 2);
        assert_ne!(requests[0]["id"], requests[1]["id"]);
        let stats = responses
            .iter()
            .find(|v| v["id"] == json!(3))
            .unwrap_or_else(|| panic!("missing stats response: {responses:?}"));
        let text = stats["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_else(|| panic!("unexpected stats response: {stats:?}"));
        assert!(text.contains("invalid root"));
        match previous {
            Some(value) => std::env::set_var("MEMORYWHALE_DATA_DIR", value),
            None => std::env::remove_var("MEMORYWHALE_DATA_DIR"),
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn malformed_json_and_capabilities_return_json_rpc_errors() {
        let mut output = Vec::new();
        serve_stdio(Cursor::new("not-json\n"), &mut output);
        let parse: Value = serde_json::from_slice(&output).unwrap();
        assert_eq!(parse["id"], Value::Null);
        assert_eq!(parse["error"]["code"], -32700);

        let mut params = modern_params();
        params["_meta"]["io.modelcontextprotocol/clientCapabilities"] = json!("tools");
        let responses = protocol_responses(&[json!({
            "jsonrpc": "2.0", "id": 2, "method": "server/discover", "params": params
        })]);
        assert_eq!(responses[0]["error"]["code"], -32602);
        assert!(responses[0]["error"]["message"]
            .as_str()
            .unwrap()
            .contains("clientCapabilities"));
    }

    #[test]
    fn leading_utf8_bom_does_not_break_initialize() {
        // PowerShell 5.1 can emit the BOM twice.
        let input = concat!(
            "\u{feff}\u{feff}",
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"0"}}}"#,
            "\n",
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            "\n",
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#,
            "\n"
        );
        let mut output = Vec::new();
        serve_stdio(Cursor::new(input), &mut output);
        let responses: Vec<Value> = String::from_utf8(output)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(responses.len(), 2);
        assert!(responses[0].get("error").is_none(), "{}", responses[0]);
        assert!(responses[0]["result"]["protocolVersion"].is_string());
        assert_eq!(responses[1]["result"]["tools"].as_array().unwrap().len(), 6);
    }

    #[test]
    fn http_prompts_work_with_and_without_modern_metadata() {
        for mut params in [json!({}), modern_params()] {
            let modern = params.get("_meta").is_some();
            params["name"] = json!("search");
            params["arguments"] = json!({"query":"hello world"});
            let reply = handle_http_rpc(
                &json!({"jsonrpc":"2.0","id":1,"method":"prompts/get","params":params}).to_string(),
            );
            let body: Value = serde_json::from_str(&reply.body).unwrap();
            assert_eq!(body["result"]["resultType"].is_string(), modern);
            assert!(body["result"]["messages"][0]["content"]["text"]
                .as_str()
                .unwrap()
                .contains("hello world"));
        }
    }

    #[test]
    fn http_discovers_current_protocol() {
        let reply = handle_http_rpc(
            &json!({
                "jsonrpc": "2.0", "id": 1, "method": "server/discover",
                "params": modern_params()
            })
            .to_string(),
        );
        assert_eq!(reply.status, "200 OK");
        let body: Value = serde_json::from_str(&reply.body).unwrap();
        assert_eq!(body["result"]["resultType"], "complete");
    }

    #[test]
    fn http_accepts_rho_initialize_then_tools_list() {
        let init = handle_http_rpc(
            &json!({
                "jsonrpc": "2.0", "id": 1, "method": "initialize",
                "params": {
                    "protocolVersion": "2025-11-25",
                    "capabilities": {"roots": {"listChanged": false}},
                    "clientInfo": {"name": "rho", "version": "2.2.0"}
                }
            })
            .to_string(),
        );
        assert_eq!(init.status, "200 OK");
        let body: Value = serde_json::from_str(&init.body).unwrap();
        assert_eq!(body["result"]["protocolVersion"], "2025-11-25");
        assert!(body["result"]["capabilities"]["tools"].is_object());

        let initialized = handle_http_rpc(
            &json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string(),
        );
        assert_eq!(initialized.status, "202 Accepted");
        assert!(initialized.body.is_empty());

        let listed = handle_http_rpc(
            &json!({
                "jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}
            })
            .to_string(),
        );
        assert_eq!(listed.status, "200 OK");
        let body: Value = serde_json::from_str(&listed.body).unwrap();
        assert_eq!(body["result"]["tools"].as_array().unwrap().len(), 6);
        assert!(body["result"].get("resultType").is_none());

        let ping = handle_http_rpc(
            &json!({"jsonrpc": "2.0", "id": 3, "method": "ping", "params": {}}).to_string(),
        );
        assert_eq!(ping.status, "200 OK");
        let body: Value = serde_json::from_str(&ping.body).unwrap();
        assert_eq!(body["result"], json!({}));
    }

    #[test]
    fn http_scoped_tools_require_project_path() {
        for (name, args) in [
            ("search_memory", json!({"query": "linker"})),
            ("get_context", json!({})),
            ("remember", json!({"text": "lesson"})),
        ] {
            let reply = handle_http_rpc(
                &json!({
                    "jsonrpc": "2.0",
                    "id": 20,
                    "method": "tools/call",
                    "params": {"name": name, "arguments": args}
                })
                .to_string(),
            );
            assert_eq!(reply.status, "200 OK");
            let body: Value = serde_json::from_str(&reply.body).unwrap();
            let text = body["result"]["content"][0]["text"]
                .as_str()
                .or_else(|| body["error"]["message"].as_str())
                .unwrap_or("");
            assert!(
                text.contains("requires an explicit absolute project_path"),
                "{body}"
            );
        }
    }

    #[test]
    fn http_scoped_tools_accept_explicit_project_path() {
        let _lock = crate::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("mw-http-project-path-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let previous = std::env::var_os("MEMORYWHALE_DATA_DIR");
        std::env::set_var("MEMORYWHALE_DATA_DIR", &dir);
        for (id, name, arguments) in [
            (
                21,
                "search_memory",
                json!({"query": "linker", "project_path": dir.display().to_string()}),
            ),
            (
                22,
                "get_context",
                json!({"project_path": dir.display().to_string()}),
            ),
            (
                23,
                "remember",
                json!({"text": "HTTP workspace lesson", "project_path": dir.display().to_string()}),
            ),
        ] {
            let reply = handle_http_rpc(
                &json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "method": "tools/call",
                    "params": {"name": name, "arguments": arguments}
                })
                .to_string(),
            );
            assert_eq!(reply.status, "200 OK");
            let body: Value = serde_json::from_str(&reply.body).unwrap();
            assert!(body.get("error").is_none(), "{body}");
        }
        match previous {
            Some(value) => std::env::set_var("MEMORYWHALE_DATA_DIR", value),
            None => std::env::remove_var("MEMORYWHALE_DATA_DIR"),
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn roots_list_changed_notification_requires_list_changed_capability() {
        let input = [
            json!({
                "jsonrpc":"2.0","id":1,"method":"initialize","params":{
                    "protocolVersion":"2025-11-25",
                    "capabilities":{"roots":{}},
                    "clientInfo":{"name":"roots-test","version":"1"}
                }
            }),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            json!({"jsonrpc":"2.0","method":"notifications/roots/list_changed"}),
        ];
        let mut input = input
            .iter()
            .map(|value| value.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        input.push('\n');
        let mut output = Vec::new();
        serve_stdio(Cursor::new(input), &mut output);
        let responses: Vec<Value> = String::from_utf8(output)
            .unwrap()
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect();
        let roots_requests = responses
            .iter()
            .filter(|value| value.get("method").and_then(Value::as_str) == Some("roots/list"))
            .count();
        assert_eq!(roots_requests, 1, "initial roots/list only");
    }

    #[test]
    fn null_roots_capability_does_not_trigger_roots_request() {
        let input = [
            json!({
                "jsonrpc":"2.0","id":1,"method":"initialize","params":{
                    "protocolVersion":"2025-11-25",
                    "capabilities":{"roots":null},
                    "clientInfo":{"name":"roots-test","version":"1"}
                }
            }),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        ];
        let mut input = input
            .iter()
            .map(|value| value.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        input.push('\n');
        let mut output = Vec::new();
        serve_stdio(Cursor::new(input), &mut output);
        assert!(!String::from_utf8(output)
            .unwrap()
            .lines()
            .any(|line| line.contains("\"method\":\"roots/list\"")));
    }
}
