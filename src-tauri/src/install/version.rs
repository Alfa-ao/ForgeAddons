#[derive(Debug, Clone)]
pub struct Version {
    pub segments: Vec<u64>,
    pub pre: Vec<String>
}

impl PartialEq for Version {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == std::cmp::Ordering::Equal
    }
}

impl Eq for Version {}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        let max_len = self.segments.len().max(other.segments.len());
        for index in 0..max_len {
            let left = self.segments.get(index).copied().unwrap_or(0);
            let right = other.segments.get(index).copied().unwrap_or(0);
            match left.cmp(&right) {
                std::cmp::Ordering::Equal => continue,
                order => return order
            }
        }
        match (self.pre.is_empty(), other.pre.is_empty()) {
            (true, true) => std::cmp::Ordering::Equal,
            (true, false) => std::cmp::Ordering::Greater,
            (false, true) => std::cmp::Ordering::Less,
            (false, false) => compare_pre(&self.pre, &other.pre)
        }
    }
}

// Идентификаторы предварительной версии: числа сравниваются как числа, текст лексикографически
fn compare_pre(left: &[String], right: &[String]) -> std::cmp::Ordering {
    for index in 0..left.len().max(right.len()) {
        let Some(a) = left.get(index) else { return std::cmp::Ordering::Less };
        let Some(b) = right.get(index) else { return std::cmp::Ordering::Greater };
        let order = match (a.parse::<u64>().ok(), b.parse::<u64>().ok()) {
            (Some(x), Some(y)) => x.cmp(&y),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => a.to_lowercase().cmp(&b.to_lowercase())
        };
        if order != std::cmp::Ordering::Equal {
            return order;
        }
    }
    std::cmp::Ordering::Equal
}

// Ядро строго числовое, суффикс после дефиса уходит в pre, метаданные после плюса отбрасываются
pub fn parse(value: &str) -> Option<Version> {
    let clean = value.trim().trim_start_matches(['v', 'V']);
    let body = clean.split('+').next().unwrap_or(clean);
    let (core, pre) = match body.split_once('-') {
        Some((left, right)) => (left, right),
        None => (body, "")
    };
    let mut segments: Vec<u64> = Vec::new();
    for part in core.split('.') {
        let digits = part.trim();
        if digits.is_empty() {
            return None;
        }
        segments.push(digits.parse::<u64>().ok()?);
    }
    if segments.is_empty() {
        return None;
    }
    let mut pre_parts: Vec<String> = Vec::new();
    for part in pre.split('.') {
        let clean_part = part.trim();
        if !clean_part.is_empty() {
            pre_parts.push(clean_part.to_string());
        }
    }
    Some(Version { segments, pre: pre_parts })
}

pub fn is_range(spec: &str) -> bool {
    let clean = spec.trim();
    clean.starts_with('^') || clean.starts_with('~')
}

pub fn is_free(spec: &str) -> bool {
    let clean = spec.trim();
    clean.is_empty() || clean == "*" || clean.eq_ignore_ascii_case("latest")
}

fn upper(base: &Version, op: char) -> Version {
    let mut next = base.segments.clone();
    if next.is_empty() {
        return Version { segments: vec![0], pre: Vec::new() };
    }
    let last = next.len() - 1;
    if op == '~' {
        // Для ~1.2.3 верхняя граница 1.3.0
        if last >= 1 {
            next[last - 1] += 1;
            for index in last..next.len() { next[index] = 0; }
        } else {
            next[0] += 1;
        }
    } else {
        // Для ^1.2.3 верхняя граница 2.0.0
        next[0] += 1;
        for index in 1..next.len() { next[index] = 0; }
    }
    Version { segments: next, pre: Vec::new() }
}

pub fn matches(tag: &str, spec: &str) -> bool {
    let Some(ver) = parse(tag) else { return false };
    let clean = spec.trim();
    if is_free(clean) {
        return true;
    }
    let (op, body) = if is_range(clean) {
        (clean.chars().next().unwrap_or('^'), &clean[1..])
    } else {
        ('=', clean)
    };
    let Some(base) = parse(body) else { return false };
    // Точное ограничение требует совпадения ядра и суффикса
    if op == '=' {
        return ver.cmp(&base) == std::cmp::Ordering::Equal;
    }
    if ver < base {
        return false;
    }
    // Предварительная версия допустима только внутри ядра ограничения с суффиксом
    if !ver.pre.is_empty() && (base.pre.is_empty() || ver.segments != base.segments) {
        return false;
    }
    ver < upper(&base, op)
}

// Максимальный тег под пересечение ограничений
pub fn select(tags: &[String], specs: &[String]) -> Option<String> {
    let mut best: Option<(Version, String)> = None;
    for tag in tags {
        let Some(ver) = parse(tag) else { continue };
        if !specs.iter().all(|spec| matches(tag, spec)) {
            continue;
        }
        match &best {
            Some((current, _)) if *current >= ver => {}
            _ => best = Some((ver, tag.clone()))
        }
    }
    best.map(|(_, tag)| tag)
}

pub fn tag_matches(tag: &str, spec: &str) -> bool {
    let clean = spec.trim();
    if tag.trim().eq_ignore_ascii_case(clean) {
        return true;
    }
    matches(tag, clean)
}

// Старшинство тегов для сортировки витрины, нераспознанные уходят вниз
pub fn order_tags(left: &str, right: &str) -> std::cmp::Ordering {
    match (parse(left), parse(right)) {
        (Some(a), Some(b)) => a.cmp(&b),
        (Some(_), None) => std::cmp::Ordering::Greater,
        (None, Some(_)) => std::cmp::Ordering::Less,
        (None, None) => std::cmp::Ordering::Equal
    }
}

pub fn valid_spec(spec: &str) -> bool {
    let clean = spec.trim();
    if clean.is_empty() {
        return false;
    }
    if is_free(clean) {
        return true;
    }
    let body = if is_range(clean) { &clean[1..] } else { clean };
    parse(body).is_some()
}