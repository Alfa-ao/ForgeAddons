use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone)]
pub struct Element {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Element>,
    pub text: String
}

fn unescape(value: &str) -> String {
    let mut result = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(start) = rest.find('&') {
        result.push_str(&rest[..start]);
        let tail = &rest[start..];
        match tail.find(';') {
            Some(end) => {
                let entity = &tail[1..end];
                let decoded = match entity {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    _ => None
                };
                match decoded {
                    Some(ch) => result.push(ch),
                    None => {
                        if let Some(hex) = entity.strip_prefix("#x") {
                            match u32::from_str_radix(hex, 16).ok().and_then(char::from_u32) {
                                Some(ch) => result.push(ch),
                                None => result.push_str(&tail[..=end])
                            }
                        } else if let Some(dec) = entity.strip_prefix('#') {
                            match dec.parse::<u32>().ok().and_then(char::from_u32) {
                                Some(ch) => result.push(ch),
                                None => result.push_str(&tail[..=end])
                            }
                        } else {
                            result.push_str(&tail[..=end]);
                        }
                    }
                }
                rest = &tail[end + 1..];
            }
            None => {
                result.push_str(tail);
                rest = "";
            }
        }
    }
    result.push_str(rest);
    result
}

fn escape_text(value: &str) -> String {
    value.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn escape_attr(value: &str) -> String {
    escape_text(value).replace('"', "&quot;")
}

fn element_from(start: &BytesStart) -> AppResult<Element> {
    let name = String::from_utf8_lossy(start.name().as_ref()).into_owned();
    let mut attrs = Vec::new();
    for item in start.attributes() {
        let attr = item.map_err(|error| AppError::Message(format!("Атрибут XML: {error}")))?;
        let key = String::from_utf8_lossy(attr.key.as_ref()).into_owned();
        let value = unescape(&String::from_utf8_lossy(&attr.value));
        attrs.push((key, value));
    }
    Ok(Element { name, attrs, children: Vec::new(), text: String::new() })
}

pub fn parse(text: &str) -> AppResult<Element> {
    let clean = text.trim_start_matches('\u{feff}');
    let mut reader = Reader::from_str(clean);
    let mut stack: Vec<Element> = Vec::new();
    let mut root: Option<Element> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(start)) => stack.push(element_from(&start)?),
            Ok(Event::Empty(start)) => {
                let node = element_from(&start)?;
                match stack.last_mut() {
                    Some(parent) => parent.children.push(node),
                    None => root = Some(node)
                }
            }
            Ok(Event::End(_)) => {
                let node = stack
                    .pop()
                    .ok_or_else(|| AppError::Message("Некорректная структура XML".into()))?;
                match stack.last_mut() {
                    Some(parent) => parent.children.push(node),
                    None => root = Some(node)
                }
            }
            Ok(Event::Text(text)) => {
                if let Some(current) = stack.last_mut() {
                    let raw = String::from_utf8_lossy(text.as_ref()).into_owned();
                    let decoded = unescape(&raw);
                    let trimmed = decoded.trim();
                    if !trimmed.is_empty() {
                        current.text.push_str(trimmed);
                    }
                }
            }
            Ok(Event::CData(text)) => {
                if let Some(current) = stack.last_mut() {
                    current.text.push_str(&String::from_utf8_lossy(text.as_ref()));
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => return Err(AppError::Message(format!("Разбор XML: {error}")))
        }
    }
    root.ok_or_else(|| AppError::Message("XML без корневого узла".into()))
}

impl Element {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            attrs: Vec::new(),
            children: Vec::new(),
            text: String::new()
        }
    }

    pub fn ensure_child(&mut self, name: &str) -> &mut Element {
        if let Some(index) = self.children.iter().position(|item| item.name == name) {
            return &mut self.children[index];
        }
        self.children.push(Element::new(name));
        let last = self.children.len() - 1;
        &mut self.children[last]
    }

    pub fn remove_child(&mut self, name: &str) {
        self.children.retain(|item| item.name != name);
    }

    pub fn set_child_text(&mut self, name: &str, value: &str) {
        let node = self.ensure_child(name);
        node.children.clear();
        node.text = value.to_string();
    }

    pub fn set_attr(&mut self, name: &str, value: &str) {
        match self.attrs.iter_mut().find(|(key, _)| key == name) {
            Some(slot) => slot.1 = value.to_string(),
            None => self.attrs.push((name.into(), value.into()))
        }
    }

    pub fn write(&self, out: &mut String, depth: usize) {
        let pad = "    ".repeat(depth);
        out.push_str(&pad);
        out.push('<');
        out.push_str(&self.name);
        for (key, value) in &self.attrs {
            out.push(' ');
            out.push_str(key);
            out.push_str("=\"");
            out.push_str(&escape_attr(value));
            out.push('"');
        }
        if self.children.is_empty() && self.text.is_empty() {
            out.push_str(" />\n");
            return;
        }
        out.push('>');
        if self.children.is_empty() {
            out.push_str(&escape_text(&self.text));
        } else {
            out.push('\n');
            for child in &self.children {
                child.write(out, depth + 1);
            }
            out.push_str(&pad);
        }
        out.push_str("</");
        out.push_str(&self.name);
        out.push_str(">\n");
    }
}

pub fn document(root: &Element) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    root.write(&mut out, 0);
    out
}