use super::*;
/// Case-sensitive Unicode names; surrounding whitespace is ignored.
/// Malformed double braces are rejected when saving or rendering a template.
pub fn extract_variables(body: &str) -> Vec<String> {
    template_tokens(body)
        .unwrap_or_default()
        .into_iter()
        .map(|(_, _, n)| n)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}
pub(crate) fn template_tokens(body: &str) -> Result<Vec<(usize, usize, String)>> {
    if body.len() > 1_000_000 {
        return Err(err("validation", "Template exceeds 1 MB"));
    }
    let mut result = vec![];
    let mut offset = 0;
    while offset < body.len() {
        let rest = &body[offset..];
        let start = rest.find("{{");
        let close = rest.find("}}");
        if close.is_some() && (start.is_none() || close < start) {
            return Err(err("invalid_template", "Unmatched closing variable braces"));
        }
        let Some(start) = start else {
            break;
        };
        let absolute = offset + start;
        let tail = &body[absolute + 2..];
        let end = tail
            .find("}}")
            .ok_or_else(|| err("invalid_template", "Unclosed variable braces"))?;
        let name = tail[..end].trim();
        if name.is_empty() || name.len() > 128 || name.contains(['{', '}', '\n', '\r']) {
            return Err(err("invalid_template","Variable names must be nonempty, at most 128 bytes, and contain no braces or newlines"));
        }
        let end = absolute + end + 4;
        result.push((absolute, end, name.into()));
        offset = end;
    }
    Ok(result)
}
pub fn render_template(body: &str, variables: &Value) -> Result<Value> {
    let values = variables
        .as_object()
        .ok_or_else(|| err("validation", "variables must be an object"))?;
    if values.len() > 1000 {
        return Err(err("validation", "Too many variable values"));
    }
    let tokens = template_tokens(body)?;
    let names = tokens
        .iter()
        .map(|(_, _, n)| n.clone())
        .collect::<BTreeSet<_>>();
    let mut missing = BTreeSet::new();
    let mut output = String::new();
    let mut offset = 0;
    for (start, end, name) in tokens {
        bounded_push(&mut output, &body[offset..start])?;
        match values.get(&name) {
            Some(Value::String(v)) => bounded_push(&mut output, v)?,
            Some(v) if v.is_boolean() || v.is_number() => {
                bounded_push(&mut output, &v.to_string())?
            }
            Some(_) => {
                return Err(err(
                    "validation",
                    format!("Variable {name} must be string, number or boolean"),
                ))
            }
            None => {
                missing.insert(name);
                bounded_push(&mut output, &body[start..end])?;
            }
        }
        offset = end;
    }
    bounded_push(&mut output, &body[offset..])?;
    Ok(json!({"text":output,"variables":names,"missing":missing}))
}
fn bounded_push(output: &mut String, part: &str) -> Result<()> {
    if output.len().saturating_add(part.len()) > 4_000_000 {
        return Err(err("validation", "Rendered output exceeds 4 MB"));
    }
    output.push_str(part);
    Ok(())
}

pub(crate) fn variable_counts(body: &str) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    let mut rest = body;
    while let Some(start) = rest.find("{{") {
        rest = &rest[start + 2..];
        if let Some(end) = rest.find("}}") {
            let name = rest[..end].trim();
            if !name.is_empty() {
                *counts.entry(name.to_string()).or_insert(0) += 1;
            }
            rest = &rest[end + 2..];
        } else {
            break;
        }
    }
    counts
}
