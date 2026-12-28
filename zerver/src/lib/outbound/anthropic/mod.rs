//! Anthropic adapter: implements [`DeckAdvisor`] over the Claude Messages API.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::domain::tune::models::TokenUsage;
use crate::domain::tune::ports::{
    Advice, AdviseFuture, AdvisorError, AdvisorRequest, DeckAdvisor, NoAnswer,
};

/// Where the Messages API lives.
const API_URL: &str = "https://api.anthropic.com";

/// The API version every request names.
const API_VERSION: &str = "2023-06-01";

/// Most tokens one answer may take, thinking included. A Cuts answer is about 1,500.
const MAX_TOKENS: u32 = 16_000;

/// How long one call may take. Under the server's own 30 second request limit; a call takes
/// about ten.
const CALL_TIMEOUT: Duration = Duration::from_secs(25);

/// Most of an error reply's body kept for the log.
const ERROR_BODY_CHARS: usize = 500;

/// A Messages request for one schema-shaped answer.
#[derive(Debug, Serialize)]
struct MessagesRequest<'request> {
    model: &'request str,
    max_tokens: u32,
    system: [SystemBlock<'request>; 1],
    messages: [UserMessage<'request>; 1],
    output_config: OutputConfig<'request>,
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

/// The parts of a Messages reply this adapter reads.
#[derive(Debug, Deserialize)]
struct MessagesReply {
    model: String,
    stop_reason: Option<String>,
    #[serde(default)]
    content: Vec<ContentBlock>,
    usage: Usage,
}

/// One block of the reply. Only text blocks carry `text`.
#[derive(Debug, Deserialize)]
struct ContentBlock {
    r#type: String,
    #[serde(default)]
    text: Option<String>,
}

/// The tokens a call is billed for.
#[derive(Debug, Deserialize)]
#[expect(
    clippy::struct_field_names,
    reason = "the fields carry the API's own names"
)]
struct Usage {
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    output_tokens: u64,
    #[serde(default)]
    cache_creation_input_tokens: Option<u64>,
    #[serde(default)]
    cache_read_input_tokens: Option<u64>,
}

/// The Claude Messages API, asked for one schema-shaped answer per call at medium effort.
///
/// Construct once: the inner client is a connection pool. Its `Debug` output never shows the
/// key.
#[derive(Clone)]
pub struct Anthropic {
    client: reqwest::Client,
    api_key: String,
    model: String,
    base_url: String,
}

impl std::fmt::Debug for Anthropic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Anthropic")
            .field("model", &self.model)
            .field("base_url", &self.base_url)
            .finish_non_exhaustive()
    }
}

impl Anthropic {
    /// The adapter asking `model` with `api_key`.
    #[must_use]
    pub fn new(api_key: String, model: String) -> Self {
        Self::at(API_URL.to_owned(), api_key, model)
    }

    /// The adapter asking `model` at `base_url`, which stands in for the API's address.
    #[must_use]
    pub fn at(base_url: String, api_key: String, model: String) -> Self {
        Self {
            client: reqwest::Client::new(),
            api_key,
            model,
            base_url,
        }
    }

    /// Sends one request and reads its answer.
    async fn ask(&self, request: AdvisorRequest) -> Result<Advice, AdvisorError> {
        let body = MessagesRequest {
            model: &self.model,
            max_tokens: MAX_TOKENS,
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
            output_config: OutputConfig {
                effort: "medium",
                format: OutputFormat {
                    r#type: "json_schema",
                    schema: &request.schema,
                },
            },
        };
        let response = self
            .client
            .post(format!("{}/v1/messages", self.base_url))
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", API_VERSION)
            .json(&body)
            .timeout(CALL_TIMEOUT)
            .send()
            .await
            .map_err(|e| AdvisorError::Call(anyhow::Error::new(e.without_url())))?;
        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            let body: String = body.chars().take(ERROR_BODY_CHARS).collect();
            return Err(AdvisorError::Call(anyhow::anyhow!(
                "the Messages API answered {status}: {body}"
            )));
        }
        let reply: MessagesReply = response
            .json()
            .await
            .map_err(|e| AdvisorError::Call(anyhow::Error::new(e.without_url())))?;
        read(reply)
    }
}

impl DeckAdvisor for Anthropic {
    fn advise(&self, request: AdvisorRequest) -> AdviseFuture<'_> {
        Box::pin(self.ask(request))
    }
}

/// The answer in `reply`: the JSON in its last text block when the model finished its turn,
/// and why not otherwise. The tokens are counted either way.
fn read(reply: MessagesReply) -> Result<Advice, AdvisorError> {
    let usage = token_usage(&reply.usage);
    let no_answer = |reason: NoAnswer| AdvisorError::NoAnswer { reason, usage };
    match reply.stop_reason.as_deref() {
        Some("end_turn") => {}
        Some("refusal") => return Err(no_answer(NoAnswer::Refused)),
        Some("max_tokens" | "model_context_window_exceeded") => {
            return Err(no_answer(NoAnswer::CutOff));
        }
        Some("schema_enforcement_failed") => return Err(no_answer(NoAnswer::SchemaMismatch)),
        Some(other) => return Err(no_answer(NoAnswer::Stopped(other.to_owned()))),
        None => return Err(no_answer(NoAnswer::Stopped("no stop reason".to_owned()))),
    }
    let answer = reply
        .content
        .iter()
        .rev()
        .find(|block| block.r#type == "text")
        .and_then(|block| block.text.as_deref())
        .and_then(|text| serde_json::from_str(text).ok())
        .ok_or_else(|| no_answer(NoAnswer::NotJson))?;
    Ok(Advice {
        answer,
        model: reply.model,
        usage,
    })
}

/// The tokens a call read and wrote. Cache writes and reads count as tokens read.
fn token_usage(usage: &Usage) -> TokenUsage {
    let read = usage
        .input_tokens
        .saturating_add(usage.cache_creation_input_tokens.unwrap_or(0))
        .saturating_add(usage.cache_read_input_tokens.unwrap_or(0));
    TokenUsage {
        tokens_in: u32::try_from(read).unwrap_or(u32::MAX),
        tokens_out: u32::try_from(usage.output_tokens).unwrap_or(u32::MAX),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use tokio::task::JoinHandle;

    use super::*;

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
                "HTTP/1.1 {status} X\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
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

    fn reply(stop_reason: &str, content: &Value) -> String {
        json!({
            "id": "msg_test",
            "type": "message",
            "role": "assistant",
            "model": "claude-haiku-5-5",
            "content": content,
            "stop_reason": stop_reason,
            "stop_sequence": null,
            "usage": {
                "input_tokens": 100,
                "cache_creation_input_tokens": 900,
                "cache_read_input_tokens": 11_000,
                "output_tokens": 1_500,
            },
        })
        .to_string()
    }

    fn text(text: &str) -> Value {
        json!([{"type": "text", "text": text}])
    }

    fn request() -> AdvisorRequest {
        AdvisorRequest {
            system: "You help.".to_owned(),
            user: "Which cards?".to_owned(),
            schema: json!({"type": "object", "properties": {}, "additionalProperties": false}),
        }
    }

    async fn advise(status: u16, body: String) -> (Result<Advice, AdvisorError>, Received) {
        let (url, server) = serve(status, body).await;
        let adapter = Anthropic::at(url, "test-key".to_owned(), "claude-haiku-5-5".to_owned());
        let advice = adapter.advise(request()).await;
        (advice, server.await.unwrap())
    }

    #[tokio::test]
    async fn a_finished_turn_is_parsed_and_the_request_asks_for_the_schema_at_medium_effort() {
        let content = json!([
            {"type": "thinking", "thinking": "", "signature": "s"},
            {"type": "text", "text": "not the answer"},
            {"type": "text", "text": r#"{"plan": "p", "cuts": []}"#},
        ]);
        let (advice, received) = advise(200, reply("end_turn", &content)).await;
        let advice = advice.unwrap();
        assert_eq!(
            advice.answer,
            json!({"plan": "p", "cuts": []}),
            "the last text block"
        );
        assert_eq!(advice.model, "claude-haiku-5-5");
        assert_eq!(
            advice.usage,
            TokenUsage {
                tokens_in: 12_000,
                tokens_out: 1_500
            }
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
                "max_tokens": 16_000,
                "system": [{
                    "type": "text",
                    "text": "You help.",
                    "cache_control": {"type": "ephemeral"},
                }],
                "messages": [{"role": "user", "content": "Which cards?"}],
                "output_config": {
                    "effort": "medium",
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
            let body = reply(stop_reason, &text(r#"{"plan": "p", "cuts": []}"#));
            let (advice, _) = advise(200, body).await;
            let Err(AdvisorError::NoAnswer { reason, usage }) = advice else {
                panic!("{stop_reason}: {advice:?}");
            };
            assert_eq!(reason, expected);
            assert_eq!(usage.tokens_out, 1_500);
        }
    }

    #[tokio::test]
    async fn text_that_is_not_json_no_text_and_an_error_status_fail_too() {
        for content in [text("Here are your cuts:"), json!([])] {
            let (advice, _) = advise(200, reply("end_turn", &content)).await;
            assert!(
                matches!(
                    advice,
                    Err(AdvisorError::NoAnswer {
                        reason: NoAnswer::NotJson,
                        ..
                    })
                ),
                "{advice:?}"
            );
        }

        let error = json!({
            "type": "error",
            "error": {"type": "authentication_error", "message": "invalid x-api-key"},
        });
        let (advice, _) = advise(401, error.to_string()).await;
        let Err(AdvisorError::Call(error)) = advice else {
            panic!("{advice:?}");
        };
        let said = format!("{error:#}");
        assert!(
            said.contains("401") && said.contains("authentication_error"),
            "{said}"
        );
        assert!(!said.contains("test-key"), "{said}");
    }

    #[tokio::test]
    async fn an_unreachable_service_is_a_failed_call() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        let adapter = Anthropic::at(url, "test-key".to_owned(), "m".to_owned());
        let advice = adapter.advise(request()).await;
        assert!(matches!(advice, Err(AdvisorError::Call(_))), "{advice:?}");
    }

    #[test]
    fn the_debug_output_names_the_model_and_no_key() {
        let adapter = Anthropic::new("test-key".to_owned(), "claude-haiku-5-5".to_owned());
        let debug = format!("{adapter:?}");
        assert!(
            debug.contains("claude-haiku-5-5") && !debug.contains("test-key"),
            "{debug}"
        );
    }
}
