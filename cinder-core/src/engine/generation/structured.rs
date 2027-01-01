//! Shared draft, validation, and revision policy for model-generated artifacts.

use std::fmt;

#[derive(Debug)]
pub enum DraftError {
    Provider(String),
    InvalidResponse(String),
    Validation(String),
}

impl DraftError {
    pub fn detail(&self) -> &str {
        match self {
            Self::Provider(detail) | Self::InvalidResponse(detail) | Self::Validation(detail) => {
                detail
            }
        }
    }
}

#[derive(Debug)]
pub struct GenerationError {
    pub attempts: usize,
    pub cause: DraftError,
}

impl fmt::Display for GenerationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.cause.detail())
    }
}

impl std::error::Error for GenerationError {}

#[derive(Clone, Copy)]
pub enum ProviderRetry {
    Never,
    WithinBudget,
}

/// Run one typed generation stage. A rejected draft gives the next attempt
/// actionable feedback; a provider failure never becomes model feedback.
pub fn generate<Draft, Output>(
    max_revisions: usize,
    provider_retry: ProviderRetry,
    mut draft: impl FnMut(Option<&str>) -> Result<Draft, DraftError>,
    validate: impl Fn(Draft) -> Result<Output, DraftError>,
) -> Result<Output, GenerationError> {
    let mut feedback = None;
    let mut attempts = 0;
    loop {
        attempts += 1;
        let cause = match draft(feedback.as_deref()).and_then(&validate) {
            Ok(artifact) => return Ok(artifact),
            Err(cause) => cause,
        };
        if attempts > max_revisions
            || (matches!(cause, DraftError::Provider(_))
                && matches!(provider_retry, ProviderRetry::Never))
        {
            return Err(GenerationError { attempts, cause });
        }
        if !matches!(cause, DraftError::Provider(_)) {
            feedback = Some(cause.detail().to_string());
        }
    }
}

pub(crate) fn revision_prompt(prompt: &str, feedback: Option<&str>) -> String {
    match feedback {
        Some(feedback) => format!(
            "{prompt}\n\nThe previous draft was rejected: {feedback}\nReturn a fresh draft that corrects this problem and follows the original output format."
        ),
        None => prompt.to_string(),
    }
}
