//! Anthropic adapter: implements [`DeckAdvisor`] over the Claude Messages API.

use std::time::Duration;

use anthropic::Client;
use anthropic::types::messages::{
    CacheControl, EffortLevel, JsonOutputFormat, Message, MessageCreateParams, MessageParam,
    OutputConfig, StopReason, TextBlockParam, Usage,
};
use anyhow::Context;

use crate::domain::tune::models::TokenUsage;
use crate::domain::tune::ports::{
    Advice, AdviseFuture, AdvisorError, AdvisorRequest, DeckAdvisor, NoAnswer,
};

/// Most tokens one answer may take, thinking included. A Cuts answer is about 1,500.
const MAX_TOKENS: i64 = 16_000;

/// How long one call may take, retries included. Under the server's own 30 second request
/// limit; a run takes about ten.
const CALL_TIMEOUT: Duration = Duration::from_secs(25);

/// Times a failed call is sent again. One, so a slow first try still leaves room for a second
/// inside [`CALL_TIMEOUT`].
const MAX_RETRIES: u32 = 1;

/// The Claude Messages API, asked for one schema-shaped answer per call at medium effort.
///
/// Construct once: the inner client is a connection pool. Its `Debug` output never shows the
/// key.
#[derive(Clone)]
pub struct Anthropic {
    client: Client,
    model: String,
}

impl std::fmt::Debug for Anthropic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Anthropic")
            .field("model", &self.model)
            .finish_non_exhaustive()
    }
}

impl Anthropic {
    /// The adapter asking `model` with `api_key`.
    ///
    /// # Errors
    ///
    /// Fails when the key can't be sent as a header.
    pub fn new(api_key: &str, model: String) -> anyhow::Result<Self> {
        let client = Client::builder()
            .api_key(api_key)
            .total_timeout(CALL_TIMEOUT)
            .max_retries(MAX_RETRIES)
            .build()
            .context("building the Anthropic client")?;
        Ok(Self::over(client, model))
    }

    /// The adapter asking `model` through `client`.
    #[must_use]
    pub fn over(client: Client, model: String) -> Self {
        Self { client, model }
    }

    /// Sends one request and reads its answer.
    async fn ask(&self, request: AdvisorRequest) -> Result<Advice, AdvisorError> {
        let system = TextBlockParam::new(request.system).cache_control(CacheControl::ephemeral());
        let params = MessageCreateParams::new(
            self.model.as_str(),
            [MessageParam::user(request.user)],
            MAX_TOKENS,
        )
        .system([system])
        .output_config(
            OutputConfig::new()
                .effort(EffortLevel::Medium)
                .format(JsonOutputFormat::new(request.schema)),
        );
        let message = self
            .client
            .messages()
            .create(params)
            .await
            .map_err(|e| AdvisorError::Call(e.into()))?;
        read(&message)
    }
}

impl DeckAdvisor for Anthropic {
    fn advise(&self, request: AdvisorRequest) -> AdviseFuture<'_> {
        Box::pin(self.ask(request))
    }
}

/// The answer in `message`: its JSON text when the model finished its turn, and why not
/// otherwise. The tokens are counted either way.
fn read(message: &Message) -> Result<Advice, AdvisorError> {
    let usage = token_usage(&message.usage);
    let no_answer = |reason: NoAnswer| AdvisorError::NoAnswer { reason, usage };
    match &message.stop_reason {
        Some(StopReason::EndTurn) => {}
        Some(StopReason::Refusal) => return Err(no_answer(NoAnswer::Refused)),
        Some(StopReason::MaxTokens | StopReason::ModelContextWindowExceeded) => {
            return Err(no_answer(NoAnswer::CutOff));
        }
        Some(StopReason::SchemaEnforcementFailed) => {
            return Err(no_answer(NoAnswer::SchemaMismatch));
        }
        Some(other) => return Err(no_answer(NoAnswer::Stopped(other.as_str().to_owned()))),
        None => return Err(no_answer(NoAnswer::Stopped("no stop reason".to_owned()))),
    }
    let answer = serde_json::from_str(&message.text()).map_err(|_| no_answer(NoAnswer::NotJson))?;
    Ok(Advice {
        answer,
        model: message.model.as_str().to_owned(),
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
    use anthropic::transport::mock::MockHttpClient;
    use serde_json::{Value, json};

    use super::*;

    fn reply(stop_reason: &str, text: &str) -> String {
        json!({
            "id": "msg_test",
            "type": "message",
            "role": "assistant",
            "model": "claude-haiku-5-5",
            "content": [{"type": "text", "text": text}],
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

    fn adapter(api: &MockHttpClient) -> Anthropic {
        let client = Client::builder()
            .api_key("test-key")
            .http_client(api.clone())
            .max_retries(0)
            .build()
            .unwrap();
        Anthropic::over(client, "claude-haiku-5-5".to_owned())
    }

    fn request() -> AdvisorRequest {
        AdvisorRequest {
            system: "You help.".to_owned(),
            user: "Which cards?".to_owned(),
            schema: json!({"type": "object", "properties": {}, "additionalProperties": false}),
        }
    }

    #[tokio::test]
    async fn a_finished_turn_is_parsed_and_the_request_asks_for_the_schema_at_medium_effort() {
        let api = MockHttpClient::new();
        api.push_json(200, reply("end_turn", r#"{"plan": "p", "cuts": []}"#));
        let advice = adapter(&api).advise(request()).await.unwrap();
        assert_eq!(advice.answer, json!({"plan": "p", "cuts": []}));
        assert_eq!(advice.model, "claude-haiku-5-5");
        assert_eq!(
            advice.usage,
            TokenUsage {
                tokens_in: 12_000,
                tokens_out: 1_500
            }
        );

        let sent: Value = api.last_request().json();
        assert_eq!(sent["model"], "claude-haiku-5-5");
        assert_eq!(sent["output_config"]["effort"], "medium");
        assert_eq!(sent["output_config"]["format"]["type"], "json_schema");
        assert_eq!(sent["output_config"]["format"]["schema"], request().schema);
        assert_eq!(sent["system"][0]["text"], "You help.");
        assert_eq!(sent["system"][0]["cache_control"]["type"], "ephemeral");
        assert_eq!(sent["messages"][0]["role"], "user");
        assert_eq!(api.requests().len(), 1);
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
            let api = MockHttpClient::new();
            api.push_json(200, reply(stop_reason, r#"{"plan": "p", "cuts": []}"#));
            let error = adapter(&api).advise(request()).await.unwrap_err();
            let AdvisorError::NoAnswer { reason, usage } = error else {
                panic!("{stop_reason}: {error:?}");
            };
            assert_eq!(reason, expected);
            assert_eq!(usage.tokens_out, 1_500);
        }
    }

    #[tokio::test]
    async fn text_that_is_not_json_and_an_error_status_fail_too() {
        let api = MockHttpClient::new();
        api.push_json(200, reply("end_turn", "Here are your cuts:"));
        let error = adapter(&api).advise(request()).await.unwrap_err();
        assert!(matches!(
            error,
            AdvisorError::NoAnswer {
                reason: NoAnswer::NotJson,
                ..
            }
        ));

        api.push_json(
            401,
            json!({"type": "error", "error": {"type": "authentication_error", "message": "invalid x-api-key"}})
                .to_string(),
        );
        let error = adapter(&api).advise(request()).await.unwrap_err();
        assert!(matches!(error, AdvisorError::Call(_)), "{error:?}");
    }

    #[test]
    fn the_debug_output_names_the_model_and_no_key() {
        let debug = format!("{:?}", adapter(&MockHttpClient::new()));
        assert!(
            debug.contains("claude-haiku-5-5") && !debug.contains("test-key"),
            "{debug}"
        );
    }
}
