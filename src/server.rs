//! The MCP server: stateless Streamable HTTP, on `127.0.0.1` by default (ADR 0001, 0002), with the
//! `ask_user_question` and `wait_for_answers` tools (ADR 0003, 0004).

use std::{
    net::{IpAddr, SocketAddr},
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use axum::{
    extract::{ConnectInfo, Request, State},
    http::{HeaderMap, StatusCode, header, request::Parts},
    middleware::{self, Next},
    response::{IntoResponse, Response},
};
use rmcp::{
    ErrorData as McpError, RoleServer, ServerHandler,
    handler::server::common::{schema_for_output, schema_for_type},
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
        ListToolsResult, PaginatedRequestParams, ProgressNotificationParam, ServerCapabilities,
        ServerConfig, Tool,
    },
    service::{RequestContext, ServiceError},
    transport::streamable_http_server::{
        StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager,
    },
};
use serde_json::Value;
use subtle::ConstantTimeEq as _;
use tokio::task::JoinHandle;

use crate::{
    descriptions,
    desk::Desk,
    desk::{Attachment, Client},
    format::{self, RoundResult},
    rejections::{Rejection, Rejections, UnknownTickets},
    schema::{self, AskInput, MAX_SHORT_TEXT_CHARS, Output, WaitInput},
    store::for_log,
};

#[derive(Debug, Clone)]
pub struct ServerSettings {
    pub host: String,
    /// `0` picks a free port.
    pub port: u16,
    pub bearer_token: Option<String>,
    pub heartbeat: Duration,
    /// How long `wait_for_answers` blocks before returning `pending`.
    pub pickup_wait: Duration,
}

pub const DEFAULT_HOST: &str = "127.0.0.1";
pub const DEFAULT_PORT: u16 = 7457;

impl Default for ServerSettings {
    fn default() -> Self {
        Self {
            host: DEFAULT_HOST.to_owned(),
            port: DEFAULT_PORT,
            bearer_token: None,
            heartbeat: Duration::from_secs(15),
            pickup_wait: Duration::from_secs(50),
        }
    }
}

pub struct RunningServer {
    addr: SocketAddr,
    task: JoinHandle<()>,
}

impl RunningServer {
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    pub async fn wait(mut self) {
        let _ = (&mut self.task).await;
    }

    /// Stops accepting connections and frees the port. Calls already in flight keep their
    /// connection and finish normally.
    pub async fn stop(mut self) {
        self.task.abort();
        let _ = (&mut self.task).await;
    }
}

impl Drop for RunningServer {
    fn drop(&mut self) {
        self.task.abort();
    }
}

pub struct ServerControl {
    runtime: tokio::runtime::Runtime,
    desk: Desk,
    running: Option<(RunningServer, ServerSettings)>,
}

impl ServerControl {
    pub fn new(desk: Desk) -> Self {
        let runtime = tokio::runtime::Runtime::new().expect("tokio runtime starts");
        Self {
            runtime,
            desk,
            running: None,
        }
    }

    pub fn is_running(&self) -> bool {
        self.running.is_some()
    }

    /// Stops the running server, if any, and starts one with `settings`; returns its MCP
    /// URL. If the new one cannot start, the previous one is started again.
    pub fn restart(&mut self, settings: ServerSettings) -> Result<String, String> {
        let previous = self.running.take().map(|(server, previous)| {
            self.runtime.block_on(server.stop());
            previous
        });
        self.start(settings).inspect_err(|_| {
            if let Some(previous) = previous {
                let _ = self.start(previous);
            }
        })
    }

    fn start(&mut self, settings: ServerSettings) -> Result<String, String> {
        let server = self
            .runtime
            .block_on(start(self.desk.clone(), settings.clone()))
            .map_err(|e| format!("cannot listen on {}:{}: {e}", settings.host, settings.port))?;
        let url = format!("http://{}/mcp", server.addr());
        let settings = ServerSettings {
            port: server.addr().port(),
            ..settings
        };
        self.running = Some((server, settings));
        Ok(url)
    }
}

/// Binds `<host>:<port>` and serves the MCP endpoint at `/mcp` on the current runtime.
pub async fn start(desk: Desk, settings: ServerSettings) -> std::io::Result<RunningServer> {
    let settings = Arc::new(settings);
    let handler = Handler {
        desk,
        settings: settings.clone(),
        unknown_tickets: Arc::default(),
    };
    let config = StreamableHttpServerConfig::default().with_legacy_session_mode(false);
    let config = match settings.host.parse::<IpAddr>() {
        // Clients reach a wildcard address under names we cannot list; the Origin check
        // still keeps browsers (and with them DNS rebinding) out.
        Ok(ip) if ip.is_unspecified() => config.disable_allowed_hosts(),
        _ => {
            let mut hosts = config.allowed_hosts.clone();
            hosts.push(settings.host.clone());
            config.with_allowed_hosts(hosts)
        }
    };
    let service: StreamableHttpService<Handler, LocalSessionManager> =
        StreamableHttpService::new(move || Ok(handler.clone()), Default::default(), config);
    let access = Arc::new(Access {
        required_authorization: settings
            .bearer_token
            .as_ref()
            .map(|t| format!("Bearer {t}")),
        rejections: Mutex::default(),
    });
    let app = axum::Router::new()
        .nest_service("/mcp", service)
        .layer(middleware::from_fn_with_state(access, guard))
        .into_make_service_with_connect_info::<SocketAddr>();

    let listener = tokio::net::TcpListener::bind((settings.host.as_str(), settings.port)).await?;
    let addr = listener.local_addr()?;
    let task = tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, app).await {
            log::error!("MCP server stopped: {e}");
        }
    });
    Ok(RunningServer { addr, task })
}

struct Access {
    required_authorization: Option<String>,
    rejections: Mutex<Rejections>,
}

impl Access {
    fn check(&self, headers: &HeaderMap) -> Result<(), Rejection> {
        if headers.contains_key(header::ORIGIN) {
            return Err(Rejection::OriginPresent);
        }
        let Some(expected) = &self.required_authorization else {
            return Ok(());
        };
        let sent = headers
            .get(header::AUTHORIZATION)
            .ok_or(Rejection::TokenMissing)?;
        if sent.as_bytes().ct_eq(expected.as_bytes()).into() {
            Ok(())
        } else {
            Err(Rejection::TokenWrong)
        }
    }
}

async fn guard(
    State(access): State<Arc<Access>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    request: Request,
    next: Next,
) -> Response {
    let Err(rejection) = access.check(request.headers()) else {
        return next.run(request).await;
    };
    let line = access
        .rejections
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .line_if_due(rejection, peer.ip(), Instant::now());
    if let Some(line) = line {
        log::warn!("{line}");
    }
    match rejection {
        Rejection::OriginPresent => (StatusCode::FORBIDDEN, "Origin not allowed"),
        Rejection::TokenMissing | Rejection::TokenWrong => {
            (StatusCode::UNAUTHORIZED, "Unauthorized")
        }
    }
    .into_response()
}

fn heartbeat_failure(ticket: &str, error: &ServiceError) -> String {
    format!("heartbeat for {} failed: {error}", for_log(ticket))
}

fn client_of(context: &RequestContext<RoleServer>) -> Option<Client> {
    context.meta.client_info().map(|c| Client {
        name: within_short_text_limit(c.name),
        title: c.title.map(within_short_text_limit),
    })
}

fn within_short_text_limit(client_text: String) -> String {
    client_text.chars().take(MAX_SHORT_TEXT_CHARS).collect()
}

#[derive(Clone)]
struct Handler {
    desk: Desk,
    settings: Arc<ServerSettings>,
    unknown_tickets: Arc<Mutex<UnknownTickets>>,
}

const ASK: &str = "ask_user_question";
const WAIT: &str = "wait_for_answers";

fn tools() -> Vec<Tool> {
    let mut ask = Tool::new(ASK, descriptions::ask::TOOL, schema_for_type::<AskInput>());
    ask.output_schema = Some(schema_for_output::<Output>());
    let mut wait = Tool::new(
        WAIT,
        descriptions::wait::TOOL,
        schema_for_type::<WaitInput>(),
    );
    wait.output_schema = Some(schema_for_output::<Output>());
    vec![ask, wait]
}

fn tool_error(message: impl Into<String>) -> CallToolResponse {
    CallToolResult::error(vec![ContentBlock::text(message.into())]).into()
}

fn deliver(outcome: Result<RoundResult, String>) -> CallToolResponse {
    match outcome {
        Ok(result) => success(format::text(&result), format::structured(&result)),
        Err(e) => tool_error(e),
    }
}

fn success(text: String, output: Output) -> CallToolResponse {
    let mut response = CallToolResult::success(vec![ContentBlock::text(text)]);
    response.structured_content = Some(serde_json::to_value(output).expect("output serializes"));
    response.into()
}

impl ServerHandler for Handler {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(
                "question-desk",
                env!("CARGO_PKG_VERSION"),
            ))
            .with_instructions(descriptions::SERVER)
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, McpError> {
        Ok(ListToolsResult::with_all_items(tools()))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        let args = Value::Object(request.arguments.unwrap_or_default());
        match &*request.name {
            ASK => Ok(self.ask(args, context).await),
            WAIT => Ok(self.wait_for_answers(args, context).await),
            other => Ok(tool_error(format!("unknown tool {other:?}"))),
        }
    }
}

impl Handler {
    async fn ask(&self, args: Value, context: RequestContext<RoleServer>) -> CallToolResponse {
        let input = match schema::parse_ask(args) {
            Ok(input) => input,
            Err(e) => return tool_error(e),
        };
        // Only the per-request `_meta` identifies the client; in stateless mode the peer
        // info is a placeholder (ADR 0001).
        let client = client_of(&context);
        let mut attachment = match self.desk.ask(input, client) {
            Ok(attachment) => attachment,
            Err(e) => return tool_error(e),
        };
        match self.wait(&mut attachment, None, &context).await {
            Some(outcome) => deliver(outcome),
            None => tool_error("the call was cancelled; the round stays open for pickup"),
        }
    }

    async fn wait_for_answers(
        &self,
        args: Value,
        context: RequestContext<RoleServer>,
    ) -> CallToolResponse {
        let input: WaitInput = match schema::parse(args) {
            Ok(input) => input,
            Err(e) => return tool_error(e),
        };
        let client = client_of(&context);
        let Some(mut attachment) = self.desk.pickup(&input.ticket, client) else {
            self.log_unknown_ticket(&context);
            return tool_error(format!(
                "unknown ticket {:?}: the Question Desk has no question round with this ticket",
                input.ticket
            ));
        };
        match self
            .wait(&mut attachment, Some(self.settings.pickup_wait), &context)
            .await
        {
            Some(outcome) => deliver(outcome),
            None => {
                let pending = if attachment.is_redelivery() {
                    format::pending_redelivery
                } else {
                    format::pending
                };
                let (text, output) =
                    pending(&input.ticket, attachment.title(), attachment.questions());
                success(text, output)
            }
        }
    }

    fn log_unknown_ticket(&self, context: &RequestContext<RoleServer>) {
        let ConnectInfo(peer) = context
            .extensions
            .get::<Parts>()
            .and_then(|parts| parts.extensions.get::<ConnectInfo<SocketAddr>>())
            .expect("the server is set up with connect info");
        let line = self
            .unknown_tickets
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .line_if_due(peer.ip(), Instant::now());
        if let Some(line) = line {
            log::warn!("{line}");
        }
    }

    async fn wait(
        &self,
        attachment: &mut Attachment,
        deadline: Option<Duration>,
        context: &RequestContext<RoleServer>,
    ) -> Option<Result<RoundResult, String>> {
        let deadline = async {
            match deadline {
                Some(deadline) => tokio::time::sleep(deadline).await,
                None => std::future::pending().await,
            }
        };
        tokio::pin!(deadline);
        let progress_token = context.meta.get_progress_token();
        let interval = self.settings.heartbeat;
        let mut heartbeat =
            tokio::time::interval_at(tokio::time::Instant::now() + interval, interval);
        let started = Instant::now();
        let mut beats = 0u32;
        let ticket = attachment.ticket().to_owned();
        let finished = attachment.finished();
        tokio::pin!(finished);
        loop {
            tokio::select! {
                result = &mut finished => return Some(result),
                _ = context.ct.cancelled() => return None,
                _ = &mut deadline => return None,
                _ = heartbeat.tick(), if progress_token.is_some() => {
                    beats += 1;
                    let elapsed = started.elapsed().as_secs();
                    let param = ProgressNotificationParam::new(
                        progress_token.clone().expect("guarded by the select condition"),
                        f64::from(beats),
                    )
                    .with_message(format!(
                        "Waiting for the user to answer question round {ticket:?} ({}m{:02}s so far)",
                        elapsed / 60,
                        elapsed % 60
                    ));
                    if let Err(e) = context.peer.notify_progress(param).await {
                        log::warn!("{}", heartbeat_failure(&ticket, &e));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_heartbeat_is_logged_without_the_full_ticket() {
        assert_eq!(
            heartbeat_failure("db-choice-7f3k9q2m", &ServiceError::TransportClosed),
            "heartbeat for db-c… failed: Transport closed"
        );
    }
}
