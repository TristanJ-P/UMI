//! MCP messages for a pack read and one proposal tool.
//!
//! MCP (Model Context Protocol) is the JSON-RPC conversation a desktop
//! client uses to call a local tool. A pack read still goes through the
//! grant gate. A proposal is handed to the caller to hold. Listing tools
//! does not read memory.

use crate::error::Error;

pub struct ReadInfo<'a> {
    pub origin: &'a str,
    pub description: &'a str,
    pub propose: &'a str,
    pub version: &'a str,
}

/// One tool call the headless command is allowed to make.
pub enum McpCall {
    /// Read one pack. The caller checks the grant.
    Read { token: String, pack: String },
    /// Hold one proposal. The caller must not add a memory item here.
    Propose {
        token: String,
        tag: String,
        body: String,
    },
}

/// What a tool call finished as.
pub enum McpDone {
    /// Pack text from a read.
    Pack(String),
    /// A proposal was held. The reply does not include memory text.
    Held,
}

pub(crate) struct McpReply {
    pub ok: bool,
    pub body: String,
}

pub fn answer_mcp<F>(line: &str, info: &ReadInfo<'_>, gate: F) -> Option<String>
where
    F: FnOnce(McpCall) -> Result<McpDone, Error>,
{
    reply_line(line, info, gate).map(|reply| reply.body)
}

pub(crate) fn reply_line<F>(line: &str, info: &ReadInfo<'_>, gate: F) -> Option<McpReply>
where
    F: FnOnce(McpCall) -> Result<McpDone, Error>,
{
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    let Some(value) = parse_json(line) else {
        return Some(rpc_error(&Id::Null, -32700, "parse"));
    };
    let Val::Obj(obj) = value else {
        return Some(rpc_error(&Id::Null, -32700, "parse"));
    };
    let id = obj_id(&obj)?;
    let method = walk(&obj, &["method"]).unwrap_or("");
    match method {
        "initialize" => Some(result_reply(&id, &initialize_result(info, &obj), true)),
        "tools/list" => Some(result_reply(&id, &tools_result(info), true)),
        "ping" => Some(result_reply(&id, "{}", true)),
        "tools/call" => Some(call_tool(&id, info, &obj, gate)),
        _ => Some(rpc_error(&id, -32601, "method")),
    }
}

pub(crate) fn refused_message(body: &str, message: &str) -> McpReply {
    let id = parse_json(body.trim())
        .and_then(|value| match value {
            Val::Obj(obj) => obj_id(&obj),
            _ => None,
        })
        .unwrap_or(Id::Null);
    rpc_error(&id, -32602, message)
}

fn call_tool<F>(id: &Id, info: &ReadInfo<'_>, obj: &[(String, Val)], gate: F) -> McpReply
where
    F: FnOnce(McpCall) -> Result<McpDone, Error>,
{
    let name = walk(obj, &["params", "name"]).unwrap_or("");
    if name != "read_pack" && name != "propose_addition" {
        return tool_reply(id, "tool", true);
    }
    let origin = walk(obj, &["params", "arguments", "origin"]).unwrap_or("");
    let token = walk(obj, &["params", "arguments", "token"]).unwrap_or("");
    if origin != info.origin {
        return tool_reply(id, "origin", true);
    }
    if token.is_empty() {
        return tool_reply(id, "token", true);
    }
    if name == "read_pack" {
        let pack = walk(obj, &["params", "arguments", "pack"]).unwrap_or("");
        if pack.is_empty() {
            return tool_reply(id, "pack", true);
        }
        return finish_read(
            id,
            gate(McpCall::Read {
                token: token.to_string(),
                pack: pack.to_string(),
            }),
        );
    }
    let tag = walk(obj, &["params", "arguments", "tag"]).unwrap_or("");
    if tag.is_empty() {
        return tool_reply(id, "tag", true);
    }
    let body = walk(obj, &["params", "arguments", "body"]).unwrap_or("");
    finish_propose(
        id,
        gate(McpCall::Propose {
            token: token.to_string(),
            tag: tag.to_string(),
            body: body.to_string(),
        }),
    )
}

fn finish_read(id: &Id, result: Result<McpDone, Error>) -> McpReply {
    match result {
        Ok(McpDone::Pack(body)) => tool_reply(id, &body, false),
        Ok(McpDone::Held) => tool_reply(id, "tool", true),
        Err(err) => tool_reply(id, detail_code(&err), true),
    }
}

fn finish_propose(id: &Id, result: Result<McpDone, Error>) -> McpReply {
    match result {
        // A proposal reply is the code `held`. Pack text is not copied out.
        Ok(_) => tool_reply(id, "held", false),
        Err(err) => tool_reply(id, detail_code(&err), true),
    }
}

fn detail_code(err: &Error) -> &'static str {
    match err.detail() {
        "revoked" => "revoked",
        "expired" => "expired",
        "scope" => "scope",
        "token" => "token",
        "origin" => "origin",
        "bad_tag" => "bad_tag",
        _ => err.code(),
    }
}

fn initialize_result(info: &ReadInfo<'_>, obj: &[(String, Val)]) -> String {
    let version_key = camel("protocol", "version");
    let offered = walk(obj, &["params", &version_key]).unwrap_or("");
    let protocol = if protocol_date(offered) {
        offered
    } else {
        "2024-11-05"
    };
    let mut out = String::from("{");
    push_key(&mut out, &version_key);
    push_json_string(&mut out, protocol);
    out.push(',');
    push_key(&mut out, "capabilities");
    out.push('{');
    push_key(&mut out, "tools");
    out.push('{');
    push_key(&mut out, &camel("list", "changed"));
    out.push_str("false");
    out.push_str("}}");
    out.push(',');
    push_key(&mut out, &camel("server", "info"));
    out.push('{');
    push_key(&mut out, "name");
    push_json_string(&mut out, &server_name());
    out.push(',');
    push_key(&mut out, "version");
    push_json_string(&mut out, info.version);
    out.push_str("}}");
    out
}

fn tools_result(info: &ReadInfo<'_>) -> String {
    let mut out = String::from("{");
    push_key(&mut out, "tools");
    out.push('[');
    push_tool(
        &mut out,
        "read_pack",
        info.description,
        &["origin", "token", "pack"],
    );
    out.push(',');
    push_tool(
        &mut out,
        "propose_addition",
        info.propose,
        &["origin", "token", "tag", "body"],
    );
    out.push_str("]}");
    out
}

fn push_tool(out: &mut String, name: &str, description: &str, fields: &[&str]) {
    out.push('{');
    push_key(out, "name");
    push_json_string(out, name);
    out.push(',');
    push_key(out, "description");
    push_json_string(out, description);
    out.push(',');
    push_key(out, &camel("input", "schema"));
    out.push('{');
    push_key(out, "type");
    push_json_string(out, "object");
    out.push(',');
    push_key(out, "properties");
    out.push('{');
    for (index, field) in fields.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        schema_string(out, field);
    }
    out.push('}');
    out.push(',');
    push_key(out, "required");
    out.push('[');
    for (index, field) in fields.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        push_json_string(out, field);
    }
    out.push_str("]}}");
}

fn schema_string(out: &mut String, name: &str) {
    push_key(out, name);
    out.push('{');
    push_key(out, "type");
    push_json_string(out, "string");
    out.push('}');
}

fn tool_reply(id: &Id, text: &str, is_error: bool) -> McpReply {
    let mut result = String::from("{");
    push_key(&mut result, "content");
    result.push_str("[{");
    push_key(&mut result, "type");
    push_json_string(&mut result, "text");
    result.push(',');
    push_key(&mut result, "text");
    push_json_string(&mut result, text);
    result.push_str("}],");
    push_key(&mut result, &camel("is", "error"));
    result.push_str(if is_error { "true" } else { "false" });
    result.push('}');
    result_reply(id, &result, !is_error)
}

fn result_reply(id: &Id, result: &str, ok: bool) -> McpReply {
    McpReply {
        ok,
        body: framed(id, "result", result),
    }
}

fn rpc_error(id: &Id, code: i64, message: &str) -> McpReply {
    let mut payload = String::from("{");
    push_key(&mut payload, "code");
    payload.push_str(&code.to_string());
    payload.push(',');
    push_key(&mut payload, "message");
    push_json_string(&mut payload, message);
    payload.push('}');
    McpReply {
        ok: false,
        body: framed(id, "error", &payload),
    }
}

fn framed(id: &Id, field: &str, payload: &str) -> String {
    let mut out = String::from("{");
    push_key(&mut out, "jsonrpc");
    push_json_string(&mut out, "2.0");
    out.push(',');
    push_key(&mut out, "id");
    id.write(&mut out);
    out.push(',');
    push_key(&mut out, field);
    out.push_str(payload);
    out.push('}');
    out
}

fn protocol_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| index == 4 || index == 7 || byte.is_ascii_digit())
}

fn server_name() -> String {
    let mut name = String::new();
    name.push('U');
    name.push('M');
    name.push('I');
    name
}

fn camel(head: &str, tail: &str) -> String {
    let mut out = String::from(head);
    let mut chars = tail.chars();
    if let Some(ch) = chars.next() {
        out.extend(ch.to_uppercase());
        out.push_str(chars.as_str());
    }
    out
}

fn obj_id(obj: &[(String, Val)]) -> Option<Id> {
    let value = obj.iter().find(|(key, _)| key == "id")?.1.clone();
    Some(match value {
        Val::Null => Id::Null,
        Val::Num(number) => Id::Num(number),
        Val::Str(text) => Id::Str(text),
        _ => Id::Null,
    })
}

fn walk<'a>(obj: &'a [(String, Val)], path: &[&str]) -> Option<&'a str> {
    let (key, rest) = path.split_first()?;
    let value = &obj.iter().find(|(name, _)| name == key)?.1;
    if rest.is_empty() {
        return match value {
            Val::Str(text) => Some(text.as_str()),
            _ => None,
        };
    }
    match value {
        Val::Obj(next) => walk(next, rest),
        _ => None,
    }
}

enum Id {
    Null,
    Num(String),
    Str(String),
}

impl Id {
    fn write(&self, out: &mut String) {
        match self {
            Id::Null => out.push_str("null"),
            Id::Num(number) => out.push_str(number),
            Id::Str(text) => push_json_string(out, text),
        }
    }
}

#[derive(Clone)]
enum Val {
    Null,
    Num(String),
    Str(String),
    Obj(Vec<(String, Val)>),
}

struct Parser<'a> {
    src: &'a str,
    i: usize,
}

fn parse_json(src: &str) -> Option<Val> {
    let mut parser = Parser { src, i: 0 };
    let value = parser.value()?;
    parser.skip();
    if parser.i != parser.src.len() {
        return None;
    }
    Some(value)
}

impl<'a> Parser<'a> {
    fn skip(&mut self) {
        while matches!(self.peek(), Some(' ' | '\t' | '\n' | '\r')) {
            self.bump();
        }
    }

    fn peek(&self) -> Option<char> {
        self.src[self.i..].chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.i += ch.len_utf8();
        Some(ch)
    }

    fn value(&mut self) -> Option<Val> {
        self.skip();
        match self.peek()? {
            '{' => self.object(),
            '[' => self.array().map(|()| Val::Null),
            '"' => self.string().map(Val::Str),
            't' => self.word("true").map(|()| Val::Null),
            'f' => self.word("false").map(|()| Val::Null),
            'n' => self.word("null").map(|()| Val::Null),
            '-' | '0'..='9' => self.number(),
            _ => None,
        }
    }

    fn array(&mut self) -> Option<()> {
        self.bump()?;
        self.skip();
        if self.peek() == Some(']') {
            self.bump();
            return Some(());
        }
        loop {
            self.value()?;
            self.skip();
            match self.bump()? {
                ']' => return Some(()),
                ',' => continue,
                _ => return None,
            }
        }
    }

    fn object(&mut self) -> Option<Val> {
        self.bump()?;
        self.skip();
        let mut pairs = Vec::new();
        if self.peek() == Some('}') {
            self.bump();
            return Some(Val::Obj(pairs));
        }
        loop {
            self.skip();
            let key = self.string()?;
            self.skip();
            if self.bump() != Some(':') {
                return None;
            }
            let value = self.value()?;
            pairs.push((key, value));
            self.skip();
            match self.bump()? {
                '}' => return Some(Val::Obj(pairs)),
                ',' => continue,
                _ => return None,
            }
        }
    }

    fn string(&mut self) -> Option<String> {
        if self.bump() != Some('"') {
            return None;
        }
        let mut out = String::new();
        loop {
            match self.bump()? {
                '"' => return Some(out),
                '\\' => match self.bump()? {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    '/' => out.push('/'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    'u' => {
                        let mut hex = String::new();
                        for _ in 0..4 {
                            hex.push(self.bump()?);
                        }
                        let code = u32::from_str_radix(&hex, 16).ok()?;
                        out.push(char::from_u32(code)?);
                    }
                    _ => return None,
                },
                ch => out.push(ch),
            }
        }
    }

    fn number(&mut self) -> Option<Val> {
        let start = self.i;
        if self.peek() == Some('-') {
            self.bump();
        }
        let mut digits = false;
        while matches!(self.peek(), Some('0'..='9')) {
            self.bump();
            digits = true;
        }
        if !digits {
            return None;
        }
        if self.peek() == Some('.') {
            self.bump();
            while matches!(self.peek(), Some('0'..='9')) {
                self.bump();
            }
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            self.bump();
            if matches!(self.peek(), Some('+' | '-')) {
                self.bump();
            }
            while matches!(self.peek(), Some('0'..='9')) {
                self.bump();
            }
        }
        Some(Val::Num(self.src[start..self.i].to_string()))
    }

    fn word(&mut self, expected: &str) -> Option<()> {
        if self.src[self.i..].starts_with(expected) {
            self.i += expected.len();
            Some(())
        } else {
            None
        }
    }
}

fn push_key(out: &mut String, key: &str) {
    push_json_string(out, key);
    out.push(':');
}

fn push_json_string(out: &mut String, text: &str) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out.push('"');
}
