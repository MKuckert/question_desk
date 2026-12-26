# 1. Long-running GUI app with an embedded, stateless Streamable HTTP MCP server

Status: accepted (2026-11-12), revised (2026-12-25): Host validation on wildcard addresses, and how `clientInfo` is read; revised (2026-12-26): a bearer token is created by default

## Context

Agents run inside a nono sandbox. A stdio MCP server spawned by the Agent inherits that sandbox, and opening GUI windows from it is unreliable. Several Agents may ask questions concurrently, and the user wants to switch between their Question Rounds freely. The latest MCP protocol version (2026-07-28) removes protocol-level sessions.

## Decision

The Question Desk is a long-running desktop app started by the user, outside the sandbox. It embeds an MCP server using the Streamable HTTP transport in stateless mode, bound to `127.0.0.1` on a configurable port. Agents connect over HTTP. No stdio transport.

Security: an optional static bearer token (configured in the app's config file, sent by the client as a header), created by default; every request carrying an `Origin` header is rejected; the MCP library's Host validation stays on, with one exception: when the user has the app listen on a wildcard address (`0.0.0.0` or `::`), it is off, because clients then reach the app under names it cannot list. The `Origin` check still keeps browsers out, and with them DNS rebinding. If there is no config file at startup, the app creates one with a random token; a config file without a token means the user chose none, and the app leaves it alone. CORS is out of scope until a browser client is needed.

## Consequences

- One process owns all Question Rounds; concurrency and the sidebar come naturally.
- If the app is not running, the Agent's MCP server is simply unavailable.
- Stateless mode lets the server notice client disconnects (cancellation fires), but `clientInfo` is only available from clients speaking protocol 2026-07-28 or later, which send it (optionally) in each request's `_meta`; read it from the request's own `_meta` (rmcp: `context.meta.client_info()`). Never use `peer_info()`, a placeholder in stateless mode, nor `RequestContext::client_info()`, which falls back to it for older clients. Older clients show as "Unknown client" unless they pass `source`. Claude Code 2.1.311 speaks 2026-07-28 and sends `clientInfo` (spike 2).
- The sandbox profile needs network access to localhost only, and has to let the token through if it comes from an environment variable.
