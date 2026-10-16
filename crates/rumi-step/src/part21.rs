//! ISO 10303-21 reader.

use crate::Error;

/// One parameter of an entity.
#[derive(Debug, Clone, PartialEq)]
pub enum Param {
    /// `$`, an omitted value.
    Null,
    /// `*`, a derived value.
    Star,
    /// An integer.
    Int(i64),
    /// A real.
    Real(f64),
    /// A string, escapes decoded.
    Str(String),
    /// `.NAME.`, also the booleans `.T.` and `.F.`.
    Enum(String),
    /// `#n`.
    Ref(u64),
    /// `(...)`.
    List(Vec<Param>),
    /// `NAME(...)`, a typed value such as `LENGTH_MEASURE(1.)`.
    Typed(String, Vec<Param>),
}

/// One entity of an instance: its name and parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// Entity name, upper case as written.
    pub name: String,
    /// Parameters in order.
    pub params: Vec<Param>,
}

/// `#id = ...;`: a simple instance has one part, a complex instance several.
#[derive(Debug, Clone, PartialEq)]
pub struct Instance {
    /// The instance number.
    pub id: u64,
    /// The parts, in file order.
    pub parts: Vec<Part>,
}

/// A parsed file.
#[derive(Debug, Clone, PartialEq)]
pub struct File {
    /// Header entities (`FILE_NAME`, `FILE_SCHEMA`, ...).
    pub header: Vec<Part>,
    /// Data instances in file order.
    pub instances: Vec<Instance>,
}

/// Parses a Part 21 file.
///
/// Accepted: one `HEADER` and one `DATA` section, simple and complex instances, `/* */` comments, and the string
/// encodings apostrophe doubling, `\\`, `\X\`, `\X2\`...`\X0\` and `\S\` (ADR-0028). An `ANCHOR` or `REFERENCE`
/// section, a second `DATA` section, a repeated instance number, parameter lists nested past 64 levels
/// (`MAX_NESTING`) and anything else outside the grammar is [`Error::Parse`] with the byte offset.
pub fn parse(bytes: &[u8]) -> Result<File, Error> {
    let mut p = Parser {
        b: bytes,
        pos: 0,
        depth: 0,
    };
    p.file()
}

/// The deepest parameter list nesting `parse` accepts. Bounds the recursion; no fixture nests past a few levels.
const MAX_NESTING: usize = 64;

struct Parser<'a> {
    b: &'a [u8],
    pos: usize,
    /// Parameter lists open around the cursor.
    depth: usize,
}

impl Parser<'_> {
    fn err<T>(&self, detail: impl Into<String>) -> Result<T, Error> {
        self.err_at(self.pos, detail)
    }

    fn err_at<T>(&self, offset: usize, detail: impl Into<String>) -> Result<T, Error> {
        Err(Error::Parse {
            offset,
            detail: detail.into(),
        })
    }

    fn peek(&self) -> Option<u8> {
        self.b.get(self.pos).copied()
    }

    /// Skips whitespace and `/* */` comments.
    fn skip(&mut self) -> Result<(), Error> {
        loop {
            match self.peek() {
                Some(c) if c.is_ascii_whitespace() => self.pos += 1,
                Some(b'/') if self.b.get(self.pos + 1) == Some(&b'*') => {
                    let open = self.pos;
                    match self.b[self.pos + 2..].windows(2).position(|w| w == b"*/") {
                        Some(n) => self.pos += 2 + n + 2,
                        None => return self.err_at(open, "unterminated comment"),
                    }
                }
                _ => return Ok(()),
            }
        }
    }

    fn expect(&mut self, c: u8) -> Result<(), Error> {
        self.skip()?;
        if self.peek() == Some(c) {
            self.pos += 1;
            Ok(())
        } else {
            self.err(format!("expected `{}`", c as char))
        }
    }

    /// A keyword: letters, digits, `_` and `-`, upper-cased.
    fn keyword(&mut self) -> Result<String, Error> {
        self.skip()?;
        let start = self.pos;
        while matches!(self.peek(), Some(c) if c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
        {
            self.pos += 1;
        }
        if start == self.pos {
            return self.err("expected a keyword");
        }
        // ASCII by the loop above.
        Ok(String::from_utf8_lossy(&self.b[start..self.pos]).to_ascii_uppercase())
    }

    fn section_keyword(&mut self, want: &str) -> Result<(), Error> {
        self.skip()?;
        let at = self.pos;
        let got = self.keyword()?;
        if got == want {
            self.expect(b';')
        } else if got == "ANCHOR" || got == "REFERENCE" {
            self.err_at(at, format!("`{got}` section is not supported"))
        } else {
            self.err_at(at, format!("expected `{want}`, found `{got}`"))
        }
    }

    fn file(&mut self) -> Result<File, Error> {
        self.section_keyword("ISO-10303-21")?;
        self.section_keyword("HEADER")?;
        let mut header = Vec::new();
        loop {
            self.skip()?;
            let at = self.pos;
            let name = self.keyword()?;
            if name == "ENDSEC" {
                self.expect(b';')?;
                break;
            }
            let params = self.params_of(&name, at)?;
            self.expect(b';')?;
            header.push(Part { name, params });
        }
        self.section_keyword("DATA")?;
        let mut instances: Vec<Instance> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        loop {
            self.skip()?;
            if self.peek() == Some(b'#') {
                let at = self.pos;
                let id = self.id()?;
                self.expect(b'=')?;
                let parts = self.instance_body()?;
                self.expect(b';')?;
                if !seen.insert(id) {
                    return self.err_at(at, format!("instance #{id} is defined twice"));
                }
                instances.push(Instance { id, parts });
            } else {
                let at = self.pos;
                let name = self.keyword()?;
                if name != "ENDSEC" {
                    return self.err_at(
                        at,
                        format!("expected an instance or `ENDSEC`, found `{name}`"),
                    );
                }
                self.expect(b';')?;
                break;
            }
        }
        self.skip()?;
        let at = self.pos;
        match self.keyword()?.as_str() {
            "END-ISO-10303-21" => self.expect(b';')?,
            "DATA" | "ANCHOR" | "REFERENCE" | "SIGNATURE" => {
                return self.err_at(at, "a further section is not supported");
            }
            other => {
                return self.err_at(at, format!("expected `END-ISO-10303-21`, found `{other}`"));
            }
        }
        self.skip()?;
        if self.pos != self.b.len() {
            return self.err("trailing bytes after `END-ISO-10303-21;`");
        }
        Ok(File { header, instances })
    }

    fn id(&mut self) -> Result<u64, Error> {
        self.expect(b'#')?;
        let start = self.pos;
        while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
            self.pos += 1;
        }
        match std::str::from_utf8(&self.b[start..self.pos])
            .ok()
            .and_then(|t| t.parse().ok())
        {
            Some(n) => Ok(n),
            None => self.err_at(start, "expected an instance number"),
        }
    }

    fn instance_body(&mut self) -> Result<Vec<Part>, Error> {
        self.skip()?;
        if self.peek() == Some(b'(') {
            self.pos += 1;
            let mut parts = Vec::new();
            loop {
                self.skip()?;
                if self.peek() == Some(b')') {
                    self.pos += 1;
                    break;
                }
                parts.push(self.part()?);
            }
            if parts.is_empty() {
                return self.err("a complex instance has no parts");
            }
            Ok(parts)
        } else {
            Ok(vec![self.part()?])
        }
    }

    fn part(&mut self) -> Result<Part, Error> {
        self.skip()?;
        let at = self.pos;
        let name = self.keyword()?;
        let params = self.params_of(&name, at)?;
        Ok(Part { name, params })
    }

    /// The parenthesised parameter list after an entity name.
    fn params_of(&mut self, name: &str, at: usize) -> Result<Vec<Param>, Error> {
        self.skip()?;
        if self.peek() != Some(b'(') {
            return self.err_at(at, format!("`{name}` has no parameter list"));
        }
        self.list_items()
    }

    /// `( item, item, ... )`, the cursor on the `(`.
    fn list_items(&mut self) -> Result<Vec<Param>, Error> {
        self.expect(b'(')?;
        if self.depth >= MAX_NESTING {
            return self.err_at(
                self.pos - 1,
                format!("parameter lists nest deeper than {MAX_NESTING}"),
            );
        }
        self.depth += 1;
        let items = self.list_body();
        self.depth -= 1;
        items
    }

    /// The items and closing `)` of a list whose `(` is consumed.
    fn list_body(&mut self) -> Result<Vec<Param>, Error> {
        let mut items = Vec::new();
        self.skip()?;
        if self.peek() == Some(b')') {
            self.pos += 1;
            return Ok(items);
        }
        loop {
            items.push(self.param()?);
            self.skip()?;
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b')') => {
                    self.pos += 1;
                    return Ok(items);
                }
                _ => return self.err("expected `,` or `)`"),
            }
        }
    }

    fn param(&mut self) -> Result<Param, Error> {
        self.skip()?;
        match self.peek() {
            Some(b'$') => {
                self.pos += 1;
                Ok(Param::Null)
            }
            Some(b'*') => {
                self.pos += 1;
                Ok(Param::Star)
            }
            Some(b'#') => Ok(Param::Ref(self.id()?)),
            Some(b'\'') => Ok(Param::Str(self.string()?)),
            Some(b'(') => Ok(Param::List(self.list_items()?)),
            Some(b'.') if matches!(self.b.get(self.pos + 1), Some(c) if c.is_ascii_alphabetic() || *c == b'_') =>
            {
                self.pos += 1;
                let start = self.pos;
                while matches!(self.peek(), Some(c) if c.is_ascii_alphanumeric() || c == b'_') {
                    self.pos += 1;
                }
                if self.peek() != Some(b'.') {
                    return self.err("unterminated enumeration");
                }
                let name = String::from_utf8_lossy(&self.b[start..self.pos]).to_ascii_uppercase();
                self.pos += 1;
                Ok(Param::Enum(name))
            }
            Some(c) if c.is_ascii_digit() || matches!(c, b'+' | b'-' | b'.') => self.number(),
            Some(c) if c.is_ascii_alphabetic() => {
                let name = self.keyword()?;
                self.skip()?;
                if self.peek() != Some(b'(') {
                    return self.err(format!("`{name}` is not a parameter"));
                }
                Ok(Param::Typed(name, self.list_items()?))
            }
            _ => self.err("expected a parameter"),
        }
    }

    fn number(&mut self) -> Result<Param, Error> {
        let start = self.pos;
        if matches!(self.peek(), Some(b'+' | b'-')) {
            self.pos += 1;
        }
        let digits = self.pos;
        while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
            self.pos += 1;
        }
        let mut real = false;
        if self.peek() == Some(b'.') {
            real = true;
            self.pos += 1;
            while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                self.pos += 1;
            }
        }
        if self.pos == digits {
            return self.err_at(start, "expected a number");
        }
        if real && matches!(self.peek(), Some(b'E' | b'e')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            let exp = self.pos;
            while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                self.pos += 1;
            }
            if exp == self.pos {
                return self.err_at(start, "exponent has no digits");
            }
        }
        // ASCII by the loops above; Rust's float and integer parsers take the same text.
        let text = String::from_utf8_lossy(&self.b[start..self.pos]).into_owned();
        let parsed = if real {
            text.parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .map(Param::Real)
        } else {
            text.parse::<i64>().ok().map(Param::Int)
        };
        match parsed {
            Some(v) => Ok(v),
            None => self.err_at(start, format!("bad number `{text}`")),
        }
    }

    /// A string, the cursor on its opening apostrophe.
    fn string(&mut self) -> Result<String, Error> {
        let open = self.pos;
        self.pos += 1;
        let mut raw: Vec<u8> = Vec::new();
        loop {
            match self.peek() {
                None => return self.err_at(open, "unterminated string"),
                Some(b'\'') => {
                    self.pos += 1;
                    if self.peek() == Some(b'\'') {
                        raw.push(b'\'');
                        self.pos += 1;
                    } else {
                        break;
                    }
                }
                Some(c) => {
                    raw.push(c);
                    self.pos += 1;
                }
            }
        }
        self.decode(&raw, open)
    }

    /// Decodes the control directives of ISO 10303-21 section 6.4.3 in a string body.
    fn decode(&self, raw: &[u8], open: usize) -> Result<String, Error> {
        let mut out = String::new();
        let mut i = 0;
        let bad = |what: &str| -> Result<String, Error> {
            self.err_at(open, format!("bad string escape: {what}"))
        };
        let hex = |s: &[u8]| -> Option<u32> {
            std::str::from_utf8(s)
                .ok()
                .and_then(|t| u32::from_str_radix(t, 16).ok())
        };
        while i < raw.len() {
            if raw[i] != b'\\' {
                // Plain bytes are UTF-8 text in practice; a stray byte becomes U+FFFD.
                let end = raw[i..]
                    .iter()
                    .position(|&c| c == b'\\')
                    .map_or(raw.len(), |n| i + n);
                out.push_str(&String::from_utf8_lossy(&raw[i..end]));
                i = end;
                continue;
            }
            let rest = &raw[i..];
            if rest.starts_with(b"\\\\") {
                out.push('\\');
                i += 2;
            } else if rest.starts_with(b"\\X\\") {
                match rest.get(3..5).and_then(hex) {
                    Some(v) => out.push(char::from_u32(v).unwrap_or('\u{FFFD}')),
                    None => return bad("\\X\\ needs two hex digits"),
                }
                i += 5;
            } else if rest.starts_with(b"\\X2\\") {
                let body = &rest[4..];
                let Some(end) = body.windows(4).position(|w| w == b"\\X0\\") else {
                    return bad("\\X2\\ without \\X0\\");
                };
                let digits = &body[..end];
                if !digits.len().is_multiple_of(4) {
                    return bad("\\X2\\ takes groups of four hex digits");
                }
                let mut units = Vec::new();
                for g in digits.chunks(4) {
                    match hex(g) {
                        Some(v) => units.push(v as u16),
                        None => return bad("\\X2\\ takes hex digits"),
                    }
                }
                out.push_str(&String::from_utf16_lossy(&units));
                i += 4 + end + 4;
            } else if rest.starts_with(b"\\S\\") {
                match rest.get(3) {
                    Some(&c) if c < 0x80 => out.push(char::from(c + 0x80)),
                    _ => return bad("\\S\\ needs an ASCII character"),
                }
                i += 4;
            } else {
                return bad("unknown directive");
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixture(name: &str) -> Vec<u8> {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/step")
            .join(name);
        std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    /// `grep -c '^#[0-9]* *='`: every instance starts a line with its number and `=`. (A long list may
    /// continue on a line that starts with `#`, so `grep -c '^#'` overcounts the Onshape file.)
    fn instance_lines(bytes: &[u8]) -> usize {
        bytes
            .split(|&b| b == b'\n')
            .filter(|l| {
                let Some(rest) = l.strip_prefix(b"#") else {
                    return false;
                };
                let digits = rest.iter().take_while(|c| c.is_ascii_digit()).count();
                digits > 0 && rest[digits..].trim_ascii_start().starts_with(b"=")
            })
            .count()
    }

    // oracle: spec ISO 10303-21 grammar; fixture `grep -c '^#'` of bar.step
    #[test]
    fn bar_has_its_instance_count() {
        let bytes = fixture("bar.step");
        let file = parse(&bytes).unwrap();
        assert_eq!(file.instances.len(), instance_lines(&bytes));
        let edge = file.instances.iter().find(|i| i.id == 21).unwrap();
        assert_eq!(edge.parts.len(), 1);
        assert_eq!(edge.parts[0].name, "EDGE_CURVE");
        assert_eq!(
            edge.parts[0].params,
            vec![
                Param::Str(String::new()),
                Param::Ref(22),
                Param::Ref(24),
                Param::Ref(26),
                Param::Enum("T".into())
            ]
        );
        let oriented = file.instances.iter().find(|i| i.id == 20).unwrap();
        assert_eq!(oriented.parts[0].params[1], Param::Star);
        let point = file.instances.iter().find(|i| i.id == 12).unwrap();
        assert_eq!(
            point.parts[0].params[1],
            Param::List(vec![Param::Real(0.0), Param::Real(0.0), Param::Real(0.0)])
        );
        assert_eq!(
            file.header
                .iter()
                .filter(|p| p.name == "FILE_SCHEMA")
                .count(),
            1
        );
    }

    // oracle: spec ISO 10303-21 grammar (complex instance: `( A() B() )`); fixture bar.step #42
    #[test]
    fn complex_instance_lists_its_parts() {
        let file = parse(&fixture("bar.step")).unwrap();
        let ctx = file.instances.iter().find(|i| i.id == 42).unwrap();
        let names: Vec<&str> = ctx.parts.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "GEOMETRIC_REPRESENTATION_CONTEXT",
                "PARAMETRIC_REPRESENTATION_CONTEXT",
                "REPRESENTATION_CONTEXT"
            ]
        );
        assert_eq!(ctx.parts[0].params, vec![Param::Int(2)]);
        assert!(ctx.parts[1].params.is_empty());
        assert_eq!(
            ctx.parts[2].params,
            vec![Param::Str("2D SPACE".into()), Param::Str(String::new())]
        );
    }

    // oracle: spec ISO 10303-21 grammar; fixture `grep -c '^#'` of each file
    #[test]
    fn every_fixture_parses_to_its_instance_count() {
        for name in [
            "bar.step",
            "sphere.step",
            "two_slab.step",
            "cutters.step",
            "overlap3.step",
            "triplet.step",
            "Cooke Triplet Barrel Demo.step",
        ] {
            let bytes = fixture(name);
            let file = parse(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(file.instances.len(), instance_lines(&bytes), "{name}");
        }
    }

    fn wrap(data: &str) -> Vec<u8> {
        format!("ISO-10303-21;HEADER;ENDSEC;DATA;{data}ENDSEC;END-ISO-10303-21;").into_bytes()
    }

    fn only_string(text: &str) -> Param {
        let file = parse(&wrap(&format!("#1=E({text});"))).unwrap();
        file.instances[0].parts[0].params[0].clone()
    }

    // oracle: spec ISO 10303-21 section 6.4 (strings), 6.3 (numbers)
    #[test]
    fn strings_numbers_and_typed_values_decode() {
        assert_eq!(only_string("'it''s'"), Param::Str("it's".into()));
        assert_eq!(only_string("'a\\\\b'"), Param::Str("a\\b".into()));
        assert_eq!(only_string("'\\X\\E9'"), Param::Str("\u{e9}".into()));
        assert_eq!(
            only_string("'\\X2\\00E9 4E2D\\X0\\'".replace(' ', "").as_str()),
            Param::Str("\u{e9}\u{4e2d}".into())
        );
        assert_eq!(only_string("'\\S\\i'"), Param::Str("\u{e9}".into()));
        let file = parse(&wrap(
            "#1=E(-12,1.E-07,-.5,+3.25E+2,LENGTH_MEASURE(1.),$,.T.);",
        ))
        .unwrap();
        assert_eq!(
            file.instances[0].parts[0].params,
            vec![
                Param::Int(-12),
                Param::Real(1e-7),
                Param::Real(-0.5),
                Param::Real(325.0),
                Param::Typed("LENGTH_MEASURE".into(), vec![Param::Real(1.0)]),
                Param::Null,
                Param::Enum("T".into()),
            ]
        );
    }

    // oracle: spec ISO 10303-21 / ADR-0028 (outside the subset is an error naming the offset)
    #[test]
    fn outside_the_subset_is_a_parse_error_with_its_offset() {
        let anchor = b"ISO-10303-21;HEADER;ENDSEC;ANCHOR;ENDSEC;END-ISO-10303-21;".to_vec();
        match parse(&anchor) {
            Err(Error::Parse { offset, detail }) => {
                assert_eq!(offset, 27);
                assert!(detail.contains("ANCHOR"), "{detail}");
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            parse(&wrap("#1=E();#1=E();")),
            Err(Error::Parse { .. })
        ));
        assert!(matches!(
            parse(&wrap("#1=E('open);")),
            Err(Error::Parse { .. })
        ));
        assert!(matches!(parse(&wrap("#1=E(#);")), Err(Error::Parse { .. })));
        assert!(matches!(
            parse(b"not step"),
            Err(Error::Parse { offset: 0, .. })
        ));
    }

    // oracle: spec ISO 10303-21 grammar plus the MAX_NESTING bound
    #[test]
    fn deep_nesting_is_a_parse_error() {
        let deep = format!("#1=E({}", "(".repeat(200_000));
        assert!(matches!(parse(&wrap(&deep)), Err(Error::Parse { .. })));
        let ok = format!(
            "#1=E({}{});",
            "(".repeat(MAX_NESTING - 1),
            ")".repeat(MAX_NESTING - 1)
        );
        assert!(parse(&wrap(&ok)).is_ok());
    }
}
