//! The `sortablelink()` and `sortableurl()` view functions, behind the `minijinja` feature.
//!
//! A view function cannot see the request, so a `web` middleware keeps the path and query string as a hidden context
//! value for the rest of the request. The functions read it back.

use ::laravel::http::{Middleware, Next, Request, Response};
use ::laravel::view::minijinja::value::{Kwargs, ValueKind};
use ::laravel::view::minijinja::{Environment, Error as ViewError, ErrorKind, Value};

use crate::error::Error;
use crate::integration::config::ColumnSortableConfig;
use crate::integration::request::{SortableRequest, recall, remember};
use crate::link::SortableLink;
use crate::query::{QueryParams, QueryValue};

/// `web` middleware that keeps the current path and query string for the view functions.
///
/// The service provider adds it.
#[derive(Debug, Clone, Copy, Default)]
pub struct RememberRequest;

impl Middleware for RememberRequest {
    async fn handle(&self, request: Request, next: Next) -> ::laravel::Result<Response> {
        remember(&request.sort_state());

        Ok(next.run(request).await)
    }
}

/// Adds `sortablelink(column, title, query, attributes)` and `sortableurl(column, query, href)`.
///
/// ```text
/// <th>{{ sortablelink("name") }}</th>
/// <th>{{ sortablelink("name", "Username", {"filter": "active"}, {"rel": "nofollow", "class": "btn"}) }}</th>
/// <th>{{ sortablelink("detail.phone_number", title="Phone", attributes={"href": "/people"}) }}</th>
/// <option value="{{ sortableurl('name', {'direction': 'desc'}) }}">Name Z-A</option>
/// ```
///
/// `sortablelink` returns safe markup. A title that is itself safe markup is not escaped or formatted. The arguments
/// can be passed by name too (`title=`, `query=`, `attributes=`, and `href=` for `sortableurl`).
pub(crate) fn install(environment: &mut Environment<'static>) {
    environment.add_function(
        "sortablelink",
        |column: String,
         title: Option<Value>,
         query: Option<Value>,
         attributes: Option<Value>,
         kwargs: Kwargs|
         -> Result<Value, ViewError> {
            let title = pick(title, kwargs.get::<Option<Value>>("title")?);
            let query = pick(query, kwargs.get::<Option<Value>>("query")?);
            let attributes = pick(attributes, kwargs.get::<Option<Value>>("attributes")?);
            kwargs.assert_all_used()?;

            let mut link = SortableLink::new(column);

            if let Some(title) = title {
                link = match (title.kind(), title.is_safe()) {
                    (ValueKind::Undefined | ValueKind::None, _) => link,
                    (_, true) => link.html_title(title.to_string()),
                    _ => link.title(title.to_string()),
                };
            }

            if let Some(query) = query {
                link = link.query(query_params(&query)?);
            }

            if let Some(attributes) = attributes {
                for (name, value) in attribute_pairs(&attributes)? {
                    link = link.attribute(name, value);
                }
            }

            let mut state = recall();
            let before = state.clone();
            let html = link
                .render(&mut state, &ColumnSortableConfig::current())
                .map_err(failed)?;

            if state != before {
                remember(&state);
            }

            Ok(Value::from_safe_string(html))
        },
    );

    environment.add_function(
        "sortableurl",
        |column: String, query: Option<Value>, href: Option<Value>, kwargs: Kwargs| -> Result<String, ViewError> {
            let query = pick(query, kwargs.get::<Option<Value>>("query")?);
            let href = pick(href, kwargs.get::<Option<Value>>("href")?);
            kwargs.assert_all_used()?;

            let mut link = SortableLink::new(column);

            if let Some(query) = query {
                link = link.query(query_params(&query)?);
            }

            if let Some(href) = href.filter(|href| !is_nothing(href)) {
                link = link.href(href.to_string());
            }

            link.url(&recall(), &ColumnSortableConfig::current()).map_err(failed)
        },
    );
}

fn pick(positional: Option<Value>, named: Option<Value>) -> Option<Value> {
    positional
        .filter(|value| !is_nothing(value))
        .or(named)
        .filter(|value| !is_nothing(value))
}

fn is_nothing(value: &Value) -> bool {
    matches!(value.kind(), ValueKind::Undefined | ValueKind::None)
}

fn query_params(value: &Value) -> Result<QueryParams, ViewError> {
    let json = serde_json::to_value(value).map_err(|error| {
        ViewError::new(
            ErrorKind::InvalidOperation,
            format!("the query is not serializable: {error}"),
        )
    })?;

    match from_json(&json) {
        QueryValue::Array(params) => Ok(params),
        QueryValue::Null => Ok(QueryParams::new()),
        QueryValue::Str(_) => Err(ViewError::new(
            ErrorKind::InvalidOperation,
            "the query parameters of a sortable link must be a map",
        )),
    }
}

fn from_json(value: &serde_json::Value) -> QueryValue {
    match value {
        serde_json::Value::Null => QueryValue::Null,
        serde_json::Value::Bool(flag) => QueryValue::from(*flag),
        serde_json::Value::Number(number) => QueryValue::Str(number.to_string()),
        serde_json::Value::String(text) => QueryValue::Str(text.clone()),
        serde_json::Value::Array(items) => QueryValue::Array(
            items
                .iter()
                .enumerate()
                .map(|(index, item)| (index.to_string(), from_json(item)))
                .collect(),
        ),
        serde_json::Value::Object(map) => {
            QueryValue::Array(map.iter().map(|(key, item)| (key.clone(), from_json(item))).collect())
        }
    }
}

fn attribute_pairs(value: &Value) -> Result<Vec<(String, String)>, ViewError> {
    let json = serde_json::to_value(value).map_err(|error| {
        ViewError::new(
            ErrorKind::InvalidOperation,
            format!("the attributes are not serializable: {error}"),
        )
    })?;
    let serde_json::Value::Object(map) = json else {
        return Err(ViewError::new(
            ErrorKind::InvalidOperation,
            "the attributes of a sortable link must be a map",
        ));
    };

    Ok(map
        .into_iter()
        .filter_map(|(name, value)| match value {
            serde_json::Value::Null => None,
            serde_json::Value::String(text) => Some((name, text)),
            serde_json::Value::Bool(true) => Some((name, String::new())),
            serde_json::Value::Bool(false) => None,
            other => Some((name, other.to_string())),
        })
        .collect())
}

fn failed(error: Error) -> ViewError {
    ViewError::new(ErrorKind::InvalidOperation, error.to_string())
}
