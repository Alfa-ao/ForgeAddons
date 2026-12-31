use std::collections::{BTreeMap, HashMap, HashSet};
use std::future::Future;
use std::pin::Pin;
use crate::error::{AppError, AppResult};
use crate::forge::{registry::Store, schema};
use crate::github::{assets, client::GithubClient, releases};
use crate::model::forge::{ForgeManifest, ForgePackage};
use crate::model::registry::InstalledPackage;
use super::version;

const MAX_DEPTH: usize = 8;

#[derive(Debug, Clone)]
pub struct Target {
    pub owner: String,
    pub repository: String,
    pub version: Option<String>
}

#[derive(Debug, Clone)]
pub struct PlanNode {
    pub owner: String,
    pub repository: String,
    pub tag: String,
    pub name: String,
    pub version: String,
    pub manifest: ForgeManifest,
    pub manifest_sha: String,
    pub package: ForgePackage,
    pub already: bool
}

impl PlanNode {
    pub fn key(&self) -> String {
        InstalledPackage::key(&self.tag, &self.version)
    }

    pub fn bytes(&self) -> u64 {
        if self.already { 0 } else { self.package.size }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Plan {
    pub addon: Option<PlanNode>,
    pub packages: Vec<PlanNode>,
    pub failed: Vec<String>
}

impl Plan {
    pub fn total_bytes(&self) -> u64 {
        self.addon.as_ref().map(|node| node.bytes()).unwrap_or(0)
            + self.packages.iter().map(|node| node.bytes()).sum::<u64>()
    }

    pub fn step_count(&self) -> u32 {
        let addon = self.addon.as_ref().map(|node| if node.already { 0 } else { 1 }).unwrap_or(0);
        addon + self.packages.iter().filter(|node| !node.already).count() as u32
    }

    // Резолвнутые версии зависимостей для реестра
    pub fn resolved(&self) -> BTreeMap<String, String> {
        self.packages.iter().map(|node| (node.tag.clone(), node.version.clone())).collect()
    }
}

async fn resolve_node(
    client: &GithubClient,
    store: &Store,
    owner: &str,
    repo: &str,
    spec: &str,
    is_addon: bool,
    issues: &mut Vec<String>
) -> AppResult<PlanNode> {
    let remote = if version::is_free(spec) {
        assets::latest(client, owner, repo).await?
    } else if version::is_range(spec) {
        let notes = releases::feed(client, owner, repo).await.unwrap_or_default();
        let picked = version::select(&releases::tags(&notes), &[spec.to_string()])
            .ok_or_else(|| AppError::Message(format!("{owner}/{repo}: нет релиза под {spec}")))?;
        assets::exact(client, owner, repo, &picked).await?
    } else {
        assets::exact(client, owner, repo, spec).await?
    };

    let package = remote
        .manifest
        .package()
        .cloned()
        .ok_or_else(|| AppError::Message(format!(
            "{owner}/{repo}@{}: в манифесте библиотеки отсутствует секция forge.package (не указан архив для скачивания)",
            remote.tag
        )))?;

    if package.digest().is_none() {
        issues.push(format!("{owner}/{repo}@{}: манифест без sha256", remote.tag));
    }

    let tag = format!("{owner}/{repo}");
    let name = schema::folder_name(&remote.manifest, repo);
    
    // Совпадение хеша в реестре плюс наличие файлов на диске
    let record = store.load_packages().ok().and_then(|registry| {
        registry.packages.into_iter().find(|item|
            InstalledPackage::key(&item.tag, &item.version) == InstalledPackage::key(&tag, &remote.tag)
        )
    });
    
    let already = !is_addon
        && record
            .as_ref()
            .map(|item| {
                if item.manifest_sha.as_deref() != Some(remote.sha256.as_str()) {
                    return false;
                }
                let dir = store.package_dir(owner, &item.name, &item.version);
                !item.files.is_empty() && item.files.iter().all(|file| dir.join(file).is_file())
            })
            .unwrap_or(false);

    Ok(PlanNode {
        owner: owner.to_string(),
        repository: repo.to_string(),
        tag,
        name,
        version: remote.tag,
        manifest: remote.manifest,
        manifest_sha: remote.sha256,
        package,
        already
    })
}

type Specs = HashMap<String, Vec<String>>;

fn add_spec(specs: &mut Specs, tag: &str, value: &str) {
    let slot = specs.entry(tag.to_lowercase()).or_default();
    if !slot.iter().any(|item| item == value) {
        slot.push(value.to_string());
    }
}

// Обход в глубину, зависимости попадают в план раньше родителя
fn walk<'a>(
    client: &'a GithubClient,
    store: &'a Store,
    parent: &'a PlanNode,
    depth: usize,
    packages: &'a mut Vec<PlanNode>,
    specs: &'a mut Specs,
    pins: Option<&'a BTreeMap<String, String>>,
    seen: &'a mut HashSet<String>,
    path: &'a mut Vec<String>,
    issues: &'a mut Vec<String>,
    failed: &'a mut Vec<String>
) -> Pin<Box<dyn Future<Output = AppResult<()>> + Send + 'a>> {
    Box::pin(async move {
        if depth > MAX_DEPTH {
            failed.push(format!("{}: превышена глубина зависимостей", parent.tag));
            return Ok(());
        }
        for (tag, spec) in parent.manifest.require.packages.iter() {
            let parts: Vec<&str> = tag.split('/').collect();
            if parts.len() != 2 {
                failed.push(format!("Некорректный тег зависимости: {tag}"));
                continue;
            }
            add_spec(specs, tag, spec);
            let key = tag.to_lowercase();
            if path.iter().any(|item| item.eq_ignore_ascii_case(tag)) {
                failed.push(format!("Цикл зависимостей: {tag}"));
                continue;
            }
            if let Some(index) = packages.iter().position(|node| node.tag.eq_ignore_ascii_case(tag)) {
                let current = packages[index].version.clone();
                let all = specs.get(&key).cloned().unwrap_or_default();
                if all.iter().all(|item| version::matches(&current, item)) {
                    continue;
                }
                let notes = releases::feed(client, parts[0], parts[1]).await.unwrap_or_default();
                let Some(picked) = version::select(&releases::tags(&notes), &all) else {
                    failed.push(format!("{tag}: ограничения {} несовместимы", all.join(", ")));
                    continue;
                };
                packages.remove(index);
                seen.remove(&key);
                let child = match resolve_node(client, store, parts[0], parts[1], &picked, false, issues).await {
                    Ok(node) => node,
                    Err(error) => {
                        failed.push(format!("{tag}@{picked}: {error}"));
                        continue;
                    }
                };
                path.push(child.tag.clone());
                walk(client, store, &child, depth + 1, packages, specs, pins, seen, path, issues, failed).await?;
                path.pop();
                packages.push(child);
                continue;
            }
            if seen.contains(&key) {
                continue;
            }
            seen.insert(key.clone());
            let request = pins
                .and_then(|map| map.iter().find(|(known, _)| known.eq_ignore_ascii_case(tag)))
                .map(|(_, value)| value.clone())
                .unwrap_or_else(|| spec.clone());
            let child = match resolve_node(client, store, parts[0], parts[1], &request, false, issues).await {
                Ok(node) => node,
                Err(error) => {
                    failed.push(format!("{tag}@{request}: {error}"));
                    continue;
                }
            };
            path.push(child.tag.clone());
            walk(client, store, &child, depth + 1, packages, specs, pins, seen, path, issues, failed).await?;
            path.pop();
            packages.push(child);
        }
        Ok(())
    })
}

pub async fn build(
    client: &GithubClient,
    store: &Store,
    target: &Target,
    pins: Option<&BTreeMap<String, String>>,
    issues: &mut Vec<String>
) -> AppResult<Plan> {
    let spec = target.version.clone().unwrap_or_else(|| "latest".into());
    let addon = resolve_node(client, store, &target.owner, &target.repository, &spec, true, issues).await?;
    let mut packages: Vec<PlanNode> = Vec::new();
    let mut specs: Specs = HashMap::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut path: Vec<String> = vec![addon.tag.clone()];
    let mut failed: Vec<String> = Vec::new();
    walk(client, store, &addon, 1, &mut packages, &mut specs, pins, &mut seen, &mut path, issues, &mut failed).await?;
    Ok(Plan { addon: Some(addon), packages, failed })
}