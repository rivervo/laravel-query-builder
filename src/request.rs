//! The request input the query builder reads: `QueryBuilderRequest` in the PHP package.

use laravel::http::Request;
use serde_json::{Map, Value};

use crate::config::{self, QueryBuilderConfig};

/// The `filter`, `sort`, `include`, `fields`, and `append` parameters of a request, parsed the
/// way the PHP package's `QueryBuilderRequest` parses them.
#[derive(Debug, Clone)]
pub struct QueryBuilderRequest {
    input: Map<String, Value>,
    config: QueryBuilderConfig,
}

impl QueryBuilderRequest {
    /// Reads the input of `request` as PHP's `$request->input()` does: its query string, such as
    /// `?filter[name]=john&sort=-id`, with its JSON or form body on top when a middleware or the
    /// handler has read it. A body parameter replaces a query parameter of the same name.
    ///
    /// The body input is read after input middleware such as `TrimStrings` and
    /// `ConvertEmptyStringsToNull`; the query string is read as the client sent it.
    ///
    /// # Errors
    ///
    /// Fails like [`Request::parse`] when the body's input can't be read.
    pub fn from_request(request: &Request) -> laravel::Result<Self> {
        let mut input = request.uri().query().map(parse_query).unwrap_or_default();
        for (key, value) in request.parse::<Map<String, Value>>()? {
            input.insert(key, value);
        }

        Ok(Self::new(input))
    }

    /// Wraps input that you already have, such as
    /// `json!({ "filter": { "name": "john" } })`, like `new QueryBuilderRequest([...])` in PHP.
    /// The configuration is the current application's [`QueryBuilderConfig`], or its defaults.
    pub fn new(input: Map<String, Value>) -> Self {
        Self {
            input,
            config: config::current(),
        }
    }

    /// Uses `config` instead of the application's configuration.
    #[must_use]
    pub fn with_config(mut self, config: QueryBuilderConfig) -> Self {
        self.config = config;
        self
    }

    /// The configuration this request reads its parameters with.
    pub fn config(&self) -> &QueryBuilderConfig {
        &self.config
    }

    /// The raw input.
    pub fn input(&self) -> &Map<String, Value> {
        &self.input
    }

    /// The requested includes, such as `["posts", "permissions"]` for `?include=posts,permissions`.
    pub fn includes(&self) -> Vec<String> {
        self.list(&self.config.parameters.include)
    }

    /// The requested appends, such as `["full_name"]` for `?append=full_name`.
    pub fn appends(&self) -> Vec<String> {
        self.list(&self.config.parameters.append)
    }

    /// The requested sorts, with their `-` for descending, such as `["-name", "id"]`.
    pub fn sorts(&self) -> Vec<String> {
        self.list(&self.config.parameters.sort)
    }

    /// The requested fields of each table, in request order. `?fields=id,name` requests fields
    /// of the queried table, which this lists under `_`.
    pub fn fields(&self) -> Vec<(String, Vec<String>)> {
        let mut fields: Vec<(String, Vec<String>)> = Vec::new();

        let entries: Vec<(String, bool, Value)> = match self.data(&self.config.parameters.fields) {
            Some(Value::Object(map)) => map
                .iter()
                .map(|(key, value)| (key.clone(), is_numeric(key), value.clone()))
                .collect(),
            Some(Value::Array(list)) => list
                .iter()
                .enumerate()
                .map(|(index, value)| (index.to_string(), true, value.clone()))
                .collect(),
            other => self
                .to_parameter_array(other)
                .into_iter()
                .enumerate()
                .map(|(index, value)| (index.to_string(), true, Value::String(value)))
                .collect(),
        };

        for (key, numeric, table_fields) in entries {
            if numeric && !is_scalar(&table_fields) {
                continue;
            }

            let model = if numeric {
                let text = scalar_string(&table_fields).unwrap_or_default();
                match text.rfind('.') {
                    Some(position) => text[..position].to_owned(),
                    None => "_".to_owned(),
                }
            } else {
                key
            };

            let table_fields: Vec<String> = self
                .to_parameter_array(Some(&table_fields))
                .into_iter()
                .map(|field| match field.rfind('.') {
                    Some(position) => field[position + 1..].to_owned(),
                    None => field,
                })
                .collect();

            if table_fields.is_empty() {
                continue;
            }

            match fields.iter_mut().find(|(table, _)| *table == model) {
                Some((_, existing)) => existing.extend(table_fields),
                None => fields.push((model, table_fields)),
            }
        }

        fields
    }

    /// The requested filters by name. `"true"` and `"false"` become booleans, also inside
    /// arrays, and other values stay as the request sent them.
    pub fn filters(&self) -> Map<String, Value> {
        match self.data(&self.config.parameters.filter) {
            Some(Value::Object(map)) => map
                .iter()
                .map(|(key, value)| (key.clone(), filter_value(value)))
                .collect(),
            Some(Value::Array(list)) => list
                .iter()
                .enumerate()
                .map(|(index, value)| (index.to_string(), filter_value(value)))
                .collect(),
            _ => Map::new(),
        }
    }

    /// The input under `key`, which may use dot notation like PHP's `input($key)`.
    fn data(&self, key: &str) -> Option<&Value> {
        let mut segments = key.split('.');
        let mut current = self.input.get(segments.next()?)?;
        for segment in segments {
            current = match current {
                Value::Object(map) => map.get(segment)?,
                Value::Array(list) => list.get(segment.parse::<usize>().ok()?)?,
                _ => return None,
            };
        }

        Some(current)
    }

    /// A comma-separated parameter (or an array of scalars), without empty and `"0"` parts.
    fn list(&self, key: &str) -> Vec<String> {
        self.to_parameter_array(self.data(key))
            .into_iter()
            .filter(|part| truthy(part))
            .collect()
    }

    /// PHP's `toParameterArray`: the scalars of an array, or a string split by the delimiter.
    fn to_parameter_array(&self, parts: Option<&Value>) -> Vec<String> {
        match parts {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(list)) => list.iter().filter_map(scalar_string).collect(),
            Some(Value::Object(map)) => map.values().filter_map(scalar_string).collect(),
            Some(value) => {
                let text = scalar_string(value).unwrap_or_default();
                if text.is_empty() {
                    return Vec::new();
                }
                if self.config.delimiter.is_empty() {
                    return vec![text];
                }
                text.split(self.config.delimiter.as_str()).map(str::to_owned).collect()
            }
        }
    }
}

/// The deepest bracket nesting a query parameter may have, as in Laravel Rust's form parsing.
const MAX_NESTING: usize = 64;

/// Parses a query string with PHP's bracket syntax into nested input, as Laravel Rust parses a
/// form: `filter[name]=john&sort=-id` becomes `{"filter": {"name": "john"}, "sort": "-id"}`, and
/// empty brackets (`include[]=posts`) append to a list. A later parameter replaces an earlier
/// one of the same name.
pub(crate) fn parse_query(query: &str) -> Map<String, Value> {
    let mut input = Value::Object(Map::new());

    for (key, value) in form_urlencoded::parse(query.as_bytes()) {
        let Some(segments) = key_segments(&key) else { continue };
        let mut segments = segments.into_iter();
        let Some(first) = segments.next().filter(|first| !first.is_empty()) else {
            continue;
        };
        insert(&mut input, first, segments, value.into_owned());
    }

    match input {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

/// `a[b][]` as `["a", "b", ""]`, or `None` when the key nests too deeply.
fn key_segments(key: &str) -> Option<Vec<String>> {
    let Some(bracket) = key.find('[') else {
        return Some(vec![key.to_owned()]);
    };

    let mut segments = vec![key[..bracket].to_owned()];
    let mut rest = &key[bracket..];

    while let Some(stripped) = rest.strip_prefix('[') {
        let Some(end) = stripped.find(']') else { break };
        if segments.len() > MAX_NESTING {
            return None;
        }
        segments.push(stripped[..end].to_owned());
        rest = &stripped[end + 1..];
    }

    Some(segments)
}

fn insert(target: &mut Value, segment: String, mut rest: impl Iterator<Item = String>, value: String) {
    let next = rest.next();

    if segment.is_empty() {
        if !target.is_array() {
            *target = Value::Array(Vec::new());
        }
        let Value::Array(items) = target else { return };

        match next {
            None => items.push(Value::String(value)),
            Some(next) => {
                let mut item = Value::Object(Map::new());
                insert(&mut item, next, rest, value);
                items.push(item);
            }
        }
        return;
    }

    if !target.is_object() {
        *target = Value::Object(Map::new());
    }
    let Value::Object(map) = target else { return };

    match next {
        None => {
            map.insert(segment, Value::String(value));
        }
        Some(next) => {
            let child = map.entry(segment).or_insert(Value::Null);
            insert(child, next, rest, value);
        }
    }
}

/// PHP's `getFilterValue`.
fn filter_value(value: &Value) -> Value {
    if empty(value) {
        return value.clone();
    }

    match value {
        Value::Array(list) => Value::Array(list.iter().map(filter_value).collect()),
        Value::Object(map) => Value::Object(map.iter().map(|(k, v)| (k.clone(), filter_value(v))).collect()),
        Value::String(text) if text == "true" => Value::Bool(true),
        Value::String(text) if text == "false" => Value::Bool(false),
        other => other.clone(),
    }
}

/// PHP's `empty()`.
pub(crate) fn empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Bool(boolean) => !boolean,
        Value::Number(number) => number.as_f64() == Some(0.0),
        Value::String(text) => text.is_empty() || text == "0",
        Value::Array(list) => list.is_empty(),
        Value::Object(map) => map.is_empty(),
    }
}

fn truthy(part: &str) -> bool {
    !part.is_empty() && part != "0"
}

pub(crate) fn is_scalar(value: &Value) -> bool {
    matches!(value, Value::Bool(_) | Value::Number(_) | Value::String(_))
}

/// A scalar as PHP's `(string)` casts it: `true` is `"1"` and `false` is `""`.
pub(crate) fn scalar_string(value: &Value) -> Option<String> {
    match value {
        Value::Bool(true) => Some("1".to_owned()),
        Value::Bool(false) => Some(String::new()),
        Value::Number(number) => Some(number.to_string()),
        Value::String(text) => Some(text.clone()),
        _ => None,
    }
}

/// PHP's `is_numeric` for an array key.
fn is_numeric(key: &str) -> bool {
    !key.is_empty() && key.trim().parse::<f64>().is_ok()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::parse_query;

    #[test]
    fn query_strings_nest_like_php() {
        let input =
            parse_query("filter[name]=john%20doe&filter[ids][]=1&filter[ids][]=2&sort=-id&include=posts,roles&a&=x");

        assert_eq!(
            serde_json::Value::Object(input),
            json!({
                "filter": { "name": "john doe", "ids": ["1", "2"] },
                "sort": "-id",
                "include": "posts,roles",
                "a": "",
            })
        );
    }

    #[test]
    fn later_parameters_replace_earlier_ones() {
        let input = parse_query("sort=name&sort=-id&filter=x&filter[name]=y");

        assert_eq!(
            serde_json::Value::Object(input),
            json!({ "sort": "-id", "filter": { "name": "y" } })
        );
    }
}
