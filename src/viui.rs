use pengvin_mod::Utf8;

const LIMIT: usize = 32_768;

/// The host lends the payload for the duration of the callback.
pub(super) unsafe fn captured(payload: Utf8) -> Option<bool> {
    // SAFETY: check the length before borrowing or validating any payload bytes.
    let mut json = Json(unsafe { payload.text(LIMIT)? }.as_bytes());
    json.space();
    json.take(b"{")?;
    let mut focus = None;
    loop {
        json.space();
        let key = json.string()?;
        json.space();
        json.take(b":")?;
        json.space();
        if key == b"cursor_captured" {
            if focus.is_some() {
                return None;
            }
            focus = Some(json.boolean()?);
        } else {
            json.skip_value(0)?;
        }
        json.space();
        if json.take(b"}").is_some() {
            json.space();
            return json.0.is_empty().then_some(focus?);
        }
        json.take(b",")?;
    }
}

// Validate the entire object, including unrelated fields, before changing focus.
struct Json<'a>(&'a [u8]);

impl<'a> Json<'a> {
    fn space(&mut self) {
        while matches!(self.0.first(), Some(b' ' | b'\t' | b'\r' | b'\n')) {
            self.0 = &self.0[1..];
        }
    }

    fn take(&mut self, token: &[u8]) -> Option<()> {
        self.0 = self.0.strip_prefix(token)?;
        Some(())
    }

    fn boolean(&mut self) -> Option<bool> {
        if self.take(b"true").is_some() {
            Some(true)
        } else {
            self.take(b"false").map(|_| false)
        }
    }

    fn string(&mut self) -> Option<&'a [u8]> {
        self.take(b"\"")?;
        let start = self.0;
        loop {
            let (&byte, rest) = self.0.split_first()?;
            self.0 = rest;
            match byte {
                b'"' => return Some(&start[..start.len() - rest.len() - 1]),
                0..=31 => return None,
                b'\\' => {
                    let (&escape, rest) = self.0.split_first()?;
                    self.0 = rest;
                    match escape {
                        b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' => {}
                        b'u' if self.0.get(..4)?.iter().all(u8::is_ascii_hexdigit) => {
                            self.0 = &self.0[4..];
                        }
                        _ => return None,
                    }
                }
                _ => {}
            }
        }
    }

    fn digits(&mut self) -> Option<()> {
        let start = self.0.len();
        while self.0.first().is_some_and(u8::is_ascii_digit) {
            self.0 = &self.0[1..];
        }
        (self.0.len() < start).then_some(())
    }

    fn skip_value(&mut self, depth: u8) -> Option<()> {
        match *self.0.first()? {
            b'"' => self.string().map(drop),
            b'n' => self.take(b"null"),
            b't' | b'f' => self.boolean().map(drop),
            open @ (b'{' | b'[') if depth < 32 => {
                self.0 = &self.0[1..];
                let end = if open == b'{' { b"}" } else { b"]" };
                self.space();
                if self.take(end).is_some() {
                    return Some(());
                }
                loop {
                    if open == b'{' {
                        self.string()?;
                        self.space();
                        self.take(b":")?;
                        self.space();
                    }
                    self.skip_value(depth + 1)?;
                    self.space();
                    if self.take(end).is_some() {
                        return Some(());
                    }
                    self.take(b",")?;
                    self.space();
                }
            }
            _ => {
                self.take(b"-");
                if self.take(b"0").is_none() {
                    self.digits()?;
                }
                if self.take(b".").is_some() {
                    self.digits()?;
                }
                if self.take(b"e").or_else(|| self.take(b"E")).is_some() {
                    self.take(b"+").or_else(|| self.take(b"-"));
                    self.digits()?;
                }
                Some(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Option<bool> {
        unsafe { captured(Utf8::new(text)) }
    }

    #[test]
    fn reads_top_level_boolean() {
        for value in [true, false] {
            assert_eq!(
                parse(&format!(
                    r#"{{"schema":1,"cursor_captured":{value},"focus_owner":null}}"#
                )),
                Some(value)
            );
            assert_eq!(
                parse(&format!(
                    " {{ \"focus_owner\" : \"pause\", \"cursor_captured\" \t: \n{value} }} "
                )),
                Some(value)
            );
        }
    }

    #[test]
    fn ignores_invalid_or_ambiguous_events() {
        for input in [
            r#"{}"#,
            r#"{"nested":{"cursor_captured":true}}"#,
            r#"{"text":"\"cursor_captured\":true"}"#,
            r#"{"cursor_captured":"true"}"#,
            r#"{"cursor_captured":1}"#,
            r#"{"cursor_captured":trueish}"#,
            r#"{"cursor_captured":false"#,
            r#"{"cursor_captured":true,}"#,
            r#"{"cursor_captured":false}x"#,
            r#"{"cursor_captured":false,"cursor_captured":true}"#,
            r#"{"cursor_captured":true,"other":[01]}"#,
            r#"{"cursor_captured":true,"other":"\q"}"#,
        ] {
            assert_eq!(parse(input), None, "{input}");
        }
    }

    #[test]
    fn enforces_payload_limit() {
        let mut input = format!("{:<LIMIT$}", r#"{"cursor_captured":true}"#);
        assert_eq!(parse(&input), Some(true));
        input.push(' ');
        assert_eq!(parse(&input), None);
    }
}
