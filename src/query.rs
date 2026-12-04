//! Query strings the way PHP reads and writes them: `a[b]=1` nests, `a[]=1` appends and
//! [`QueryParams::build`] is `http_build_query`.

use std::fmt::Write as _;

/// The most nesting levels and the most pairs a parsed query string keeps, like PHP's `max_input_nesting_level` and
/// `max_input_vars`. A request cannot make the parser allocate without bound.
const MAX_DEPTH: usize = 64;
const MAX_PAIRS: usize = 1000;

/// A value in [`QueryParams`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueryValue {
    /// No value. It is left out of the query string, so it drops a key (`null` in PHP).
    Null,
    /// A string.
    Str(String),
    /// A nested list or map (`tags[]=a`, `filter[name]=x`).
    Array(QueryParams),
}

impl QueryValue {
    /// The string, when this is one.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(value) => Some(value),
            _ => None,
        }
    }

    /// Whether the value counts as empty for persisting: an empty string or an empty array. Links skip such keys.
    #[must_use]
    pub fn is_blank(&self) -> bool {
        match self {
            Self::Null => true,
            Self::Str(value) => value.is_empty(),
            Self::Array(values) => values.is_empty(),
        }
    }
}

impl From<&str> for QueryValue {
    fn from(value: &str) -> Self {
        Self::Str(value.to_owned())
    }
}

impl From<String> for QueryValue {
    fn from(value: String) -> Self {
        Self::Str(value)
    }
}

impl From<&String> for QueryValue {
    fn from(value: &String) -> Self {
        Self::Str(value.clone())
    }
}

impl From<bool> for QueryValue {
    /// `true` is `1` and `false` is `0`, as `http_build_query` writes them.
    fn from(value: bool) -> Self {
        Self::Str(if value { "1" } else { "0" }.to_owned())
    }
}

macro_rules! numbers {
    ($($number:ty),*) => { $(
        impl From<$number> for QueryValue {
            fn from(value: $number) -> Self {
                Self::Str(value.to_string())
            }
        }
    )* };
}

numbers!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize, f32, f64);

impl<T: Into<QueryValue>> From<Option<T>> for QueryValue {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::Null, Into::into)
    }
}

impl From<QueryParams> for QueryValue {
    fn from(value: QueryParams) -> Self {
        Self::Array(value)
    }
}

impl<T: Into<QueryValue>> From<Vec<T>> for QueryValue {
    /// A list becomes an indexed array: `tags[0]=a&tags[1]=b`.
    fn from(values: Vec<T>) -> Self {
        let mut params = QueryParams::new();

        for (index, value) in values.into_iter().enumerate() {
            params.set(index.to_string(), value);
        }

        Self::Array(params)
    }
}

/// An ordered list of query parameters. Setting an existing key replaces its value in place.
///
/// ```
/// use laravel_column_sortable::QueryParams;
///
/// let params = QueryParams::parse("tab=users&tags[]=a&tags[]=b&empty=");
/// assert_eq!(params.get_str("tab"), Some("users"));
/// assert_eq!(params.build(), "tab=users&tags%5B0%5D=a&tags%5B1%5D=b&empty=");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QueryParams(Vec<(String, QueryValue)>);

impl QueryParams {
    /// An empty list.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Parse a raw query string (without the `?`). Bracket keys nest, `+` is a space and invalid percent escapes are
    /// kept as they are.
    #[must_use]
    pub fn parse(raw: &str) -> Self {
        let mut params = Self::new();

        for pair in raw.split('&').filter(|pair| !pair.is_empty()).take(MAX_PAIRS) {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            let key = decode(key);
            let value = decode(value);

            if key.is_empty() {
                continue;
            }

            let (base, segments) = split_key(&key);
            params.insert_path(base, &segments, QueryValue::Str(value));
        }

        params
    }

    /// Set `key`. An existing key keeps its position.
    pub fn set(&mut self, key: impl Into<String>, value: impl Into<QueryValue>) {
        let key = key.into();
        let value = value.into();

        match self.0.iter_mut().find(|(name, _)| *name == key) {
            Some(entry) => entry.1 = value,
            None => self.0.push((key, value)),
        }
    }

    /// [`set`](Self::set) for chaining.
    #[must_use]
    pub fn with(mut self, key: impl Into<String>, value: impl Into<QueryValue>) -> Self {
        self.set(key, value);
        self
    }

    /// The value of `key`.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&QueryValue> {
        self.0.iter().find(|(name, _)| name == key).map(|(_, value)| value)
    }

    /// The string value of `key`.
    #[must_use]
    pub fn get_str(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(QueryValue::as_str)
    }

    /// Whether `key` is present, even with an empty value.
    #[must_use]
    pub fn contains(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    /// Whether `key` has a non-empty value (`filled()` in Laravel).
    #[must_use]
    pub fn filled(&self, key: &str) -> bool {
        self.get(key).is_some_and(|value| !value.is_blank())
    }

    /// Remove `key`.
    pub fn remove(&mut self, key: &str) -> Option<QueryValue> {
        let position = self.0.iter().position(|(name, _)| name == key)?;

        Some(self.0.remove(position).1)
    }

    /// The parameters in order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &QueryValue)> {
        self.0.iter().map(|(key, value)| (key.as_str(), value))
    }

    /// Whether there are no parameters.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The number of top-level parameters.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// A copy without the given keys (`except()` in Laravel).
    #[must_use]
    pub fn except(&self, keys: &[&str]) -> Self {
        Self(
            self.0
                .iter()
                .filter(|(key, _)| !keys.contains(&key.as_str()))
                .cloned()
                .collect(),
        )
    }

    /// `params` first, then `self` for keys that `params` does not have: PHP's `array_merge($params, $self)`.
    /// A key present in both keeps the position it has in `params` and the value of `self`.
    #[must_use]
    pub fn merged_into(&self, params: &Self) -> Self {
        let mut merged = params.clone();

        for (key, value) in &self.0 {
            merged.set(key.clone(), value.clone());
        }

        merged
    }

    /// The query string, as `http_build_query` writes it: `+` for spaces, `%XX` for everything but letters, digits
    /// and `-_.`, brackets for nested keys, and no `null` or empty-array values.
    #[must_use]
    pub fn build(&self) -> String {
        let mut out = String::new();

        for (key, value) in &self.0 {
            build_into(&mut out, &encode(key), value);
        }

        out
    }

    fn insert_path(&mut self, base: &str, segments: &[String], value: QueryValue) {
        if segments.is_empty() {
            self.set(base, value);
            return;
        }

        let position = match self.0.iter().position(|(name, _)| name == base) {
            Some(position) => position,
            None => {
                self.0.push((base.to_owned(), QueryValue::Array(Self::new())));
                self.0.len() - 1
            }
        };

        if !matches!(self.0[position].1, QueryValue::Array(_)) {
            self.0[position].1 = QueryValue::Array(Self::new());
        }

        if let QueryValue::Array(inner) = &mut self.0[position].1 {
            inner.insert_segment(segments, value);
        }
    }

    fn insert_segment(&mut self, segments: &[String], value: QueryValue) {
        let Some((first, rest)) = segments.split_first() else {
            return;
        };

        let key = if first.is_empty() {
            self.next_index().to_string()
        } else {
            first.clone()
        };

        self.insert_path(&key, rest, value);
    }

    fn next_index(&self) -> u64 {
        self.0
            .iter()
            .filter_map(|(key, _)| key.parse::<u64>().ok())
            .max()
            .map_or(0, |max| max + 1)
    }
}

impl FromIterator<(String, QueryValue)> for QueryParams {
    fn from_iter<T: IntoIterator<Item = (String, QueryValue)>>(iter: T) -> Self {
        let mut params = Self::new();

        for (key, value) in iter {
            params.set(key, value);
        }

        params
    }
}

fn build_into(out: &mut String, key: &str, value: &QueryValue) {
    match value {
        QueryValue::Null => {}
        QueryValue::Str(value) => {
            if !out.is_empty() {
                out.push('&');
            }
            out.push_str(key);
            out.push('=');
            out.push_str(&encode(value));
        }
        QueryValue::Array(values) => {
            for (name, value) in &values.0 {
                build_into(out, &format!("{key}%5B{}%5D", encode(name)), value);
            }
        }
    }
}

/// `a[b][c]` becomes (`a`, [`b`, `c`]) and `a[]` (`a`, [``]). A key whose brackets do not close is one plain key.
fn split_key(key: &str) -> (&str, Vec<String>) {
    let Some(open) = key.find('[') else {
        return (key, Vec::new());
    };

    if open == 0 {
        return (key, Vec::new());
    }

    let base = &key[..open];
    let mut rest = &key[open..];
    let mut segments = Vec::new();

    while let Some(stripped) = rest.strip_prefix('[') {
        let Some(close) = stripped.find(']') else {
            return (key, Vec::new());
        };
        segments.push(stripped[..close].to_owned());
        rest = &stripped[close + 1..];

        if segments.len() >= MAX_DEPTH {
            break;
        }
    }

    (base, segments)
}

fn decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        match bytes[index] {
            b'+' => out.push(b' '),
            b'%' if index + 2 < bytes.len() && hex(bytes[index + 1]).is_some() && hex(bytes[index + 2]).is_some() => {
                out.push(hex(bytes[index + 1]).unwrap_or(0) * 16 + hex(bytes[index + 2]).unwrap_or(0));
                index += 2;
            }
            byte => out.push(byte),
        }
        index += 1;
    }

    String::from_utf8_lossy(&out).into_owned()
}

fn hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// PHP's `urlencode`.
pub(crate) fn encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());

    for byte in value.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => out.push(byte as char),
            b' ' => out.push('+'),
            _ => {
                let _ = write!(out, "%{byte:02X}");
            }
        }
    }

    out
}
