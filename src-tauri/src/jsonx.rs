use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::error::{AppError, AppResult};

// Файлы авторов содержат комментарии и висячие запятые
pub fn sanitize(text: &str) -> String {
    let source = text.trim_start_matches('\u{feff}');
    let mut out = String::with_capacity(source.len());
    let mut chars = source.chars().peekable();
    let mut in_string = false;
    let mut escaped = false;
    while let Some(ch) = chars.next() {
        if in_string {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => {
                in_string = true;
                out.push(ch);
            }
            '/' if chars.peek() == Some(&'/') => {
                for next in chars.by_ref() {
                    if next == '\n' {
                        out.push('\n');
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                while let Some(next) = chars.next() {
                    if next == '*' && chars.peek() == Some(&'/') {
                        chars.next();
                        break;
                    }
                    if next == '\n' {
                        out.push('\n');
                    }
                }
            }
            _ => out.push(ch)
        }
    }
    drop_trailing_commas(&out)
}

fn drop_trailing_commas(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut in_string = false;
    let mut escaped = false;
    let mut index = 0usize;
    while index < chars.len() {
        let ch = chars[index];
        if in_string {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            index += 1;
            continue;
        }
        match ch {
            '"' => {
                in_string = true;
                out.push(ch);
            }
            ',' => {
                let mut next = index + 1;
                while next < chars.len() && chars[next].is_whitespace() {
                    next += 1;
                }
                let closes = next < chars.len() && (chars[next] == '}' || chars[next] == ']');
                if !closes {
                    out.push(ch);
                }
            }
            _ => out.push(ch)
        }
        index += 1;
    }
    out
}

// Ключи и строки без хвостовых пробелов
pub fn tidy(value: &mut Value) {
    match value {
        Value::Object(map) => {
            let entries: Vec<(String, Value)> = std::mem::take(map).into_iter().collect();
            for (key, mut item) in entries {
                tidy(&mut item);
                map.insert(key.trim().to_string(), item);
            }
        }
        Value::Array(items) => {
            for item in items.iter_mut() {
                tidy(item);
            }
        }
        Value::String(text) => *text = text.trim().to_string(),
        _ => {}
    }
}

pub fn parse_tidy<T: DeserializeOwned>(text: &str) -> AppResult<T> {
    let mut value: Value = serde_json::from_str(&sanitize(text))?;
    tidy(&mut value);
    from_value(&value)
}

pub fn parse<T: DeserializeOwned>(text: &str) -> AppResult<T> {
    let value: Value = serde_json::from_str(&sanitize(text))?;
    from_value(&value)
}

// Ошибка с точным путём поля: «ScriptFileRefs», «forge.package.size», «[1].repository»
pub fn from_value<T: DeserializeOwned>(value: &Value) -> AppResult<T> {
    match serde_path_to_error::deserialize(value) {
        Ok(parsed) => Ok(parsed),
        Err(error) => {
            let path = error.path().to_string();
            let detail = humanize(&error.into_inner().to_string());
            if path.is_empty() || path == "." {
                Err(AppError::Message(detail))
            } else {
                Err(AppError::Message(format!("поле «{path}»: {detail}")))
            }
        }
    }
}

fn expected_ru(raw: &str) -> String {
    let clean = raw.trim();
    match clean {
        "a map" | "map" => "ожидался объект { … }".into(),
        "a sequence" | "sequence" => "ожидался массив [ … ]".into(),
        "a string" => "ожидалась строка".into(),
        "a boolean" => "ожидалось значение true/false".into(),
        "f32" | "f64" | "u8" | "u16" | "u32" | "u64" | "i32" | "i64" | "usize" => "ожидалось число".into(),
        _ if clean.starts_with("enum ") => "ожидалась строка с допустимым значением".into(),
        _ => format!("ожидалось: {clean}")
    }
}

fn actual_ru(raw: &str) -> String {
    let clean = raw.trim();
    match clean {
        "null" => "null".into(),
        "map" => "объект".into(),
        "sequence" => "массив".into(),
        "unit value" => "пустое значение".into(),
        _ if clean.starts_with("string ") => format!("строка {}", clean[7..].trim()),
        _ if clean.starts_with("integer ") => format!("число {}", clean[8..].trim().trim_matches('`')),
        _ if clean.starts_with("floating point ") => format!("число {}", clean[15..].trim().trim_matches('`')),
        _ if clean.starts_with("boolean ") => clean[8..].trim().trim_matches('`').to_string(),
        _ => clean.to_string()
    }
}

fn humanize(message: &str) -> String {
    if let Some(rest) = message.strip_prefix("invalid type: ") {
        if let Some((got, want)) = rest.split_once(", expected ") {
            return format!("{}, получено {}", expected_ru(want), actual_ru(got));
        }
    }
    if let Some(rest) = message.strip_prefix("missing field ") {
        return format!("отсутствует обязательное поле «{}»", rest.trim().trim_matches('`'));
    }
    if let Some(rest) = message.strip_prefix("unknown variant ") {
        if let Some((variant, allowed)) = rest.split_once(", expected ") {
            return format!(
                "недопустимое значение «{}», допустимо: {}",
                variant.trim().trim_matches('`'),
                allowed.replace('`', "").replace(" or ", " или ")
            );
        }
    }
    message.to_string()
}