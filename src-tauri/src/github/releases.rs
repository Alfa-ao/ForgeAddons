use crate::error::AppResult;
use crate::github::client::{Freshness, GithubClient};
use crate::xdb::xml;

#[derive(Debug, Clone)]
pub struct ReleaseNote {
    pub tag: String,
    pub title: Option<String>,
    pub date: Option<String>,
    pub notes: Option<String>
}

fn child<'a>(node: &'a xml::Element, name: &str) -> Option<&'a xml::Element> {
    node.children.iter().find(|item| item.name == name)
}

fn text_of(node: &xml::Element, name: &str) -> Option<String> {
    let value = child(node, name)?.text.trim().to_string();
    if value.is_empty() { None } else { Some(value) }
}

// HTML заметок в плоский текст
fn plain(html: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    let mut tag = String::new();
    for ch in html.chars() {
        match ch {
            '<' => {
                inside = true;
                tag.clear();
            }
            '>' if inside => {
                inside = false;
                let name = tag.trim().to_lowercase();
                if name.starts_with("br") || name.starts_with("/p") || name.starts_with("/li")
                    || name.starts_with("/h") || name.starts_with("/tr") || name.starts_with("/div")
                {
                    out.push('\n');
                } else if name == "li" {
                    out.push_str("- ");
                }
            }
            _ if inside => tag.push(ch),
            _ => out.push(ch)
        }
    }
    let mut lines: Vec<String> = Vec::new();
    for line in out.lines() {
        let clean = line.trim();
        if clean.is_empty() {
            if !lines.is_empty() && !lines.last().map(|item| item.is_empty()).unwrap_or(true) {
                lines.push(String::new());
            }
            continue;
        }
        lines.push(clean.to_string());
    }
    lines.join("\n").trim().to_string()
}

pub fn parse(text: &str) -> Vec<ReleaseNote> {
    let Ok(root) = xml::parse(text) else { return Vec::new() };
    let mut result: Vec<ReleaseNote> = Vec::new();
    for entry in root.children.iter().filter(|item| item.name == "entry") {
        let href = child(entry, "link")
            .and_then(|node| node.attrs.iter().find(|(key, _)| key == "href"))
            .map(|(_, value)| value.clone())
            .unwrap_or_default();
        let tag = href.rsplit("/releases/tag/").next().unwrap_or_default().trim().to_string();
        if tag.is_empty() || href == tag {
            continue;
        }
        let notes = text_of(entry, "content").map(|value| plain(&value)).filter(|value| !value.is_empty());
        result.push(ReleaseNote {
            tag,
            title: text_of(entry, "title"),
            date: text_of(entry, "updated"),
            notes
        });
    }
    result
}

pub async fn feed(client: &GithubClient, owner: &str, repo: &str) -> AppResult<Vec<ReleaseNote>> {
    let url = format!("https://github.com/{owner}/{repo}/releases.atom");
    let fetched = client.get(&url, Freshness::Ttl(300), "application/atom+xml", false).await?;
    Ok(parse(&fetched.text()))
}

pub fn tags(notes: &[ReleaseNote]) -> Vec<String> {
    notes.iter().map(|item| item.tag.clone()).collect()
}