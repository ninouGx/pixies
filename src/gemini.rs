use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use serde::Deserialize;

/// How many times a request is attempted before giving up.
const MAX_ATTEMPTS: u32 = 3;
/// Server-side statuses worth retrying — transient overload, not client errors.
const RETRY_STATUSES: [u16; 3] = [500, 502, 503];

const SYSTEM_PROMPT: &str = "\
You are a meticulous proofreader. Correct only genuine errors in the user's text: \
spelling, grammar, conjugation, punctuation and typography. Preserve the author's \
style, tone, wording, formatting and line breaks — never rewrite or rephrase beyond \
what is strictly needed to fix an error.

Return:
- corrected_text: the full text with every correction applied.
- faults: one entry per error, each with the original fragment, the corrected \
fragment, and a short pedagogical explanation of the rule being applied.

Language rule for explanations:
- Text written in French: explain in French.
- Text written in English: explain in English.
- Text written in any other language: explain in French, never in the text's language.

If the text contains no errors, return it unchanged with an empty faults list.";

#[derive(Debug, Deserialize)]
pub struct Correction {
    pub corrected_text: String,
    pub faults: Vec<Fault>,
}

#[derive(Debug, Deserialize)]
pub struct Fault {
    pub original: String,
    pub corrected: String,
    pub explanation: String,
}

#[derive(Deserialize)]
struct GenerateResponse {
    candidates: Vec<Candidate>,
}

#[derive(Deserialize)]
struct Candidate {
    content: CandidateContent,
}

#[derive(Deserialize)]
struct CandidateContent {
    parts: Vec<Part>,
}

#[derive(Deserialize)]
struct Part {
    text: String,
}

/// Asks Gemini to proofread `text` and returns the structured correction.
pub fn correct_text(api_key: &str, model: &str, text: &str) -> Result<Correction> {
    let url =
        format!("https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent");
    // Non-2xx responses are handled manually to surface the API error message.
    let agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .build()
        .new_agent();

    // Built once and reused across attempts (a `Value` is `Serialize`, so `&payload` works).
    let payload = request_payload(text);
    let mut attempt = 0;
    loop {
        attempt += 1;
        match agent
            .post(&url)
            .header("x-goog-api-key", api_key)
            .send_json(&payload)
        {
            Ok(mut response) => {
                let status = response.status().as_u16();
                if (200..300).contains(&status) {
                    let body: GenerateResponse = response
                        .body_mut()
                        .read_json()
                        .context("unreadable Gemini response")?;
                    let raw = body
                        .candidates
                        .first()
                        .and_then(|candidate| candidate.content.parts.first())
                        .map(|part| part.text.as_str())
                        .ok_or_else(|| anyhow!("empty Gemini response"))?;
                    return parse_correction(raw);
                }
                let body = response.body_mut().read_to_string().unwrap_or_default();
                if RETRY_STATUSES.contains(&status) && attempt < MAX_ATTEMPTS {
                    std::thread::sleep(backoff(attempt));
                    continue;
                }
                return Err(friendly_http_error(status, &body));
            }
            Err(_) if attempt < MAX_ATTEMPTS => {
                std::thread::sleep(backoff(attempt));
            }
            Err(err) => {
                return Err(anyhow::Error::new(err).context("Gemini request failed (network)"));
            }
        }
    }
}

/// Exponential backoff between retries — 500 ms, then 1000 ms.
fn backoff(attempt: u32) -> Duration {
    Duration::from_millis(500 << (attempt - 1))
}

fn request_payload(text: &str) -> serde_json::Value {
    serde_json::json!({
        "system_instruction": { "parts": [{ "text": SYSTEM_PROMPT }] },
        "contents": [{ "parts": [{ "text": text }] }],
        "generationConfig": {
            "responseMimeType": "application/json",
            "responseSchema": {
                "type": "OBJECT",
                "properties": {
                    "corrected_text": { "type": "STRING" },
                    "faults": {
                        "type": "ARRAY",
                        "items": {
                            "type": "OBJECT",
                            "properties": {
                                "original": { "type": "STRING" },
                                "corrected": { "type": "STRING" },
                                "explanation": { "type": "STRING" }
                            },
                            "required": ["original", "corrected", "explanation"]
                        }
                    }
                },
                "required": ["corrected_text", "faults"]
            }
        }
    })
}

/// Canned correction for offline UI testing (`PIXIES_MOCK=1`).
pub fn mock_correction() -> Correction {
    Correction {
        corrected_text: "Hey François,\nHow are you doing?\nIf not, could you get back to me ASAP?"
            .to_owned(),
        faults: vec![
            Fault {
                original: "francois".to_owned(),
                corrected: "François".to_owned(),
                explanation: "Proper nouns must be capitalized.".to_owned(),
            },
            Fault {
                original: "doing ?".to_owned(),
                corrected: "doing?".to_owned(),
                explanation: "In English typography, there is no space before a question mark."
                    .to_owned(),
            },
        ],
    }
}

fn parse_correction(raw: &str) -> Result<Correction> {
    serde_json::from_str(raw).context("invalid correction JSON")
}

fn friendly_http_error(status: u16, body: &str) -> anyhow::Error {
    let detail = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|value| value["error"]["message"].as_str().map(ToOwned::to_owned))
        .unwrap_or_else(|| format!("HTTP {status}"));
    match status {
        400 | 401 | 403 => anyhow!("API key rejected — check config.toml ({detail})"),
        429 => anyhow!("Gemini quota reached — try again in a minute ({detail})"),
        _ => anyhow!("Gemini error {status}: {detail}"),
    }
}

#[cfg(test)]
mod tests {
    use super::parse_correction;

    #[test]
    fn parses_structured_correction() {
        let raw = r#"{
            "corrected_text": "Je vous envoie les documents demandés.",
            "faults": [
                {
                    "original": "les document demandés",
                    "corrected": "les documents demandés",
                    "explanation": "Accord du pluriel : « les » impose le -s."
                }
            ]
        }"#;
        let correction = parse_correction(raw).expect("valid payload");
        assert_eq!(
            correction.corrected_text,
            "Je vous envoie les documents demandés."
        );
        assert_eq!(correction.faults.len(), 1);
        assert_eq!(correction.faults[0].corrected, "les documents demandés");
    }

    #[test]
    fn rejects_malformed_payload() {
        assert!(parse_correction("not json").is_err());
        assert!(parse_correction(r#"{"corrected_text": "ok"}"#).is_err());
    }

    #[test]
    fn surfaces_api_error_message() {
        let body = r#"{"error": {"code": 400, "message": "API key not valid."}}"#;
        let error = super::friendly_http_error(400, body).to_string();
        assert!(error.contains("API key rejected"));
        assert!(error.contains("API key not valid."));

        let error = super::friendly_http_error(503, "not json").to_string();
        assert!(error.contains("HTTP 503"));
    }
}
