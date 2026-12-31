use std::collections::HashMap;
use serde::Deserialize;
use crate::error::AppResult;
use crate::github::client::{Freshness, GithubClient};

#[derive(Debug, Clone, Deserialize)]
struct OwnerBrief { login: String }

#[derive(Debug, Clone, Deserialize)]
struct LicenseBrief { spdx_id: Option<String> }

#[derive(Debug, Clone, Deserialize)]
struct RepoEntry {
    name: String,
    owner: OwnerBrief,
    #[serde(default)]
    default_branch: String,
    #[serde(default)]
    stargazers_count: u32,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    pushed_at: Option<String>,
    #[serde(default)]
    license: Option<LicenseBrief>,
    #[serde(default)]
    archived: bool
}

#[derive(Debug, Clone)]
pub struct RepoBrief {
    pub owner: String,
    pub name: String,
    pub default_branch: String,
    pub stars: u32,
    pub size_kb: u64,
    pub license: Option<String>,
    pub pushed_at: Option<String>
}

#[derive(Debug, Clone, Default)]
pub struct AuthorRepos {
    pub branch: String,
    pub map: HashMap<String, RepoBrief>
}

// Один API-запрос на автора отдаёт метаданные всех его репозиториев
pub async fn fetch(client: &GithubClient, author: &str) -> AppResult<AuthorRepos> {
    let mut result = AuthorRepos::default();
    let mut page = 1u32;
    loop {
        let url = format!("/users/{author}/repos?per_page=100&type=owner&sort=full_name&page={page}");
        let items: Vec<RepoEntry> = client.api_json(&url, Freshness::Ttl(86400)).await?;
        let count = items.len();
        for item in items {
            if item.archived {
                continue;
            }
            let brief = RepoBrief {
                owner: item.owner.login.clone(),
                name: item.name.clone(),
                default_branch: if item.default_branch.is_empty() { "main".into() } else { item.default_branch },
                stars: item.stargazers_count,
                size_kb: item.size,
                license: item
                    .license
                    .and_then(|value| value.spdx_id)
                    .filter(|value| value != "NOASSERTION"),
                pushed_at: item.pushed_at
            };
            if item.name.eq_ignore_ascii_case(author) && result.branch.is_empty() {
                result.branch = brief.default_branch.clone();
            }
            result.map.insert(item.name.to_lowercase(), brief);
        }
        if count < 100 || page >= 3 {
            break;
        }
        page += 1;
    }
    if result.branch.is_empty() {
        result.branch = "main".into();
    }
    Ok(result)
}