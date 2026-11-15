//! Read the string catalogs.
//!
//! The catalogs are JSON objects. Each key holds an object with a text field.
//! Japanese entries also carry a native-speaker mark. This reader keeps the
//! text. It does not decide whether a native speaker has checked it.

use std::collections::BTreeMap;

use crate::error::{Error, ErrorKind};

#[derive(Debug)]
enum Json {
    String(String),
    Object(BTreeMap<String, Json>),
}

struct Parser<'a> {
    src: &'a str,
    i: usize,
}

pub(crate) fn parse_texts(src: &str) -> Result<BTreeMap<String, String>, Error> {
    let mut parser = Parser { src, i: 0 };
    parser.skip_ws();
    let value = parser.parse_value()?;
    parser.skip_ws();
    if parser.i != src.len() {
        return Err(Error::new(ErrorKind::Json, "json_trail"));
    }
    let Json::Object(map) = value else {
        return Err(Error::new(ErrorKind::Json, "json_shape"));
    };
    let mut texts = BTreeMap::new();
    for (key, entry) in map {
        let Json::Object(fields) = entry else {
            return Err(Error::new(ErrorKind::Json, "json_shape"));
        };
        let Some(Json::String(text)) = fields.get("text") else {
            return Err(Error::new(ErrorKind::Json, "json_shape"));
        };
        if text.trim().is_empty() {
            return Err(Error::new(ErrorKind::Json, "json_blank"));
        }
        texts.insert(key, text.clone());
    }
    Ok(texts)
}

impl<'a> Parser<'a> {
    fn rest(&self) -> &'a str {
        &self.src[self.i..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn bump(&mut self) -> Result<char, Error> {
        let ch = self
            .peek()
            .ok_or_else(|| Error::new(ErrorKind::Json, "json_end"))?;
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

    fn parse_value(&mut self) -> Result<Json, Error> {
        self.skip_ws();
        match self.peek() {
            Some('{') => self.parse_object(),
            Some('"') => Ok(Json::String(self.parse_string()?)),
            Some('[') => Err(Error::new(ErrorKind::Json, "json_array")),
            Some(_) => Err(Error::new(ErrorKind::Json, "json_value")),
            None => Err(Error::new(ErrorKind::Json, "json_end")),
        }
    }

    fn parse_object(&mut self) -> Result<Json, Error> {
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
                    return Err(Error::new(ErrorKind::Json, "json_comma"));
                }
                self.bump()?;
                self.skip_ws();
            }
            if self.peek() != Some('"') {
                return Err(Error::new(ErrorKind::Json, "json_key"));
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.bump()? != ':' {
                return Err(Error::new(ErrorKind::Json, "json_colon"));
            }
            let value = self.parse_value()?;
            if map.insert(key, value).is_some() {
                return Err(Error::new(ErrorKind::Json, "json_dup"));
            }
        }
        Ok(Json::Object(map))
    }

    fn parse_string(&mut self) -> Result<String, Error> {
        if self.bump()? != '"' {
            return Err(Error::new(ErrorKind::Json, "json_string"));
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
                                    return Err(Error::new(ErrorKind::Json, "json_hex"));
                                }
                                hex.push(h);
                            }
                            let code = u32::from_str_radix(&hex, 16)
                                .map_err(|_| Error::new(ErrorKind::Json, "json_hex"))?;
                            let decoded = char::from_u32(code)
                                .ok_or_else(|| Error::new(ErrorKind::Json, "json_hex"))?;
                            out.push(decoded);
                        }
                        _ => return Err(Error::new(ErrorKind::Json, "json_escape")),
                    }
                }
                control if control.is_control() => {
                    return Err(Error::new(ErrorKind::Json, "json_control"));
                }
                other => out.push(other),
            }
        }
    }
}
