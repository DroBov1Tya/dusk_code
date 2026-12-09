//! A call of an MCP server's tool, told by its name alone. The core offers a server's tool
//! to the model as `server__tool` and no built-in tool has `__` in its name, so every
//! client can name the server and the tool without the wire saying more.

/// What stands between the server's name and its tool's in the name the model calls.
pub const MCP_SEPARATOR: &str = "__";

/// The server and the tool of a call of an MCP server's tool, such as `("pentacore",
/// "remember")` for `pentacore__remember`; `None` for any other tool.
pub fn mcp_call(tool: &str) -> Option<(&str, &str)> {
    let (server, name) = tool.split_once(MCP_SEPARATOR)?;
    (!server.is_empty() && !name.is_empty()).then_some((server, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_tool_splits_and_a_built_in_tool_does_not() {
        assert_eq!(
            mcp_call("pentacore__remember"),
            Some(("pentacore", "remember"))
        );
        assert_eq!(mcp_call("srv__read__all"), Some(("srv", "read__all")));
        assert_eq!(mcp_call("run_command"), None);
        assert_eq!(mcp_call("__x"), None);
        assert_eq!(mcp_call("x__"), None);
    }
}
