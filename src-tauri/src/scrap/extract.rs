use crate::scrap::{
    api::Context,
    rules::{CssFilterMode, ExtractRule, FieldRule},
};
use anyhow::{anyhow, Result};
use jsonpath_rust::JsonPath;
use scraper::{ElementRef, Html, Selector};
use serde_json::{Map, Value};
use std::collections::HashMap;

// ================================
// HTML ENTRY
// ================================
pub fn from_html(doc: &Html, rules: &[FieldRule]) -> Result<Value> {
    extract_html_scope(doc.root_element(), rules)
}

fn extract_html_scope(scope: ElementRef, rules: &[FieldRule]) -> Result<Value> {
    let mut map = Map::new();
    for f in rules {
        map.insert(f.name.clone(), extract_html_field(scope, f)?);
    }
    Ok(Value::Object(map))
}

fn extract_html_field(scope: ElementRef, field: &FieldRule) -> Result<Value> {
    match &field.kind {
        ExtractRule::Css {
            selector,
            attr,
            filter,
            filter_mode,
            trim,
            regex,
            children,
            ..
        } => {
            let mut elements: Vec<ElementRef> = if let Some(s) = selector {
                let sel =
                    Selector::parse(s).map_err(|e| anyhow!("Invalid selector {}: {:?}", s, e))?;
                scope.select(&sel).collect()
            } else {
                vec![scope]
            };

            if let Some(fsel) = filter {
                let fsel_parsed = Selector::parse(fsel)
                    .map_err(|e| anyhow!("Invalid filter selector {}: {:?}", fsel, e))?;
                let mode = filter_mode.as_ref().unwrap_or(&CssFilterMode::Has);
                elements = elements
                    .into_iter()
                    .filter(|el| {
                        let has = el.select(&fsel_parsed).next().is_some();
                        match mode {
                            CssFilterMode::Has => has,
                            CssFilterMode::Not => !has,
                        }
                    })
                    .collect();
            }

            let mut out = Vec::new();

            for el in elements {
                let val = if let Some(children) = children {
                    extract_html_scope(el, children)?
                } else {
                    let mut text = if let Some(attrs) = attr {
                        extract_attr(&el, attrs.as_slice())
                    } else {
                        Some(el.text().collect::<String>())
                    };

                    if let Some(mut t) = text.take() {
                        if *trim {
                            t = t.trim().to_string();
                        }
                        if let Some(re) = regex {
                            if let Some(cap) = re.captures(&t) {
                                t = cap.get(1).map(|m| m.as_str()).unwrap_or(&t).to_string();
                            }
                        }
                        Value::String(t)
                    } else {
                        Value::Null
                    }
                };
                out.push(val);
            }

            Ok(if field.multiple {
                Value::Array(out)
            } else {
                out.into_iter().next().unwrap_or(Value::Null)
            })
        }
        ExtractRule::Template { template, children } => {
            // 1) Evaluate children to get variables
            let mut variables: HashMap<String, Value> = HashMap::new();
            if let Some(child_rules) = children {
                let child_values = extract_html_scope(scope, child_rules)?;
                if let Value::Object(map) = child_values {
                    for (k, v) in map {
                        variables.insert(k, v);
                    }
                }
            }

            // 2) Check for array variables to decide mode (Iterative or Single)
            let array_len = variables
                .values()
                .filter_map(|v| v.as_array().map(|a| a.len()))
                .max();

            if let Some(len) = array_len {
                // Iterative Mode: One or more variables are arrays
                let mut results = Vec::new();
                for i in 0..len {
                    let mut current_vars = HashMap::new();
                    for (k, v) in &variables {
                        let val_str = match v {
                            Value::Array(arr) => {
                                // Use i-th element if available, else empty string
                                arr.get(i)
                                    .and_then(|x| x.as_str().map(|s| s.to_string()))
                                    .unwrap_or_else(|| {
                                        arr.get(i).map(|x| x.to_string()).unwrap_or_default()
                                    })
                            }
                            Value::String(s) => s.clone(),
                            _ => v.to_string(),
                        };
                        current_vars.insert(k.clone(), val_str);
                    }

                    // Apply template
                    let mut result = template.clone();
                    for (k, v) in current_vars {
                        result = result.replace(&format!("{{{}}}", k), &v);
                    }
                    results.push(Value::String(result));
                }
                Ok(Value::Array(results))
            } else {
                // Single Mode: All variables are scalars
                let mut result = template.clone();
                for (k, v) in variables {
                    let s = if let Value::String(s) = v {
                        s
                    } else {
                        v.to_string()
                    };
                    result = result.replace(&format!("{{{}}}", k), &s);
                }
                Ok(Value::String(result))
            }
        }
        _ => Err(anyhow!("JSON rule used in HTML context")),
    }
}

// ================================
// JSON ENTRY (API)
// ================================
pub fn from_json_ctx(ctx: &Context, rules: &[FieldRule]) -> Result<Value> {
    let mut map = Map::new();
    for f in rules {
        map.insert(f.name.clone(), extract_json_field(ctx, f)?);
    }
    Ok(Value::Object(map))
}

fn extract_json_field(ctx: &Context, field: &FieldRule) -> Result<Value> {
    match &field.kind {
        ExtractRule::Json {
            path,
            from,
            trim,
            regex,
            children,
        } => {
            let src = if let Some(k) = from.as_ref() {
                ctx.get(k).unwrap_or(&Value::Null)
            } else {
                // Default to current scope if available (children pass "_" as the scope)
                ctx.get("_").unwrap_or(&Value::Null)
            };

            let nodes: Vec<Value> = match src.clone().query(path) {
                Ok(n) => n.into_iter().cloned().collect(),
                Err(e) => return Err(anyhow!("JsonPath error: {:?}", e)),
            };

            let mut out = Vec::new();

            for n in nodes {
                let val = if let Some(children) = children {
                    let obj: Map<String, Value> = n
                        .as_object()
                        .ok_or(anyhow!("Expected JSON object for children"))?
                        .clone();

                    let mut fake_ctx: HashMap<String, Value> = HashMap::new();
                    fake_ctx.insert("_".into(), Value::Object(obj));

                    let mut sub = Map::new();
                    for c in children {
                        sub.insert(c.name.clone(), extract_json_field(&fake_ctx, c)?);
                    }
                    Value::Object(sub)
                } else {
                    let mut t = match n {
                        Value::String(s) => s,
                        _ => n.to_string(),
                    };

                    if *trim {
                        t = t.trim().to_string();
                    }

                    if let Some(re) = regex {
                        if let Some(cap) = re.captures(&t) {
                            t = cap.get(1).map(|m| m.as_str()).unwrap_or(&t).to_string();
                        }
                    }
                    Value::String(t)
                };

                out.push(val);
            }

            Ok(if field.multiple {
                Value::Array(out)
            } else {
                out.into_iter().next().unwrap_or(Value::Null)
            })
        }
        ExtractRule::Template { template, children } => {
            let mut variables: HashMap<String, Value> = HashMap::new();

            for (k, v) in ctx {
                if let Some(s) = v.as_str() {
                    variables.insert(k.clone(), Value::String(s.to_string()));
                }
            }

            if let Some(child_rules) = children {
                for c in child_rules {
                    let v = extract_json_field(ctx, c)?;
                    variables.insert(c.name.clone(), v);
                }
            }

            let array_len = variables
                .values()
                .filter_map(|v| v.as_array().map(|a| a.len()))
                .max();

            if let Some(len) = array_len {
                let mut results = Vec::new();
                for i in 0..len {
                    let mut current_vars = HashMap::new();
                    for (k, v) in &variables {
                        let val_str = match v {
                            Value::Array(arr) => arr
                                .get(i)
                                .and_then(|x| x.as_str().map(|s| s.to_string()))
                                .unwrap_or_else(|| {
                                    arr.get(i).map(|x| x.to_string()).unwrap_or_default()
                                }),
                            Value::String(s) => s.clone(),
                            Value::Number(n) => n.to_string(),
                            Value::Bool(b) => b.to_string(),
                            Value::Null => String::new(),
                            other => other.to_string(),
                        };
                        current_vars.insert(k.clone(), val_str);
                    }

                    let mut result = template.clone();
                    for (k, v) in current_vars {
                        result = result.replace(&format!("{{{}}}", k), &v);
                    }
                    results.push(Value::String(result));
                }
                Ok(Value::Array(results))
            } else {
                let mut result = template.clone();
                for (k, v) in variables {
                    let s = match v {
                        Value::String(s) => s,
                        Value::Number(n) => n.to_string(),
                        Value::Bool(b) => b.to_string(),
                        Value::Null => String::new(),
                        other => other.to_string(),
                    };
                    result = result.replace(&format!("{{{}}}", k), &s);
                }
                Ok(Value::String(result))
            }
        }
        ExtractRule::Css {
            selector,
            attr,
            filter,
            filter_mode,
            trim,
            regex,
            children,
            from,
        } => {
            let src_key = from.as_deref().unwrap_or("html");
            let src_str = ctx.get(src_key).and_then(|v| v.as_str()).ok_or(anyhow!(
                "Missing source HTML in context for key {:?}",
                src_key
            ))?;

            let doc = Html::parse_document(src_str);

            // Re-use HTML extraction logic, but we need to adapt it.
            // extract_html_field expects a FieldRule reference.
            // We can construct a temporary one or refactor extract_html_field to take components.
            // Or simpler: just duplicate the logic slightly since we have the doc root.

            let scope = doc.root_element();
            let mut elements: Vec<ElementRef> = if let Some(s) = selector {
                let sel =
                    Selector::parse(s).map_err(|e| anyhow!("Invalid selector {}: {:?}", s, e))?;
                scope.select(&sel).collect()
            } else {
                vec![scope]
            };

            if let Some(fsel) = filter {
                let fsel_parsed = Selector::parse(fsel)
                    .map_err(|e| anyhow!("Invalid filter selector {}: {:?}", fsel, e))?;
                let mode = filter_mode.as_ref().unwrap_or(&CssFilterMode::Has);
                elements = elements
                    .into_iter()
                    .filter(|el| {
                        let has = el.select(&fsel_parsed).next().is_some();
                        match mode {
                            CssFilterMode::Has => has,
                            CssFilterMode::Not => !has,
                        }
                    })
                    .collect();
            }

            let mut out = Vec::new();

            for el in elements {
                let val = if let Some(children) = children {
                    extract_html_scope(el, children)?
                } else {
                    let mut text = if let Some(attrs) = attr {
                        extract_attr(&el, attrs.as_slice())
                    } else {
                        Some(el.text().collect::<String>())
                    };

                    if let Some(mut t) = text.take() {
                        if *trim {
                            t = t.trim().to_string();
                        }
                        if let Some(re) = regex {
                            if let Some(cap) = re.captures(&t) {
                                t = cap.get(1).map(|m| m.as_str()).unwrap_or(&t).to_string();
                            }
                        }
                        Value::String(t)
                    } else {
                        Value::Null
                    }
                };
                out.push(val);
            }

            Ok(if field.multiple {
                Value::Array(out)
            } else {
                out.into_iter().next().unwrap_or(Value::Null)
            })
        }
    }
}

// ================================
// HTML ATTR HELPER
// ================================
fn extract_attr(el: &ElementRef, attrs: &[String]) -> Option<String> {
    for a in attrs {
        match a.as_str() {
            "html" | "outer_html" => return Some(el.html()),
            "inner_html" => return Some(el.inner_html()),
            _ => {
                if let Some(v) = el.value().attr(a) {
                    return Some(v.to_string());
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn scrap_api_template_json_multiple_true() {
        let step1_json = json!({
            "baseUrl": "https://testing.mangadex.org",
            "chapter": {
                "hash": "hash123",
                "data": ["a.png", "b.png"]
            }
        });

        let mut ctx: Context = HashMap::new();
        ctx.insert("step1".into(), step1_json);

        let url_rule = FieldRule {
            name: "url".into(),
            multiple: false,
            kind: ExtractRule::Json {
                path: "$.baseUrl".into(),
                from: Some("step1".into()),
                children: None,
                trim: false,
                regex: None,
            },
        };

        let hash_rule = FieldRule {
            name: "hash".into(),
            multiple: false,
            kind: ExtractRule::Json {
                path: "$.chapter.hash".into(),
                from: Some("step1".into()),
                children: None,
                trim: false,
                regex: None,
            },
        };

        let file_rule = FieldRule {
            name: "file".into(),
            multiple: true,
            kind: ExtractRule::Json {
                path: "$.chapter.data[*]".into(),
                from: Some("step1".into()),
                children: None,
                trim: false,
                regex: None,
            },
        };

        let pages_rule = FieldRule {
            name: "pages".into(),
            multiple: true,
            kind: ExtractRule::Template {
                template: "{url}/data/{hash}/{file}".into(),
                children: Some(vec![url_rule, hash_rule, file_rule]),
            },
        };

        let value = extract_json_field(&ctx, &pages_rule).unwrap();
        let arr = value.as_array().expect("pages should be array");
        assert_eq!(arr.len(), 2);
        assert_eq!(
            arr[0].as_str().unwrap(),
            "https://testing.mangadex.org/data/hash123/a.png"
        );
        assert_eq!(
            arr[1].as_str().unwrap(),
            "https://testing.mangadex.org/data/hash123/b.png"
        );
    }
}
