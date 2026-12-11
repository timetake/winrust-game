//! Valve KeyValues text (libraryfolders.vdf, appmanifest_*.acf): `"key" "value"` pairs and `"key" { ... }` blocks.

#[derive(Debug, PartialEq)]
pub enum Node {
    Str(String),
    Obj(Vec<(String, Node)>),
}

impl Node {
    /// The first child named `key` (case-insensitive, as Steam itself treats keys).
    pub fn get(&self, key: &str) -> Option<&Node> {
        match self {
            Node::Obj(v) => v.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, n)| n),
            Node::Str(_) => None,
        }
    }

    pub fn str(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            Node::Str(s) => Some(s),
            Node::Obj(_) => None,
        }
    }

    pub fn children(&self) -> &[(String, Node)] {
        match self {
            Node::Obj(v) => v,
            Node::Str(_) => &[],
        }
    }
}

/// Parses the whole text into one object. Malformed input ends the parse early with what was read so far.
pub fn parse(text: &str) -> Node {
    let mut t = Tokens { s: text.as_bytes(), i: 0 };
    Node::Obj(block(&mut t))
}

enum Tok {
    Str(String),
    Open,
    Close,
}

struct Tokens<'a> {
    s: &'a [u8],
    i: usize,
}

impl Tokens<'_> {
    fn next(&mut self) -> Option<Tok> {
        loop {
            while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
                self.i += 1;
            }
            if self.s[self.i..].starts_with(b"//") {
                while self.i < self.s.len() && self.s[self.i] != b'\n' {
                    self.i += 1;
                }
                continue;
            }
            break;
        }
        let c = *self.s.get(self.i)?;
        self.i += 1;
        match c {
            b'{' => Some(Tok::Open),
            b'}' => Some(Tok::Close),
            b'"' => {
                let mut out = Vec::new();
                while let Some(&c) = self.s.get(self.i) {
                    self.i += 1;
                    match c {
                        b'"' => break,
                        b'\\' => {
                            let e = self.s.get(self.i).copied().unwrap_or(b'\\');
                            self.i += 1;
                            out.push(match e {
                                b'n' => b'\n',
                                b't' => b'\t',
                                e => e, // \\ and \" (Steam writes paths as C:\\Games)
                            });
                        }
                        c => out.push(c),
                    }
                }
                Some(Tok::Str(String::from_utf8_lossy(&out).into_owned()))
            }
            _ => {
                // unquoted token, ends at whitespace or a brace
                let start = self.i - 1;
                while self.i < self.s.len() && !self.s[self.i].is_ascii_whitespace() && !b"{}\"".contains(&self.s[self.i]) {
                    self.i += 1;
                }
                Some(Tok::Str(String::from_utf8_lossy(&self.s[start..self.i]).into_owned()))
            }
        }
    }
}

fn block(t: &mut Tokens) -> Vec<(String, Node)> {
    let mut v = Vec::new();
    while let Some(tok) = t.next() {
        let key = match tok {
            Tok::Str(k) => k,
            Tok::Close => break,
            Tok::Open => continue,
        };
        match t.next() {
            Some(Tok::Str(s)) => v.push((key, Node::Str(s))),
            Some(Tok::Open) => v.push((key, Node::Obj(block(t)))),
            Some(Tok::Close) | None => break,
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_and_escapes() {
        let n = parse(
            "// c\n\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t\t\"apps\" { \"228980\" \"1\" }\n\t}\n}\n",
        );
        let lf = n.get("LibraryFolders").unwrap();
        assert_eq!(lf.get("0").unwrap().str("path"), Some(r"C:\Program Files (x86)\Steam"));
        assert_eq!(lf.get("0").unwrap().get("apps").unwrap().str("228980"), Some("1"));
    }

    #[test]
    fn truncated_input_keeps_what_was_read() {
        let n = parse("\"AppState\" { \"appid\" \"10\" \"name\" ");
        assert_eq!(n.get("AppState").unwrap().str("appid"), Some("10"));
    }
}
