//! A small validator for the subset of JSON Schema (OpenAPI 3.1) that utoipa emits: `$ref`, `type`
//! (single or list), `enum`, `const`, `properties`, `required`, `additionalProperties`, `items`,
//! `prefixItems`, `allOf`, `oneOf` (exactly one), `anyOf`, `minimum`, `maximum`.
//!
//! Strict about objects: a property that no schema of the object (all `allOf` parts included)
//! declares is an error, so a field the Rust type serialises but the document omits is caught.

use serde_json::Value;

/// Validates `v` against `schema` in the context of the whole OpenAPI `doc`.
pub fn validate(doc: &Value, schema: &Value, v: &Value) -> Result<(), String> {
    check(doc, schema, v, "$")
}

fn resolve<'a>(doc: &'a Value, s: &'a Value) -> Result<&'a Value, String> {
    let mut cur = s;
    for _ in 0..32 {
        match cur.get("$ref").and_then(Value::as_str) {
            Some(r) => {
                let ptr = r.strip_prefix('#').ok_or_else(|| format!("external ref {r}"))?;
                cur = doc.pointer(ptr).ok_or_else(|| format!("unresolved ref {r}"))?;
            }
            None => return Ok(cur),
        }
    }
    Err("ref cycle".into())
}

fn type_ok(t: &str, v: &Value) -> bool {
    match t {
        "null" => v.is_null(),
        "boolean" => v.is_boolean(),
        "string" => v.is_string(),
        "array" => v.is_array(),
        "object" => v.is_object(),
        "number" => v.is_number(),
        "integer" => v.is_i64() || v.is_u64(),
        _ => false,
    }
}

/// Property names declared by `s` and, recursively, by its `allOf` parts.
fn declared(doc: &Value, s: &Value, out: &mut Vec<String>) -> Result<bool, String> {
    let s = resolve(doc, s)?;
    let mut any = false;
    if let Some(p) = s.get("properties").and_then(Value::as_object) {
        out.extend(p.keys().cloned());
        any = true;
    }
    if s.get("additionalProperties")
        .is_some_and(|a| a != &Value::Bool(false))
    {
        return Ok(false);
    }
    if let Some(parts) = s.get("allOf").and_then(Value::as_array) {
        for p in parts {
            if !declared(doc, p, out)? {
                return Ok(false);
            }
            any = true;
        }
    }
    Ok(any)
}

fn check(doc: &Value, schema: &Value, v: &Value, at: &str) -> Result<(), String> {
    let s = resolve(doc, schema)?;
    if let Some(parts) = s.get("allOf").and_then(Value::as_array) {
        for p in parts {
            check_inner(doc, p, v, at, true)?;
        }
        strict_extras(doc, s, v, at)?;
    }
    check_inner(doc, s, v, at, s.get("allOf").is_some())
}

fn strict_extras(doc: &Value, s: &Value, v: &Value, at: &str) -> Result<(), String> {
    let Some(obj) = v.as_object() else { return Ok(()) };
    let mut names = Vec::new();
    if declared(doc, s, &mut names)? {
        for k in obj.keys() {
            if !names.contains(k) {
                return Err(format!("{at}: property `{k}` is not in the schema"));
            }
        }
    }
    Ok(())
}

fn check_inner(doc: &Value, schema: &Value, v: &Value, at: &str, in_all_of: bool) -> Result<(), String> {
    let s = resolve(doc, schema)?;
    if let Some(t) = s.get("type") {
        let ok = match t {
            Value::String(t) => type_ok(t, v),
            Value::Array(ts) => ts.iter().filter_map(Value::as_str).any(|t| type_ok(t, v)),
            _ => true,
        };
        if !ok {
            return Err(format!("{at}: expected type {t}, got {v}"));
        }
    }
    if let Some(e) = s.get("enum").and_then(Value::as_array)
        && !e.contains(v)
    {
        return Err(format!("{at}: {v} is not one of {}", Value::Array(e.clone())));
    }
    if let Some(c) = s.get("const")
        && c != v
    {
        return Err(format!("{at}: expected {c}, got {v}"));
    }
    if let Some(n) = v.as_f64() {
        if let Some(min) = s.get("minimum").and_then(Value::as_f64)
            && n < min
        {
            return Err(format!("{at}: {n} below minimum {min}"));
        }
        if let Some(max) = s.get("maximum").and_then(Value::as_f64)
            && n > max
        {
            return Err(format!("{at}: {n} above maximum {max}"));
        }
    }
    if let Some(alts) = s.get("oneOf").and_then(Value::as_array) {
        let errs: Vec<String> = alts.iter().filter_map(|a| check(doc, a, v, at).err()).collect();
        let matched = alts.len() - errs.len();
        if matched != 1 {
            return Err(format!(
                "{at}: {matched} oneOf alternatives match ({})",
                errs.join(" | ")
            ));
        }
    }
    if let Some(alts) = s.get("anyOf").and_then(Value::as_array)
        && !alts.iter().any(|a| check(doc, a, v, at).is_ok())
    {
        return Err(format!("{at}: no anyOf alternative matches"));
    }
    if let Some(obj) = v.as_object() {
        if let Some(req) = s.get("required").and_then(Value::as_array) {
            for r in req.iter().filter_map(Value::as_str) {
                if !obj.contains_key(r) {
                    return Err(format!("{at}: missing required `{r}`"));
                }
            }
        }
        let props = s.get("properties").and_then(Value::as_object);
        if let Some(props) = props {
            for (k, sub) in props {
                if let Some(x) = obj.get(k) {
                    check(doc, sub, x, &format!("{at}.{k}"))?;
                }
            }
        }
        match s.get("additionalProperties") {
            Some(Value::Bool(false)) => {
                for k in obj.keys() {
                    if !props.is_some_and(|p| p.contains_key(k)) {
                        return Err(format!("{at}: additional property `{k}`"));
                    }
                }
            }
            Some(sub @ Value::Object(_)) => {
                for (k, x) in obj {
                    if !props.is_some_and(|p| p.contains_key(k)) {
                        check(doc, sub, x, &format!("{at}.{k}"))?;
                    }
                }
            }
            _ => {
                if !in_all_of && s.get("allOf").is_none() {
                    strict_extras(doc, s, v, at)?;
                }
            }
        }
    }
    if let Some(arr) = v.as_array() {
        let prefix = s.get("prefixItems").and_then(Value::as_array);
        for (i, x) in arr.iter().enumerate() {
            let sub = prefix.and_then(|p| p.get(i)).or_else(|| s.get("items"));
            if let Some(sub) = sub
                && sub.is_object()
            {
                check(doc, sub, x, &format!("{at}[{i}]"))?;
            }
        }
    }
    Ok(())
}

#[test]
fn validator_basics() {
    let doc = serde_json::json!({ "components": { "schemas": {
        "A": { "type": "object", "required": ["x"], "properties": { "x": { "type": "integer", "minimum": 0 } } },
        "B": { "allOf": [ { "$ref": "#/components/schemas/A" }, { "type": "object", "properties": { "y": { "type": ["string", "null"] } } } ] },
        "E": { "oneOf": [ { "type": "object", "required": ["type"], "properties": { "type": { "type": "string", "enum": ["a"] } } },
                          { "type": "object", "required": ["type", "n"], "properties": { "type": { "type": "string", "enum": ["b"] }, "n": { "type": "number" } } } ] }
    } } });
    let r = |n: &str| serde_json::json!({ "$ref": format!("#/components/schemas/{n}") });
    assert!(validate(&doc, &r("A"), &serde_json::json!({ "x": 1 })).is_ok());
    assert!(validate(&doc, &r("A"), &serde_json::json!({ "x": -1 })).is_err());
    assert!(validate(&doc, &r("A"), &serde_json::json!({ "x": 1, "z": 2 })).is_err());
    assert!(validate(&doc, &r("B"), &serde_json::json!({ "x": 1, "y": null })).is_ok());
    assert!(validate(&doc, &r("B"), &serde_json::json!({ "x": 1, "q": 0 })).is_err());
    assert!(validate(&doc, &r("E"), &serde_json::json!({ "type": "b", "n": 2.5 })).is_ok());
    assert!(validate(&doc, &r("E"), &serde_json::json!({ "type": "c" })).is_err());
}
