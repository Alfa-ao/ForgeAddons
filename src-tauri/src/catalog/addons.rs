use crate::config;
use crate::error::AppResult;
use crate::github::assets;
use crate::github::client::{Freshness, GithubClient};
use crate::github::releases::{self, ReleaseNote};
use crate::jsonx;
use crate::model::catalog::{AddonCard, CatalogEntry};
use crate::install::version;
use super::author::AuthorRepos;
use super::model::{HistoryEntry, SyncIssue};

const IMAGE_LIMIT: usize = 8;
const README_LIMIT: usize = 64 * 1024;
const VERSION_LIMIT: usize = 12;

fn issue(scope: &str, target: &str, message: String) -> SyncIssue {
    SyncIssue { scope: scope.into(), target: target.into(), message }
}

fn version_specs(raw: &[String], target: &str, issues: &mut Vec<SyncIssue>) -> Vec<String> {
    let mut result: Vec<String> = Vec::new();
    for item in raw {
        let clean = item.trim();
        if clean.is_empty() {
            continue;
        }
        if version::valid_spec(clean) {
            if !result.iter().any(|known| known == clean) {
                result.push(clean.to_string());
            }
        } else {
            issues.push(issue("versions", target, format!("некорректное ограничение версии «{clean}», запись пропущена")));
        }
    }
    result
}

fn truncate_chars(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_string();
    }
    let mut result: String = text.chars().take(limit.saturating_sub(1)).collect();
    result.push('…');
    result
}

fn strip_links(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut result = String::new();
    let mut index = 0usize;
    while index < chars.len() {
        if chars[index] == '[' {
            if let Some(close) = (index + 1..chars.len()).find(|&probe| chars[probe] == ']') {
                if close + 1 < chars.len() && chars[close + 1] == '(' {
                    if let Some(end) = (close + 2..chars.len()).find(|&probe| chars[probe] == ')') {
                        result.extend(chars[index + 1..close].iter());
                        index = end + 1;
                        continue;
                    }
                }
            }
        }
        if chars[index] == '*' || chars[index] == '`' {
            index += 1;
            continue;
        }
        result.push(chars[index]);
        index += 1;
    }
    result.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn heading_line(text: &str) -> bool {
    let clean = text.trim_start();
    let hashes = clean.chars().take_while(|ch| *ch == '#').count();
    if hashes == 0 || hashes > 6 {
        return false;
    }
    clean[hashes..].starts_with([' ', '\t'])
}

fn rule_line(text: &str) -> bool {
    let clean = text.trim();
    clean.chars().count() >= 3
        && (clean.chars().all(|ch| ch == '-')
            || clean.chars().all(|ch| ch == '*')
            || clean.chars().all(|ch| ch == '_'))
}

fn bullet_line(text: &str) -> String {
    for marker in ["- ", "* ", "+ "] {
        if let Some(rest) = text.strip_prefix(marker) {
            return format!("• {rest}");
        }
    }
    text.to_string()
}

// Лид README: абзацы после главного заголовка до следующего заголовка любого уровня
fn summarize(readme: &str) -> String {
    let lines: Vec<&str> = readme.lines().collect();
    let mut start = 0usize;
    let mut fenced = false;
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        if heading_line(trimmed) {
            start = index + 1;
            break;
        }
    }
    let mut lead = String::new();
    fenced = false;
    for line in lines.iter().skip(start) {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        if heading_line(trimmed) || rule_line(trimmed) {
            break;
        }
        if trimmed.chars().count() >= 3 && trimmed.chars().all(|ch| ch == '=') {
            continue;
        }
        if trimmed.is_empty() {
            if !lead.is_empty() {
                break;
            }
            continue;
        }
        if trimmed.starts_with('<') || trimmed.starts_with("![") || trimmed.starts_with("[![") {
            continue;
        }
        if trimmed.contains("shields.io") || trimmed.contains("badge") {
            continue;
        }
        lead = strip_links(&bullet_line(trimmed));
        if !lead.is_empty() {
            break;
        }
    }
    truncate_chars(&lead, 600)
}

pub async fn fetch_entries(client: &GithubClient, author: &str, branch: &str) -> AppResult<Vec<CatalogEntry>> {
    let fetched = client.raw(author, author, branch, config::ADDONS_FILE, Freshness::Revalidate).await?;
    let list: Vec<CatalogEntry> = jsonx::parse(&fetched.text())?;
    let mut result: Vec<CatalogEntry> = Vec::new();
    for entry in list {
        if !entry.enable || entry.repository.trim().is_empty() {
            continue;
        }
        let duplicate = result
            .iter()
            .any(|known| known.repository.eq_ignore_ascii_case(entry.repository.trim()));
        if duplicate {
            continue;
        }
        result.push(entry);
    }
    Ok(result)
}

pub async fn build_card(
    client: &GithubClient,
    author: &str,
    repos: &AuthorRepos,
    entry: &CatalogEntry,
    issues: &mut Vec<SyncIssue>
) -> AddonCard {
    let repo = entry.repository.trim().to_string();
    let target = format!("{author}/{repo}");
    let display = if entry.name.trim().is_empty() { repo.clone() } else { entry.name.trim().to_string() };

    let mut card = AddonCard {
        id: AddonCard::make_id(author, &repo),
        owner: author.to_string(),
        repository: repo.clone(),
        display_name: display,
        latest_tag: None,
        versions: Vec::new(),
        manifest_sha: None,
        package_size: 0,
        supported: false,
        image_urls: Vec::new(),
        image_paths: Vec::new(),
        readme: None,
        description: None,
        stars: 0,
        size_bytes: 0,
        size_source: "none".into(),
        updated_at: None,
        license: None,
        api_required: None,
        use_common_scripts: false,
        requires: Default::default(),
        categories: entry.categories.clone(),
        repository_old: entry.repository_old.clone(),
        default_branch: repos.branch.clone(),
        forge_name: None
    };

    // Метрики из батча автора
    match repos.map.get(&repo.to_lowercase()) {
        Some(brief) => {
            card.owner = brief.owner.clone();
            card.repository = brief.name.clone();
            card.id = AddonCard::make_id(&card.owner, &card.repository);
            card.stars = brief.stars;
            card.size_bytes = brief.size_kb.saturating_mul(1024);
            card.size_source = "repo".into();
            card.updated_at = brief.pushed_at.clone();
            card.license = brief.license.clone();
            card.default_branch = brief.default_branch.clone();
        }
        None => issues.push(issue("repo", &target, "Репозиторий не найден в аккаунте автора".into()))
    }

    // Лента релизов даёт список тегов и последний тег без API
    let feed = match releases::feed(client, &card.owner, &card.repository).await {
        Ok(notes) => notes,
        Err(error) => {
            issues.push(issue("releases", &target, error.to_string()));
            Vec::new()
        }
    };
    let specs = version_specs(&entry.versions, &target, issues);
    let mut allowed: Vec<&ReleaseNote> = feed
        .iter()
        .filter(|note| specs.is_empty() || specs.iter().any(|spec| version::tag_matches(&note.tag, spec)))
        .collect();
    // Порядок по старшинству версии, лента.atom сортируется по дате правки релиза
    allowed.sort_by(|left, right| version::order_tags(&right.tag, &left.tag));
    if !specs.is_empty() && !feed.is_empty() && allowed.is_empty() {
        issues.push(issue("versions", &target, format!("ни один релиз не подходит под versions: {}", specs.join(", "))));
    }
    card.versions = allowed.iter().take(VERSION_LIMIT).map(|note| note.tag.clone()).collect();
    card.latest_tag = card.versions.first().cloned();
    if let Some(first) = allowed.first() {
        card.updated_at = first.date.clone().or(card.updated_at.clone());
    }

    // Манифест по точному тегу из ассетов, без редиректа и без API
    if let Some(tag) = &card.latest_tag {
        match assets::fetch(client, &card.owner, &card.repository, Some(tag), Freshness::Ttl(300)).await {
            Ok(remote) => {
                card.supported = true;
                card.manifest_sha = Some(remote.sha256);
                card.forge_name = Some(remote.manifest.name.trim().to_string()).filter(|value| !value.is_empty());
                card.api_required = remote.manifest.require.api.clone();
                card.use_common_scripts = remote.manifest.require.use_common_scripts;
                card.requires = remote.manifest.require.packages.clone();
                if let Some(pack) = remote.manifest.package() {
                    card.package_size = pack.size;
                    if pack.size > 0 {
                        card.size_bytes = pack.size;
                        card.size_source = "package".into();
                    }
                }
            }
            Err(error) => issues.push(issue("forge", &target, error.to_string()))
        }
    }

    // Описание и скриншоты из ветки по умолчанию
    let branch = card.default_branch.clone();
    match client.raw(&card.owner, &card.repository, &branch, "README.md", Freshness::Ttl(300)).await {
        Ok(fetched) => {
            let text = fetched.text();
            let summary = summarize(&text);
            card.description = if summary.is_empty() { None } else { Some(summary) };
            card.readme = Some(truncate_chars(&text, README_LIMIT));
        }
        Err(error) => issues.push(issue("readme", &target, error.to_string()))
    }

    for name in entry.images.iter().take(IMAGE_LIMIT) {
        let clean = name.trim();
        if clean.is_empty() || clean.contains("..") || clean.starts_with('/') {
            continue;
        }
        let url = config::raw_url(&card.owner, &card.repository, &branch, clean);
        match client.raw(&card.owner, &card.repository, &branch, clean, Freshness::Ttl(86400)).await {
            Ok(_) => {
                let cached = client.cached_path(&url);
                match cached {
                    Some(path) => {
                        card.image_urls.push(url);
                        card.image_paths.push(path.to_string_lossy().into_owned());
                    }
                    None => issues.push(issue(
                        "image",
                        &format!("{target}/{clean}"),
                        "Тело ответа не сохранено в кеше".into()
                    ))
                }
            }
            Err(error) => issues.push(issue("image", &format!("{target}/{clean}"), error.to_string()))
        }
    }

    card
}

// История из ленты релизов, без запросов к API
pub async fn history(client: &GithubClient, card: &AddonCard) -> Vec<HistoryEntry> {
    let notes: Vec<ReleaseNote> = releases::feed(client, &card.owner, &card.repository)
        .await
        .unwrap_or_default();
    notes
        .into_iter()
        .filter(|note| card.versions.iter().any(|tag| tag == &note.tag))
        .take(VERSION_LIMIT)
        .map(|note| HistoryEntry {
            tag: note.tag,
            date: note.date,
            name: note.title,
            notes: note.notes,
            readme: None
        })
        .collect()
}