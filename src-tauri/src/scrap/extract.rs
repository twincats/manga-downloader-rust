use crate::scrap::rules::{ExtractRule, FieldRule};
use anyhow::{anyhow, Result};
use scraper::{ElementRef, Html, Selector};
use serde_json::Value;

pub fn from_html(doc: &Html, rules: &[FieldRule]) -> Result<Value> {
    let mut map = serde_json::Map::new();
    for field in rules {
        let value = extract_html_field(doc.root_element(), field)?;
        map.insert(field.name.clone(), value);
    }
    Ok(Value::Object(map))
}

pub fn from_json(root: &Value, rules: &[FieldRule]) -> Result<Value> {
    let mut map = serde_json::Map::new();
    for field in rules {
        let value = extract_json_field(root, field)?;
        map.insert(field.name.clone(), value);
    }
    Ok(Value::Object(map))
}

fn extract_html_field(scope: ElementRef, field: &FieldRule) -> Result<Value> {
    match &field.kind {
        ExtractRule::Css {
            selector,
            attr,
            children,
            trim,
            regex,
        } => {
            let sel = Selector::parse(selector)
                .map_err(|e| anyhow!("Invalid selector {}: {:?}", selector, e))?;

            let mut results = Vec::new();

            for el in scope.select(&sel) {
                let val = if let Some(children) = children {
                    // nested object
                    let mut obj = serde_json::Map::new();
                    for child in children {
                        obj.insert(child.name.clone(), extract_html_field(el, child)?);
                    }
                    Value::Object(obj)
                } else {
                    // leaf value
                    let text = if let Some(attrs) = attr {
                        extract_attr(&el, attrs)
                    } else {
                        Some(el.text().collect::<String>())
                    };

                    match text {
                        Some(mut t) => {
                            if *trim {
                                t = t.trim().to_string();
                            }
                            if let Some(re) = regex {
                                if let Some(cap) = re.captures(&t) {
                                    t = cap.get(1).map(|m| m.as_str()).unwrap_or(&t).to_string();
                                }
                            }
                            Value::String(t)
                        }
                        None => Value::Null,
                    }
                };

                results.push(val);
            }

            if field.multiple {
                Ok(Value::Array(results))
            } else {
                Ok(results.into_iter().next().unwrap_or(Value::Null))
            }
        }
        ExtractRule::Json { .. } => Err(anyhow!("JSON rule used in HTML context")),
    }
}

fn extract_json_field(scope: &Value, field: &FieldRule) -> Result<Value> {
    match &field.kind {
        ExtractRule::Json {
            path,
            children,
            trim,
            regex,
        } => {
            let matches = jsonpath_lib::select(scope, path)
                .map_err(|e| anyhow!("JsonPath error: {:?}", e))?;

            let mut results = Vec::new();

            for item in matches {
                let mut val = if let Some(children) = children {
                    // nested object
                    let mut obj = serde_json::Map::new();
                    for child in children {
                        obj.insert(child.name.clone(), extract_json_field(item, child)?);
                    }
                    Value::Object(obj)
                } else {
                    // leaf value
                    let mut t = match item {
                        Value::String(s) => s.clone(),
                        v => v.to_string(),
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
                results.push(val);
            }

            if field.multiple {
                Ok(Value::Array(results))
            } else {
                Ok(results.into_iter().next().unwrap_or(Value::Null))
            }
        }
        ExtractRule::Css { .. } => Err(anyhow!("CSS rule used in JSON context")),
    }
}

fn extract_attr(el: &ElementRef, attrs: &[String]) -> Option<String> {
    for a in attrs {
        if let Some(v) = el.value().attr(a) {
            return Some(v.to_string());
        }
    }
    None
}
