use std::path::Path;

// Profiles\game.version: длина строки на offset 8, ASCII на offset 12
pub fn read(root: &Path) -> Option<String> {
    let path = root.join("Profiles").join("game.version");
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() < 13 {
        return None;
    }
    let length = bytes[8] as usize;
    if length == 0 || bytes.len() < 12 + length {
        return None;
    }
    let slice = &bytes[12..12 + length];
    if slice.iter().any(|byte| *byte == 0 || !byte.is_ascii()) {
        return None;
    }
    let text = String::from_utf8(slice.to_vec()).ok()?;
    let clean = text.trim().to_string();
    if clean.is_empty() {
        None
    } else {
        Some(clean)
    }
}