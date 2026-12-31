//! Shared strict bounded JSON visitor for native HTTP and std.json.
pub mod page;
use serde::{
    de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor},
    Deserializer,
};
use serde_json::Value;
use std::fmt;
// Strict recursive JSON decoding before any handler invocation. Reject duplicate
// keys at *every* object, excessive fields/elements, depth and total nodes.
struct Strict<'a> {
    depth: usize,
    left: &'a mut usize,
}
impl<'de> DeserializeSeed<'de> for Strict<'_> {
    type Value = Value;
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<Value, D::Error> {
        if self.depth > 32 || *self.left == 0 {
            return Err(de::Error::custom("JSON structure budget"));
        }
        *self.left -= 1;
        d.deserialize_any(self)
    }
}
impl<'de> Visitor<'de> for Strict<'_> {
    type Value = Value;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("bounded JSON with unique object fields")
    }
    fn visit_bool<E: de::Error>(self, v: bool) -> Result<Value, E> {
        Ok(Value::Bool(v))
    }
    fn visit_i64<E: de::Error>(self, v: i64) -> Result<Value, E> {
        Ok(Value::from(v))
    }
    fn visit_u64<E: de::Error>(self, v: u64) -> Result<Value, E> {
        Ok(Value::from(v))
    }
    fn visit_f64<E: de::Error>(self, v: f64) -> Result<Value, E> {
        serde_json::Number::from_f64(v)
            .map(Value::Number)
            .ok_or_else(|| E::custom("nonfinite JSON number"))
    }
    fn visit_str<E: de::Error>(self, v: &str) -> Result<Value, E> {
        Ok(Value::String(v.to_owned()))
    }
    fn visit_string<E: de::Error>(self, v: String) -> Result<Value, E> {
        Ok(Value::String(v))
    }
    fn visit_unit<E: de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_none<E: de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_seq<S: SeqAccess<'de>>(self, mut seq: S) -> Result<Value, S::Error> {
        let mut out = Vec::new();
        while let Some(v) = seq.next_element_seed(Strict {
            depth: self.depth + 1,
            left: self.left,
        })? {
            if out.len() >= 1024 {
                return Err(de::Error::custom("array element budget"));
            }
            out.push(v);
        }
        Ok(Value::Array(out))
    }
    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Value, M::Error> {
        let mut out = serde_json::Map::new();
        while let Some(k) = map.next_key::<String>()? {
            if out.len() >= 128 || out.contains_key(&k) {
                return Err(de::Error::custom("duplicate or excessive fields"));
            }
            let v = map.next_value_seed(Strict {
                depth: self.depth + 1,
                left: self.left,
            })?;
            out.insert(k, v);
        }
        Ok(Value::Object(out))
    }
}
pub fn strict_value(bytes: &[u8]) -> Option<Value> {
    let mut d = serde_json::Deserializer::from_slice(bytes);
    let mut left = 8192;
    let v = Strict {
        depth: 0,
        left: &mut left,
    }
    .deserialize(&mut d)
    .ok()?;
    d.end().ok()?;
    Some(v)
}
