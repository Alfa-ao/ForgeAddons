use crate::config;
use crate::error::{AppError, AppResult};
use crate::github::client::{Freshness, GithubClient};
use crate::jsonx;

// Правила имени пользователя GitHub
pub fn valid_login(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 39
        && value.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-')
        && !value.starts_with('-')
        && !value.ends_with('-')
}

pub async fn fetch(client: &GithubClient) -> AppResult<Vec<String>> {
    let fetched = client
        .raw(
            config::CATALOG_OWNER,
            config::CATALOG_REPO,
            config::CATALOG_BRANCH,
            config::REGISTERED_FILE,
            Freshness::Revalidate
        )
        .await?;
    let list: Vec<String> = jsonx::parse(&fetched.text())?;
    let mut result: Vec<String> = Vec::new();
    for item in list {
        let clean = item.trim().to_string();
        if !valid_login(&clean) {
            continue;
        }
        if result.iter().any(|known| known.eq_ignore_ascii_case(&clean)) {
            continue;
        }
        result.push(clean);
    }
    if result.is_empty() {
        return Err(AppError::Message("registered.json не содержит авторов".into()));
    }
    Ok(result)
}