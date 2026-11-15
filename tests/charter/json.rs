//! A small JSON reader for the string catalogs.
//! It accepts objects and strings only. That is the catalog shape.

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Json {
    String(String),
    Object(BTreeMap<String, Json>),
}

struct Parser<'a> {
    src: &'a str,
    i: usize,
}

pub fn parse(src: &str) -> Result<Json, String> {
    let mut parser = Parser { src, i: 0 };
    parser.skip_ws();
    let value = parser.parse_value()?;
    parser.skip_ws();
    if parser.i != src.len() {
        return Err("unexpected trailing JSON".into());
    }
    Ok(value)
}

impl<'a> Parser<'a> {
    fn rest(&self) -> &'a str {
        &self.src[self.i..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn bump(&mut self) -> Result<char, String> {
        let ch = self
            .peek()
            .ok_or_else(|| "unexpected end of JSON".to_string())?;
        self.i += ch.len_utf8();
        Ok(ch)
    }

    fn skip_ws(&mut self) {
        while let Some(ch) = self.peek() {
            if ch.is_whitespace() {
                self.i += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn parse_value(&mut self) -> Result<Json, String> {
        self.skip_ws();
        match self.peek() {
            Some('{') => self.parse_object(),
            Some('"') => Ok(Json::String(self.parse_string()?)),
            Some('[') => Err("JSON arrays are not used in the string catalogs".into()),
            Some(other) => Err(format!("unexpected JSON value starting with {other}")),
            None => Err("unexpected end of JSON".into()),
        }
    }

    fn parse_object(&mut self) -> Result<Json, String> {
        self.bump()?;
        let mut map = BTreeMap::new();
        loop {
            self.skip_ws();
            if self.peek() == Some('}') {
                self.bump()?;
                break;
            }
            if !map.is_empty() {
                if self.peek() != Some(',') {
                    return Err("expected a comma between JSON object fields".into());
                }
                self.bump()?;
                self.skip_ws();
            }
            if self.peek() != Some('"') {
                return Err("expected a JSON object key".into());
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.bump()? != ':' {
                return Err("expected a colon after a JSON key".into());
            }
            let value = self.parse_value()?;
            if map.insert(key.clone(), value).is_some() {
                return Err(format!("duplicate JSON key {key}"));
            }
        }
        Ok(Json::Object(map))
    }

    fn parse_string(&mut self) -> Result<String, String> {
        if self.bump()? != '"' {
            return Err("expected a JSON string".into());
        }
        let mut out = String::new();
        loop {
            let ch = self.bump()?;
            match ch {
                '"' => return Ok(out),
                '\\' => {
                    let esc = self.bump()?;
                    match esc {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        '/' => out.push('/'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        'u' => {
                            let mut hex = String::new();
                            for _ in 0..4 {
                                let h = self.bump()?;
                                if !h.is_ascii_hexdigit() {
                                    return Err("bad JSON unicode escape".into());
                                }
                                hex.push(h);
                            }
                            let code = u32::from_str_radix(&hex, 16)
                                .map_err(|_| "bad JSON unicode escape".to_string())?;
                            let ch = char::from_u32(code)
                                .ok_or_else(|| "bad JSON unicode escape".to_string())?;
                            out.push(ch);
                        }
                        other => return Err(format!("bad JSON escape {other}")),
                    }
                }
                control if control.is_control() => {
                    return Err("raw control character in a JSON string".into());
                }
                other => out.push(other),
            }
        }
    }
}
