//! Position-aware read-only Rust language-server queries.
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Completion,
    Hover,
    Definition,
    Symbols,
}

impl Kind {
    pub fn method(self) -> &'static str {
        match self {
            Self::Completion => "textDocument/completion",
            Self::Hover => "textDocument/hover",
            Self::Definition => "textDocument/definition",
            Self::Symbols => "workspace/symbol",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Completion => "Completion",
            Self::Hover => "Type / hover",
            Self::Definition => "Definition",
            Self::Symbols => "Workspace symbols",
        }
    }
}

pub struct Query {
    pub kind: Kind,
    pub line: usize,
    pub column: usize,
    pub symbol: String,
}

// UI coordinates are one-based Unicode scalar positions, not byte offsets.
// LSP defaults to UTF-16 code units (and we explicitly negotiate UTF-16).
pub fn position(text: &str, line: usize, column: usize) -> Option<Value> {
    let line_index = line.checked_sub(1)?;
    let count = column.checked_sub(1)?;
    let source = text.split('\n').nth(line_index)?;
    let source = source.strip_suffix('\r').unwrap_or(source);
    if count > source.chars().count() {
        return None;
    }
    let character: usize = source.chars().take(count).map(char::len_utf16).sum();
    Some(json!({"line": line_index, "character": character}))
}

impl Query {
    pub fn params(&self, document: Option<&(String, String)>) -> Result<Value, String> {
        if self.kind == Kind::Symbols {
            if self.symbol.len() > 256 {
                return Err("Symbol search exceeds 256 bytes".into());
            }
            return Ok(json!({"query": self.symbol}));
        }
        let (uri, text) = document.ok_or("Connect with a Rust source file first")?;
        let pos =
            position(text, self.line, self.column).ok_or("Position outside source snapshot")?;
        let mut params = json!({"textDocument": {"uri": uri}, "position": pos});
        if self.kind == Kind::Completion {
            params["context"] = json!({"triggerKind": 1});
        }
        Ok(params)
    }
}

fn bounded(value: &str, n: usize) -> String {
    value.chars().take(n).collect()
}

fn location(value: &Value) -> String {
    let uri = value["uri"]
        .as_str()
        .or(value["targetUri"].as_str())
        .unwrap_or("Unknown location");
    let range = value
        .get("range")
        .or(value.get("targetSelectionRange"))
        .or(value.get("targetRange"));
    let start = range.map(|r| &r["start"]).unwrap_or(&Value::Null);
    let line = start["line"].as_u64().unwrap_or(0).saturating_add(1);
    let col = start["character"].as_u64().unwrap_or(0).saturating_add(1);
    format!("{}:{}:{} (UTF-16 column)", bounded(uri, 1024), line, col)
}

pub fn display(kind: Kind, result: &Value) -> String {
    if result.is_null() {
        return "No results".into();
    }
    match kind {
        Kind::Completion => {
            let items = result.as_array().or_else(|| result["items"].as_array());
            let Some(items) = items else {
                return "Invalid completion result".into();
            };
            let mut lines = vec![format!("{} suggestions (first 100)", items.len())];
            for item in items.iter().take(100) {
                let label = bounded(item["label"].as_str().unwrap_or(""), 256);
                let detail = bounded(item["detail"].as_str().unwrap_or(""), 256);
                lines.push(format!("{label}  {detail}"));
            }
            lines.join("\n")
        }
        Kind::Hover => {
            let contents = &result["contents"];
            let show = |v: &Value| bounded(v.as_str().or(v["value"].as_str()).unwrap_or(""), 4096);
            if let Some(items) = contents.as_array() {
                items
                    .iter()
                    .take(16)
                    .map(show)
                    .collect::<Vec<_>>()
                    .join("\n\n")
            } else {
                show(contents)
            }
        }
        Kind::Definition | Kind::Symbols => {
            let items = result.as_array();
            let single = [result.clone()];
            let values = items.map(Vec::as_slice).unwrap_or(&single);
            let mut lines = vec![format!("{} locations (first 100)", values.len())];
            for v in values.iter().take(100) {
                let loc = v.get("location").unwrap_or(v);
                let name = bounded(v["name"].as_str().unwrap_or(""), 256);
                lines.push(format!("{name} {}", location(loc)));
            }
            lines.join("\n")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unicode_positions_and_line_ends() {
        assert_eq!(
            position("a😀б\r\n", 1, 3),
            Some(json!({"line":0,"character":3}))
        );
        assert_eq!(
            position("a😀б\r\n", 1, 4),
            Some(json!({"line":0,"character":4}))
        );
        assert_eq!(
            position("a😀б\r\n", 2, 1),
            Some(json!({"line":1,"character":0}))
        );
        assert!(position("a", 1, 3).is_none());
        assert!(position("a", 0, 1).is_none());
    }

    #[test]
    fn handles_completion_and_definition_variants() {
        let list = json!({"items":[{"label":"Vec","detail":"struct"}]});
        assert!(display(Kind::Completion, &list).contains("Vec"));
        let link = json!([{"targetUri":"file:///x.rs","targetSelectionRange":{"start":{"line":2,"character":4}}}]);
        assert!(display(Kind::Definition, &link).contains("x.rs:3:5"));
        assert_eq!(display(Kind::Hover, &Value::Null), "No results");
    }
}
