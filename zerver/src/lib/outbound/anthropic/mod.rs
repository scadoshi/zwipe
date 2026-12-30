//! Anthropic adapter: implements [`DeckAdvisor`] over the Claude Messages API, read as a stream
//! of server-sent events.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::domain::tune::meter::Meter;
use crate::domain::tune::models::TokenUsage;
use crate::domain::tune::ports::{
    Advice, AdviseFuture, AdvisorError, AdvisorRequest, CallEvent, CallEvents, DeckAdvisor,
    NoAnswer, Thinking,
};

/// Where the Messages API lives.
const API_URL: &str = "https://api.anthropic.com";

/// The API version every request names.
const API_VERSION: &str = "2023-06-01";

/// Most of an error reply's body kept for the log.
const ERROR_BODY_CHARS: usize = 500;

/// How many bytes of a streamed answer are counted as one token while the API hasn't said how
/// many it wrote. A token of English or JSON is three to four bytes, so this counts high.
const BYTES_PER_TOKEN: usize = 2;

/// A Messages request for one schema-shaped answer.
#[derive(Debug, Serialize)]
struct MessagesRequest<'request> {
    model: &'request str,
    max_tokens: u32,
    stream: bool,
    system: [SystemBlock<'request>; 1],
    messages: [UserMessage<'request>; 1],
    #[serde(skip_serializing_if = "Option::is_none")]
    thinking: Option<ThinkingConfig>,
    output_config: OutputConfig<'request>,
}

/// The thinking setting of a request that asks for none.
#[derive(Debug, Serialize)]
struct ThinkingConfig {
    r#type: &'static str,
}

/// The models that take a request for no thinking, by what their ids start with. Any other is
/// sent no thinking field at all: Sonnet 5.6 and Opus 5.6 always think and refuse the field.
const TAKES_THINKING_OFF: [&str; 1] = ["claude-haiku-5-5"];

/// The thinking field of a request to `model` that asks for `thinking`: set only to turn
/// thinking off on a model that can go without.
fn thinking_field(model: &str, thinking: Thinking) -> Option<ThinkingConfig> {
    let takes_off = TAKES_THINKING_OFF
        .iter()
        .any(|known| model.starts_with(known));
    (thinking == Thinking::Off && takes_off).then_some(ThinkingConfig { r#type: "disabled" })
}

/// The system prompt as one text block, marked for the prompt cache: it is the same on every
/// run.
#[derive(Debug, Serialize)]
struct SystemBlock<'request> {
    r#type: &'static str,
    text: &'request str,
    cache_control: CacheControl,
}

/// The cache marker on a block.
#[derive(Debug, Serialize)]
struct CacheControl {
    r#type: &'static str,
}

/// The one user turn.
#[derive(Debug, Serialize)]
struct UserMessage<'request> {
    role: &'static str,
    content: &'request str,
}

/// How hard the model works and the shape its answer has to take.
#[derive(Debug, Serialize)]
struct OutputConfig<'request> {
    effort: &'static str,
    format: OutputFormat<'request>,
}

/// An answer constrained to a JSON schema.
#[derive(Debug, Serialize)]
struct OutputFormat<'request> {
    r#type: &'static str,
    schema: &'request Value,
}

/// One server-sent event of a streamed reply, by the `type` its data names. An event of a type
/// this adapter doesn't read, a `ping` among them, is [`StreamEvent::Other`].
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum StreamEvent {
    /// The message begins: its model and the tokens read.
    MessageStart { message: StartedMessage },
    /// A content block begins.
    ContentBlockStart { content_block: ContentBlock },
    /// The next piece of a content block.
    ContentBlockDelta { delta: BlockDelta },
    /// The message's end is known: why it stopped, and the tokens written in all.
    MessageDelta {
        delta: MessageEnd,
        #[serde(default)]
        usage: Usage,
    },
    /// The message is complete.
    MessageStop,
    /// The service gave up mid-stream.
    Error { error: StreamError },
    /// Anything else.
    #[serde(other)]
    Other,
}

/// The message as its first event describes it.
#[derive(Debug, Deserialize)]
struct StartedMessage {
    model: String,
    #[serde(default)]
    usage: Usage,
}

/// A content block as its first event describes it. Only its type is read.
#[derive(Debug, Deserialize)]
struct ContentBlock {
    r#type: String,
}

/// One piece of a content block. A `text_delta` carries `text`, a `thinking_delta` `thinking`,
/// and a `signature_delta` the `signature` that holds a thinking block's thinking, encrypted.
#[derive(Debug, Deserialize)]
struct BlockDelta {
    r#type: String,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    thinking: Option<String>,
    #[serde(default)]
    signature: Option<String>,
}

impl BlockDelta {
    /// How many bytes the model wrote in this piece.
    fn len(&self) -> usize {
        [&self.text, &self.thinking, &self.signature]
            .into_iter()
            .flatten()
            .map(String::len)
            .sum()
    }
}

/// Why the message stopped.
#[derive(Debug, Deserialize)]
struct MessageEnd {
    #[serde(default)]
    stop_reason: Option<String>,
}

/// An error sent inside the stream.
#[derive(Debug, Deserialize)]
struct StreamError {
    r#type: String,
    #[serde(default)]
    message: String,
}

/// The tokens a call is billed for, as one event counts them. A later event's counts replace an
/// earlier one's: they are running totals.
#[derive(Debug, Default, Clone, Copy, Deserialize)]
#[expect(
    clippy::struct_field_names,
    reason = "the fields carry the API's own names"
)]
struct Usage {
    #[serde(default)]
    input_tokens: Option<u64>,
    #[serde(default)]
    output_tokens: Option<u64>,
    #[serde(default)]
    cache_creation_input_tokens: Option<u64>,
    #[serde(default)]
    cache_read_input_tokens: Option<u64>,
}

impl Usage {
    /// These counts with each one `later` holds put in its place.
    fn updated(self, later: Self) -> Self {
        Self {
            input_tokens: later.input_tokens.or(self.input_tokens),
            output_tokens: later.output_tokens.or(self.output_tokens),
            cache_creation_input_tokens: later
                .cache_creation_input_tokens
                .or(self.cache_creation_input_tokens),
            cache_read_input_tokens: later
                .cache_read_input_tokens
                .or(self.cache_read_input_tokens),
        }
    }
}

/// A streamed reply as far as it has been read.
#[derive(Debug, Default)]
struct Reply {
    model: String,
    usage: Usage,
    stop_reason: Option<String>,
    /// The text of the newest text block.
    text: String,
    /// The bytes that arrived since the API last counted the tokens written.
    uncounted: usize,
    /// Whether the event that ends a message has arrived.
    complete: bool,
}

impl Reply {
    /// Takes the event in `data`, the JSON of one server-sent event, into the reply, and reports
    /// answer text to `events`. Data that isn't an event this adapter knows is skipped.
    ///
    /// # Errors
    ///
    /// The stream's own error event, as a broken stream.
    fn take(&mut self, data: &str, events: &CallEvents) -> Result<(), AdvisorError> {
        let Ok(event) = serde_json::from_str::<StreamEvent>(data) else {
            return Ok(());
        };
        match event {
            StreamEvent::MessageStart { message } => {
                self.model = message.model;
                self.usage = self.usage.updated(message.usage);
            }
            StreamEvent::ContentBlockStart { content_block } => {
                if content_block.r#type == "text" {
                    self.text.clear();
                }
            }
            StreamEvent::ContentBlockDelta { delta } => {
                self.uncounted = self.uncounted.saturating_add(delta.len());
                if let (true, Some(text)) = (delta.r#type == "text_delta", delta.text) {
                    self.text.push_str(&text);
                    // A closed channel only means nobody follows the call any more.
                    let _unfollowed = events.send(CallEvent::Text(text));
                }
            }
            StreamEvent::MessageDelta { delta, usage } => {
                if delta.stop_reason.is_some() {
                    self.stop_reason = delta.stop_reason;
                }
                if usage.output_tokens.is_some() {
                    self.uncounted = 0;
                }
                self.usage = self.usage.updated(usage);
            }
            StreamEvent::MessageStop => self.complete = true,
            StreamEvent::Error { error } => {
                return Err(self.broke(format!("{}: {}", error.r#type, error.message)));
            }
            StreamEvent::Other => {}
        }
        Ok(())
    }

    /// What the call has used as far as can be told: the API's own counts, and on top of the
    /// tokens written one for every [`BYTES_PER_TOKEN`] bytes that arrived since it counted
    /// them. Thinking that never arrives, as when the API leaves it out, isn't in it.
    fn used_so_far(&self) -> TokenUsage {
        let written = self.uncounted.div_ceil(BYTES_PER_TOKEN);
        token_usage(self.usage).plus(TokenUsage {
            tokens_in: 0,
            tokens_out: u32::try_from(written).unwrap_or(u32::MAX),
        })
    }

    /// A stream that broke for `why`, with the tokens counted so far.
    fn broke(&self, why: String) -> AdvisorError {
        AdvisorError::NoAnswer {
            reason: NoAnswer::StreamBroke(why),
            usage: token_usage(self.usage),
        }
    }

    /// The answer in the reply once its stream has ended: the JSON in its last text block when
    /// the message is complete and the model finished its turn, and why not otherwise. The
    /// tokens are counted either way.
    fn read(self) -> Result<Advice, AdvisorError> {
        if !self.complete {
            return Err(self.broke("it ended before the message did".to_owned()));
        }
        let usage = token_usage(self.usage);
        let no_answer = |reason: NoAnswer| AdvisorError::NoAnswer { reason, usage };
        match self.stop_reason.as_deref() {
            Some("end_turn") => {}
            Some("refusal") => return Err(no_answer(NoAnswer::Refused)),
            Some("max_tokens" | "model_context_window_exceeded") => {
                return Err(no_answer(NoAnswer::CutOff));
            }
            Some("schema_enforcement_failed") => return Err(no_answer(NoAnswer::SchemaMismatch)),
            Some(other) => return Err(no_answer(NoAnswer::Stopped(other.to_owned()))),
            None => return Err(no_answer(NoAnswer::Stopped("no stop reason".to_owned()))),
        }
        let answer = serde_json::from_str(&self.text).map_err(|_| no_answer(NoAnswer::NotJson))?;
        Ok(Advice {
            answer,
            model: self.model,
            usage,
        })
    }
}

/// Splits a stream of server-sent events into the data of each event, whatever chunks the bytes
/// arrive in.
#[derive(Debug, Default)]
struct EventData {
    /// Bytes of a line not yet ended.
    line: Vec<u8>,
    /// The data lines of the event not yet ended, joined by newlines.
    data: String,
}

impl EventData {
    /// Reads the next `bytes` and returns the data of every event they end, in order. Lines
    /// other than `data` lines are skipped.
    fn feed(&mut self, bytes: &[u8]) -> Vec<String> {
        let mut ended = Vec::new();
        for &byte in bytes {
            if byte != b'\n' {
                self.line.push(byte);
                continue;
            }
            let line = String::from_utf8_lossy(&self.line);
            let line = line.strip_suffix('\r').unwrap_or(&line);
            if line.is_empty() {
                if !self.data.is_empty() {
                    ended.push(std::mem::take(&mut self.data));
                }
            } else if let Some(data) = line.strip_prefix("data:") {
                if !self.data.is_empty() {
                    self.data.push('\n');
                }
                self.data.push_str(data.strip_prefix(' ').unwrap_or(data));
            }
            self.line.clear();
        }
        ended
    }
}

/// The Claude Messages API, asked for one schema-shaped answer per call, of the request's model
/// at the request's effort, and read as it streams. Every request names its effort. A call has no time limit of its own: the run that makes it sets one.
///
/// Construct once: the inner client is a connection pool. Its `Debug` output never shows the
/// key.
#[derive(Clone)]
pub struct Anthropic {
    client: reqwest::Client,
    api_key: String,
    base_url: String,
}

impl std::fmt::Debug for Anthropic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Anthropic")
            .field("base_url", &self.base_url)
            .finish_non_exhaustive()
    }
}

impl Anthropic {
    /// The adapter asking with `api_key`.
    #[must_use]
    pub fn new(api_key: String) -> Self {
        Self::at(API_URL.to_owned(), api_key)
    }

    /// The adapter asking at `base_url`, which stands in for the API's address.
    #[must_use]
    pub fn at(base_url: String, api_key: String) -> Self {
        Self {
            client: reqwest::Client::new(),
            api_key,
            base_url,
        }
    }

    /// Sends one request and reads its answer as it streams, reporting to `events`, and what it
    /// has used to `meter` after every event.
    async fn ask(
        &self,
        request: AdvisorRequest,
        events: CallEvents,
        meter: &Meter,
    ) -> Result<Advice, AdvisorError> {
        let body = MessagesRequest {
            model: &request.model,
            max_tokens: request.max_tokens,
            stream: true,
            system: [SystemBlock {
                r#type: "text",
                text: &request.system,
                cache_control: CacheControl {
                    r#type: "ephemeral",
                },
            }],
            messages: [UserMessage {
                role: "user",
                content: &request.user,
            }],
            thinking: thinking_field(&request.model, request.thinking),
            output_config: OutputConfig {
                effort: request.effort.as_str(),
                format: OutputFormat {
                    r#type: "json_schema",
                    schema: &request.schema,
                },
            },
        };
        // A closed channel only means nobody follows the call any more.
        let _unfollowed = events.send(CallEvent::Sent);
        let mut response = self
            .client
            .post(format!("{}/v1/messages", self.base_url))
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", API_VERSION)
            .json(&body)
            .send()
            .await
            .map_err(|e| AdvisorError::Call(anyhow::Error::new(e.without_url())))?;
        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            let body: String = body.chars().take(ERROR_BODY_CHARS).collect();
            let said = format!("the Messages API answered {status}: {body}");
            return Err(if refuses_the_account(status.as_u16(), &body) {
                AdvisorError::provider_refused(said)
            } else {
                AdvisorError::Call(anyhow::anyhow!(said))
            });
        }
        let mut reply = Reply::default();
        let mut stream = EventData::default();
        loop {
            match response.chunk().await {
                Ok(Some(bytes)) => {
                    for data in stream.feed(&bytes) {
                        let taken = reply.take(&data, &events);
                        meter.report(reply.used_so_far());
                        taken?;
                    }
                }
                Ok(None) => break,
                Err(e) => return Err(reply.broke(e.without_url().to_string())),
            }
        }
        reply.read()
    }
}

impl DeckAdvisor for Anthropic {
    fn advise_metered(
        &self,
        request: AdvisorRequest,
        events: CallEvents,
        meter: Arc<Meter>,
    ) -> AdviseFuture<'_> {
        Box::pin(async move { self.ask(request, events, &meter).await })
    }
}

/// What the Messages API says in the body of a call it turns away for an empty balance, which
/// it answers with a plain 400.
const NO_CREDIT: &str = "credit balance";

/// Whether an error reply of `status` and `body` turns the call away for the account's own
/// standing: its key (401), its billing (402), its permissions (403), or its credit. Any other
/// error, an overloaded service or a bad request among them, says nothing about the account.
fn refuses_the_account(status: u16, body: &str) -> bool {
    matches!(status, 401..=403) || body.to_lowercase().contains(NO_CREDIT)
}

/// The tokens a call read and wrote. Cache writes and reads count as tokens read.
fn token_usage(usage: Usage) -> TokenUsage {
    let read = usage
        .input_tokens
        .unwrap_or(0)
        .saturating_add(usage.cache_creation_input_tokens.unwrap_or(0))
        .saturating_add(usage.cache_read_input_tokens.unwrap_or(0));
    TokenUsage {
        tokens_in: u32::try_from(read).unwrap_or(u32::MAX),
        tokens_out: u32::try_from(usage.output_tokens.unwrap_or(0)).unwrap_or(u32::MAX),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use tokio::task::JoinHandle;

    use super::*;
    use crate::domain::tune::ports::Effort;

    /// What the test server received: the request's head in lowercase, and its body.
    struct Received {
        head: String,
        body: Value,
    }

    /// Serves one reply of `status` and `body` on a local port. Returns the server's address
    /// and a task that ends with the request it was sent.
    async fn serve(status: u16, body: String) -> (String, JoinHandle<Received>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            let head_end = loop {
                assert_ne!(socket.read_buf(&mut request).await.unwrap(), 0);
                if let Some(at) = request.windows(4).position(|bytes| bytes == b"\r\n\r\n") {
                    break at.saturating_add(4);
                }
            };
            let head = String::from_utf8_lossy(&request[..head_end]).to_lowercase();
            let length: usize = head
                .lines()
                .find_map(|line| line.strip_prefix("content-length:"))
                .unwrap()
                .trim()
                .parse()
                .unwrap();
            while request.len() < head_end.saturating_add(length) {
                assert_ne!(socket.read_buf(&mut request).await.unwrap(), 0);
            }
            let reply = format!(
                "HTTP/1.1 {status} X\r\nConnection: close\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(reply.as_bytes()).await.unwrap();
            Received {
                head,
                body: serde_json::from_slice(&request[head_end..]).unwrap(),
            }
        });
        (url, server)
    }

    /// One server-sent event carrying `data`, named by its type as the API names it.
    fn event(data: &Value) -> String {
        format!(
            "event: {}\ndata: {data}\n\n",
            data["type"].as_str().unwrap()
        )
    }

    /// The events of a text block at `index` whose text arrives as `pieces`.
    fn text_block(index: u64, pieces: &[&str]) -> String {
        let mut events = event(&json!({
            "type": "content_block_start",
            "index": index,
            "content_block": {"type": "text", "text": ""},
        }));
        for piece in pieces {
            events.push_str(&event(&json!({
                "type": "content_block_delta",
                "index": index,
                "delta": {"type": "text_delta", "text": piece},
            })));
        }
        events.push_str(&event(
            &json!({"type": "content_block_stop", "index": index}),
        ));
        events
    }

    fn started() -> String {
        event(&json!({
            "type": "message_start",
            "message": {
                "id": "msg_test",
                "type": "message",
                "role": "assistant",
                "model": "claude-haiku-5-5",
                "content": [],
                "stop_reason": null,
                "stop_sequence": null,
                "usage": {
                    "input_tokens": 100,
                    "cache_creation_input_tokens": 900,
                    "cache_read_input_tokens": 11_000,
                    "output_tokens": 1,
                },
            },
        }))
    }

    fn stopped(stop_reason: &str) -> String {
        let delta = json!({
            "type": "message_delta",
            "delta": {"stop_reason": stop_reason, "stop_sequence": null},
            "usage": {"output_tokens": 1_500},
        });
        format!(
            "{}{}",
            event(&delta),
            event(&json!({"type": "message_stop"}))
        )
    }

    /// A whole streamed reply: `blocks` between the message's start and its stop.
    fn reply(stop_reason: &str, blocks: &str) -> String {
        format!("{}{blocks}{}", started(), stopped(stop_reason))
    }

    fn request() -> AdvisorRequest {
        AdvisorRequest {
            model: "claude-haiku-5-5".to_owned(),
            system: "You help.".to_owned(),
            user: "Which cards?".to_owned(),
            schema: json!({"type": "object", "properties": {}, "additionalProperties": false}),
            effort: Effort::Low,
            thinking: Thinking::Unset,
            max_tokens: 8_000,
        }
    }

    /// The outcome of one call answered with `status` and `body`, the events it reported, and
    /// the request the server was sent.
    async fn advise(
        status: u16,
        body: String,
    ) -> (Result<Advice, AdvisorError>, Vec<CallEvent>, Received) {
        let (url, server) = serve(status, body).await;
        let adapter = Anthropic::at(url, "test-key".to_owned());
        let (events, mut reported) = tokio::sync::mpsc::unbounded_channel();
        let advice = adapter.advise(request(), events).await;
        let mut seen = Vec::new();
        while let Ok(event) = reported.try_recv() {
            seen.push(event);
        }
        (advice, seen, server.await.unwrap())
    }

    #[tokio::test]
    async fn a_finished_turn_is_parsed_and_the_request_asks_for_a_stream_of_the_schema() {
        let blocks = format!(
            "{}{}{}{}{}",
            event(&json!({
                "type": "content_block_start",
                "index": 0,
                "content_block": {"type": "thinking", "thinking": "", "signature": ""},
            })),
            event(&json!({
                "type": "content_block_delta",
                "index": 0,
                "delta": {"type": "thinking_delta", "thinking": ""},
            })),
            event(&json!({"type": "ping"})),
            event(&json!({"type": "an_event_from_the_future", "text": "x"})),
            text_block(1, &[r#"{"plan": "p", "#, r#""cuts": []}"#]),
        );
        let (advice, events, received) = advise(200, reply("end_turn", &blocks)).await;
        let advice = advice.unwrap();
        assert_eq!(advice.answer, json!({"plan": "p", "cuts": []}));
        assert_eq!(advice.model, "claude-haiku-5-5");
        assert_eq!(
            advice.usage,
            TokenUsage {
                tokens_in: 12_000,
                tokens_out: 1_500
            },
            "the tokens read come with the start, the tokens written with the end"
        );
        assert_eq!(
            events,
            [
                CallEvent::Sent,
                CallEvent::Text(r#"{"plan": "p", "#.to_owned()),
                CallEvent::Text(r#""cuts": []}"#.to_owned()),
            ],
            "only the answer's text is reported, in the pieces it came in"
        );

        assert!(
            received.head.starts_with("post /v1/messages http/1.1\r\n"),
            "{}",
            received.head
        );
        assert!(received.head.contains("\r\nx-api-key: test-key\r\n"));
        assert!(
            received
                .head
                .contains("\r\nanthropic-version: 2023-06-01\r\n")
        );
        assert!(
            received
                .head
                .contains("\r\ncontent-type: application/json\r\n")
        );
        assert_eq!(
            received.body,
            json!({
                "model": "claude-haiku-5-5",
                "max_tokens": 8_000,
                "stream": true,
                "system": [{
                    "type": "text",
                    "text": "You help.",
                    "cache_control": {"type": "ephemeral"},
                }],
                "messages": [{"role": "user", "content": "Which cards?"}],
                "output_config": {
                    "effort": "low",
                    "format": {"type": "json_schema", "schema": request().schema},
                },
            })
        );
    }

    #[tokio::test]
    async fn a_refusal_a_cut_off_answer_and_a_schema_failure_are_failed_runs_that_keep_their_usage()
    {
        for (stop_reason, expected) in [
            ("refusal", NoAnswer::Refused),
            ("max_tokens", NoAnswer::CutOff),
            ("schema_enforcement_failed", NoAnswer::SchemaMismatch),
            ("pause_turn", NoAnswer::Stopped("pause_turn".to_owned())),
        ] {
            let body = reply(
                stop_reason,
                &text_block(0, &[r#"{"plan": "p", "cuts": []}"#]),
            );
            let (advice, _, _) = advise(200, body).await;
            let Err(AdvisorError::NoAnswer { reason, usage }) = advice else {
                panic!("{stop_reason}: {advice:?}");
            };
            assert_eq!(reason, expected);
            assert_eq!(usage.tokens_out, 1_500);
        }
    }

    #[tokio::test]
    async fn a_stream_that_ends_early_or_carries_an_error_is_broken_and_keeps_what_arrived() {
        let half = r#"{"plan": "p", "cuts": [{"card": 1}"#;
        let cut_short = format!("{}{}", started(), text_block(0, &[half]));
        let overloaded = format!(
            "{cut_short}{}",
            event(&json!({
                "type": "error",
                "error": {"type": "overloaded_error", "message": "Overloaded"},
            }))
        );
        for (body, why) in [
            (cut_short, "it ended before the message did"),
            (overloaded, "overloaded_error: Overloaded"),
        ] {
            let (advice, events, _) = advise(200, body).await;
            let Err(AdvisorError::NoAnswer { reason, usage }) = advice else {
                panic!("{why}: {advice:?}");
            };
            assert_eq!(reason, NoAnswer::StreamBroke(why.to_owned()));
            assert_eq!(usage.tokens_in, 12_000, "the tokens read were counted");
            assert_eq!(
                events,
                [CallEvent::Sent, CallEvent::Text(half.to_owned())],
                "what arrived was reported"
            );
        }
    }

    /// What one call answered with `body` told its meter.
    async fn metered(body: String) -> TokenUsage {
        let (url, server) = serve(200, body).await;
        let adapter = Anthropic::at(url, "test-key".to_owned());
        let (events, _reported) = tokio::sync::mpsc::unbounded_channel();
        let meter = Arc::new(Meter::default());
        let _answer = adapter
            .advise_metered(request(), events, Arc::clone(&meter))
            .await;
        server.await.unwrap();
        meter.used()
    }

    #[tokio::test]
    async fn a_broken_streams_meter_counts_what_arrived_until_the_api_counts_it() {
        let usage = |tokens_out| TokenUsage {
            tokens_in: 12_000,
            tokens_out,
        };
        assert_eq!(metered(started()).await, usage(1), "the API's first count");
        let text = text_block(0, &["12345", "67890"]);
        assert_eq!(
            metered(format!("{}{text}", started())).await,
            usage(1 + 5),
            "ten bytes on top of it"
        );
        let thinking = [
            json!({"type": "thinking_delta", "thinking": "1234"}),
            json!({"type": "signature_delta", "signature": "123456"}),
        ]
        .map(|delta| event(&json!({"type": "content_block_delta", "index": 0, "delta": delta})))
        .concat();
        assert_eq!(
            metered(format!("{}{thinking}{text}", started())).await,
            usage(1 + 10),
            "thinking is written too"
        );
        let counted = event(&json!({
            "type": "message_delta",
            "delta": {"stop_reason": "end_turn"},
            "usage": {"output_tokens": 700},
        }));
        assert_eq!(
            metered(format!("{}{text}{counted}", started())).await,
            usage(700),
            "the API's own count takes the place of ours"
        );
    }

    #[tokio::test]
    async fn text_that_is_not_json_no_text_and_an_error_status_fail_too() {
        let two_blocks = format!(
            "{}{}",
            text_block(0, &[r#"{"plan": "p", "cuts": []}"#]),
            text_block(1, &["Here are your cuts:"])
        );
        for blocks in [two_blocks, String::new()] {
            let (advice, _, _) = advise(200, reply("end_turn", &blocks)).await;
            assert!(
                matches!(
                    advice,
                    Err(AdvisorError::NoAnswer {
                        reason: NoAnswer::NotJson,
                        ..
                    })
                ),
                "the last text block is the answer: {advice:?}"
            );
        }

        let error = json!({
            "type": "error",
            "error": {"type": "authentication_error", "message": "invalid x-api-key"},
        });
        let (advice, events, _) = advise(401, error.to_string()).await;
        let Err(AdvisorError::Call(error)) = advice else {
            panic!("{advice:?}");
        };
        let said = format!("{error:#}");
        assert!(
            said.contains("401") && said.contains("authentication_error"),
            "{said}"
        );
        assert!(!said.contains("test-key"), "{said}");
        assert_eq!(events, [CallEvent::Sent]);
    }

    #[test]
    fn event_data_comes_out_whole_however_the_bytes_are_cut() {
        let stream = "event: a\r\ndata: {\"n\": 1}\r\n\r\n: a comment\n\ndata:two\ndata: lines\n\nevent: unfinished\ndata: {";
        let mut whole = EventData::default();
        let expected = ["{\"n\": 1}", "two\nlines"];
        assert_eq!(whole.feed(stream.as_bytes()), expected);
        for at in 0..stream.len() {
            let mut cut = EventData::default();
            let (head, tail) = stream.as_bytes().split_at(at);
            let mut data = cut.feed(head);
            data.extend(cut.feed(tail));
            assert_eq!(data, expected, "cut at byte {at}");
        }
    }

    #[tokio::test]
    async fn an_unreachable_service_is_a_failed_call() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        let adapter = Anthropic::at(url, "test-key".to_owned());
        let (events, _reported) = tokio::sync::mpsc::unbounded_channel();
        let advice = adapter.advise(request(), events).await;
        assert!(matches!(advice, Err(AdvisorError::Call(_))), "{advice:?}");
    }

    #[test]
    fn the_debug_output_shows_no_key() {
        let adapter = Anthropic::new("test-key".to_owned());
        let debug = format!("{adapter:?}");
        assert!(
            debug.contains("api.anthropic.com") && !debug.contains("test-key"),
            "{debug}"
        );
    }

    #[test]
    fn thinking_is_turned_off_only_on_a_model_that_takes_it() {
        let field = |model: &str, thinking: Thinking| {
            let body = MessagesRequest {
                model,
                max_tokens: 1,
                stream: true,
                system: [SystemBlock {
                    r#type: "text",
                    text: "s",
                    cache_control: CacheControl {
                        r#type: "ephemeral",
                    },
                }],
                messages: [UserMessage {
                    role: "user",
                    content: "u",
                }],
                thinking: thinking_field(model, thinking),
                output_config: OutputConfig {
                    effort: "low",
                    format: OutputFormat {
                        r#type: "json_schema",
                        schema: &json!({}),
                    },
                },
            };
            let sent = serde_json::to_value(&body).unwrap();
            assert_eq!(sent["output_config"]["effort"], json!("low"), "{model}");
            sent.get("thinking").cloned()
        };
        assert_eq!(
            field("claude-haiku-5-5", Thinking::Off),
            Some(json!({"type": "disabled"}))
        );
        assert_eq!(field("claude-haiku-5-5", Thinking::Unset), None);
        for always_thinks in ["claude-sonnet-5-6", "claude-opus-5-6", "some-new-model"] {
            assert_eq!(field(always_thinks, Thinking::Off), None, "{always_thinks}");
            assert_eq!(
                field(always_thinks, Thinking::Unset),
                None,
                "{always_thinks}"
            );
        }
    }

    #[test]
    fn only_a_reply_about_the_accounts_own_standing_refuses_the_account() {
        let credit = r#"{"type":"error","error":{"type":"invalid_request_error","message":"Your credit balance is too low to access the Anthropic API."}}"#;
        for (status, body) in [(401, ""), (402, ""), (403, ""), (400, credit)] {
            assert!(refuses_the_account(status, body), "{status} {body}");
        }
        let bad_request =
            r#"{"type":"error","error":{"type":"invalid_request_error","message":"max_tokens"}}"#;
        for (status, body) in [
            (400, bad_request),
            (404, ""),
            (429, ""),
            (500, ""),
            (529, ""),
        ] {
            assert!(!refuses_the_account(status, body), "{status} {body}");
        }
    }

    #[tokio::test]
    async fn a_refused_account_is_told_apart_from_a_call_that_broke() {
        let credit = json!({
            "type": "error",
            "error": {
                "type": "invalid_request_error",
                "message": "Your credit balance is too low to access the Anthropic API.",
            },
        });
        for (status, body) in [(401, json!({})), (403, json!({})), (400, credit)] {
            let (advice, _, _) = advise(status, body.to_string()).await;
            let error = advice.unwrap_err();
            assert!(error.is_provider_refusal(), "{status}: {error:?}");
        }
        for status in [429, 500, 529] {
            let (advice, _, _) = advise(status, json!({}).to_string()).await;
            let error = advice.unwrap_err();
            assert!(!error.is_provider_refusal(), "{status}: {error:?}");
        }
    }
}
