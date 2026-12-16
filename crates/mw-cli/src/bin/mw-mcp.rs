// mw-mcp: a Model Context Protocol server over stdio, so an AI agent (Claude
// Code, Codex, Cursor, …) can query your MemoryWhale memory directly instead of
// pasting it in. Speaks newline-delimited JSON-RPC 2.0 on stdin/stdout.
//
// Register with Claude Code:
//   claude mcp add memorywhale -- mw-mcp
//
// Tools exposed: recent_errors, search_memory, get_context, remember,
// similar_failures, stats. HTTP MCP lives on mw-serve at POST /mcp.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = match memorywhale_cli::parse_expected_machine_flag(&args) {
        Ok(flag) => flag,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    };
    if let Err(error) = memorywhale_cli::validate_expected_machine(flag.as_deref()) {
        eprintln!("{error}");
        std::process::exit(2);
    }
    if args.iter().any(|arg| arg == "--list-tools") {
        for name in memorywhale_cli::mcp::tool_names() {
            println!("{name}");
        }
        return;
    }
    memorywhale_cli::mcp::serve_stdio(std::io::stdin().lock(), std::io::stdout());
}
