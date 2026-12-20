use thiserror::Error;

#[derive(Debug, Error)]
pub enum VirgoError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("SQLite error: {0}")]
    Db(#[from] rusqlite::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("YAML error: {0}")]
    Yaml(#[from] serde_yaml::Error),

    #[error("ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),

    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("Validation failed with {0} issue(s)")]
    Validation(usize),

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("Rule violation: {0}")]
    RuleViolation(String),

    #[error("AI provider error: {0}")]
    AiProvider(String),

    #[error("Image generation error: {0}")]
    ImageGen(String),
}
