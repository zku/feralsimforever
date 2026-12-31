//! Reads Go composite literals (`{ID: 5, Effects: []Effect{{...}}}`) as JSON: wowsims generates its spell data as Go source.
use serde_json::{Map, Value};

pub struct Go<'a> { s: &'a [u8], i: usize }
impl<'a> Go<'a> {
    /// The literal that follows `name = ` in the source.
    pub fn var(src: &'a str, name: &str) -> Result<Value, String> {
        let at = src.find(&format!("var {name} = ")).ok_or_else(|| format!("{name} is not in the file"))?;
        let mut g = Go { s: src.as_bytes(), i: at + name.len() + 7 };
        g.value()
    }
    fn space(&mut self) {
        while self.i < self.s.len() {
            if self.s[self.i].is_ascii_whitespace() { self.i += 1 }
            else if self.s[self.i..].starts_with(b"//") { while self.i < self.s.len() && self.s[self.i] != b'\n' { self.i += 1 } }
            else { break }
        }
    }
    fn peek(&mut self) -> Result<u8, String> { self.space(); self.s.get(self.i).copied().ok_or_else(|| "the file ends in the middle of a value".into()) }
    fn value(&mut self) -> Result<Value, String> {
        match self.peek()? {
            b'{' => return self.composite(),
            b'"' => {
                let a = self.i;
                self.i += 1;
                while *self.s.get(self.i).ok_or("a text without its end")? != b'"' { if self.s[self.i] == b'\\' { self.i += 1 } self.i += 1 }
                self.i += 1;
                let t = std::str::from_utf8(&self.s[a..self.i]).map_err(|e| e.to_string())?;
                return serde_json::from_str(t).map_err(|e| format!("{t}: {e}"));
            }
            _ => {}
        }
        // a type in front of a composite, a number, or a name
        let (a, mut d) = (self.i, 0);
        while let Some(&c) = self.s.get(self.i) {
            match c { b'[' | b'(' => d += 1, b']' | b')' => d -= 1, b'{' | b',' | b'}' | b':' | b'\n' if d == 0 => break, _ => {} }
            self.i += 1;
        }
        let t = std::str::from_utf8(&self.s[a..self.i]).map_err(|e| e.to_string())?.trim();
        if self.s.get(self.i) == Some(&b'{') { return self.composite() }
        if t == "true" || t == "false" { return Ok(Value::Bool(t == "true")) }
        if let Some(h) = t.strip_prefix("0x") { return u64::from_str_radix(h, 16).map(Value::from).map_err(|e| e.to_string()) }
        if let Ok(x) = t.parse::<i64>() { return Ok(x.into()) }
        if let Ok(x) = t.parse::<f64>() { return Ok(x.into()) }
        if t.is_empty() { return Err(format!("nothing where a value should be, at byte {a}")) }
        Ok(Value::from(t.split('|').map(|x| x.trim().rsplit('.').next().unwrap()).collect::<Vec<_>>().join(" | ")))
    }
    fn composite(&mut self) -> Result<Value, String> {
        self.i += 1;
        let (mut list, mut map) = (vec![], Map::new());
        loop {
            match self.peek()? { b'}' => { self.i += 1; return Ok(if map.is_empty() { Value::Array(list) } else { Value::Object(map) }) } b',' => { self.i += 1; continue } _ => {} }
            let k = self.value()?;
            if self.peek()? == b':' { self.i += 1; let v = self.value()?; map.insert(match k { Value::String(s) => s, k => k.to_string() }, v); } else { list.push(k) }
        }
    }
}

#[cfg(test)]
#[test]
fn go_literals() {
    let v = Go::var("package x\nvar a = []Spell{\n\t{ID: 5, Name: \"A \\\"b\\\"\", Mask: [4]uint32{0: 0x10, 2: 7}, T: dbcenums.E_X, // note\n\t\tE: []Effect{{B: -1.5}, {}}},\n\t{ID: 6},\n}\n", "a").unwrap();
    assert_eq!(v, serde_json::json!([{"ID": 5, "Name": "A \"b\"", "Mask": {"0": 16, "2": 7}, "T": "E_X", "E": [{"B": -1.5}, []]}, {"ID": 6}]));
}
