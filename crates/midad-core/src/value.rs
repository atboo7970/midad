//! The values a midad program computes with: `Value` and the shared map key.
//! Kept apart from the interpreter so the bytecode path (`vm`) and the
//! interpreter both depend on it and not on each other.
use std::collections::BTreeMap;
use std::sync::Arc;

/// A map key: a shared string, so a key written once in a program is one
/// allocation however many maps use it.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key(Arc<str>);

impl std::ops::Deref for Key {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}
impl std::borrow::Borrow<str> for Key {
    fn borrow(&self) -> &str {
        &self.0
    }
}
impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&*self.0, f)
    }
}
impl std::fmt::Display for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl From<String> for Key {
    fn from(s: String) -> Key {
        Key(Arc::from(s))
    }
}
impl From<&str> for Key {
    fn from(s: &str) -> Key {
        Key(Arc::from(s))
    }
}
impl Key {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Option(Option<Box<Value>>),
    Res(std::result::Result<Box<Value>, Box<Value>>),
    Int(i64),
    Float(f64),
    Str(String),
    Bool(bool),
    List(Arc<Vec<Value>>),
    Map(Arc<BTreeMap<Key, Value>>),
}

impl Value {
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Null => "null",
            Value::Option(_) => "option",
            Value::Res(_) => "result",
            Value::Int(_) => "int",
            Value::Float(_) => "float",
            Value::Str(_) => "string",
            Value::Bool(_) => "bool",
            Value::List(_) => "list",
            Value::Map(_) => "map",
        }
    }
    /// The JSON text of this value, written straight into one buffer. It is
    /// byte for byte what `self.to_json().to_string()` returns, without building
    /// the intermediate `serde_json::Value` tree (a clone of every string and
    /// key, and one heap node per element), which was most of the cost of
    /// answering with a large body.
    pub fn to_json_string(&self) -> String {
        let mut out = Vec::with_capacity(64);
        self.write_json(&mut out);
        // every byte written is valid UTF-8: literals, digits, and serde_json's escaped strings
        String::from_utf8(out).unwrap_or_default()
    }
    fn write_json(&self, out: &mut Vec<u8>) {
        match self {
            Value::Null => out.extend_from_slice(b"null"),
            Value::Option(o) => match o {
                Some(v) => v.write_json(out),
                None => out.extend_from_slice(b"null"),
            },
            Value::Res(r) => match r {
                Ok(v) | Err(v) => v.write_json(out),
            },
            Value::Int(i) => out.extend_from_slice(i.to_string().as_bytes()),
            // serde_json writes a non-finite float as null and a finite one the same way `to_json` does
            Value::Float(f) => {
                let _ = serde_json::to_writer(&mut *out, f);
            }
            Value::Str(s) => {
                let _ = serde_json::to_writer(&mut *out, s);
            }
            Value::Bool(b) => out.extend_from_slice(if *b { b"true" } else { b"false" }),
            Value::List(l) => {
                out.push(b'[');
                for (i, v) in l.iter().enumerate() {
                    if i > 0 {
                        out.push(b',');
                    }
                    v.write_json(out);
                }
                out.push(b']');
            }
            Value::Map(m) => {
                out.push(b'{');
                for (i, (k, v)) in m.iter().enumerate() {
                    if i > 0 {
                        out.push(b',');
                    }
                    let _ = serde_json::to_writer(&mut *out, k.as_str());
                    out.push(b':');
                    v.write_json(out);
                }
                out.push(b'}');
            }
        }
    }
    pub fn to_json(&self) -> serde_json::Value {
        use serde_json::Value as J;
        match self {
            Value::Null => J::Null,
            Value::Option(o) => match o {
                Some(v) => v.to_json(),
                None => J::Null,
            },
            Value::Res(r) => match r {
                Ok(v) | Err(v) => v.to_json(),
            },
            Value::Int(i) => J::from(*i),
            Value::Float(f) => serde_json::Number::from_f64(*f).map(J::Number).unwrap_or(J::Null),
            Value::Str(s) => J::String(s.clone()),
            Value::Bool(b) => J::Bool(*b),
            Value::List(l) => J::Array(l.iter().map(Value::to_json).collect()),
            Value::Map(m) => J::Object(m.iter().map(|(k, v)| (k.to_string(), v.to_json())).collect()),
        }
    }
    pub fn from_json(j: &serde_json::Value) -> Value {
        use serde_json::Value as J;
        match j {
            // JSON null is the null value, the same one the `null` literal is.
            J::Null => Value::Null,
            J::Bool(b) => Value::Bool(*b),
            J::Number(n) => n.as_i64().map(Value::Int).unwrap_or_else(|| Value::Float(n.as_f64().unwrap_or(0.0))),
            J::String(s) => Value::Str(s.clone()),
            J::Array(a) => Value::List(Arc::new(a.iter().map(Value::from_json).collect())),
            J::Object(o) => Value::Map(Arc::new(o.iter().map(|(k, v)| (Key::from(k.as_str()), Value::from_json(v))).collect())),
        }
    }
    pub fn display(&self) -> String {
        match self {
            Value::Str(s) => s.clone(),
            Value::Null => "null".into(),
            Value::Option(o) => match o {
                Some(v) => format!("Some({})", v.display()),
                None => "None".into(),
            },
            Value::Res(r) => match r {
                Ok(v) => format!("Ok({})", v.display()),
                Err(v) => format!("Err({})", v.display()),
            },
            Value::Int(i) => i.to_string(),
            Value::Float(f) => format!("{f}"),
            Value::Bool(b) => b.to_string(),
            other => other.to_json_string(),
        }
    }
}
