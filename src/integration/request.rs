use ::laravel::context::Context;
use ::laravel::http::Request;
use serde::{Deserialize, Serialize};

use crate::query::{QueryParams, QueryValue};
use crate::request::RequestState;

const KEY: &str = "laravel_column_sortable.request";

/// What the middleware keeps for the view functions: the path, the raw query string and the base URL.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Stored {
    path: String,
    query: String,
    base_url: String,
}

/// Adds [`sort_state`](SortableRequest::sort_state) to [`Request`].
pub trait SortableRequest {
    /// The path and query string of the request, as the sorting and the links read them. The base URL is the
    /// application's URL, so links are absolute like Laravel's `url()`.
    fn sort_state(&self) -> RequestState;

    /// The current query string as a value for the paginator's `appends()`, without `page`: Laravel's
    /// `withQueryString()`. The page links then keep `sort`, `direction` and the filters.
    ///
    /// ```ignore
    /// let page = User::query().sortable(&request)?.paginate(10).await?.appends(request.query_appends());
    /// ```
    fn query_appends(&self) -> serde_json::Value;
}

impl SortableRequest for Request {
    fn sort_state(&self) -> RequestState {
        RequestState::new(self.path(), self.uri().query().unwrap_or("")).with_base_url(base_url())
    }

    fn query_appends(&self) -> serde_json::Value {
        to_json(&self.sort_state().params().except(&["page"]))
    }
}

fn to_json(params: &QueryParams) -> serde_json::Value {
    serde_json::Value::Object(
        params
            .iter()
            .filter_map(|(key, value)| {
                let json = match value {
                    QueryValue::Null => return None,
                    QueryValue::Str(text) => serde_json::Value::String(text.clone()),
                    QueryValue::Array(inner) => to_json(inner),
                };

                Some((key.to_owned(), json))
            })
            .collect(),
    )
}

fn base_url() -> String {
    if Context::current().is_some() {
        ::laravel::url::to("")
    } else {
        String::new()
    }
}

/// Keep `state` for the view functions of the rest of this request. Does nothing outside the application.
pub(crate) fn remember(state: &RequestState) {
    if Context::current().is_none() {
        return;
    }

    ::laravel::context::add_hidden(
        KEY,
        Stored {
            path: state.path().to_owned(),
            query: state.query_string(),
            base_url: state.base_url().to_owned(),
        },
    );
}

/// The state the middleware kept, or an empty one on a page outside the `web` group.
pub(crate) fn recall() -> RequestState {
    if Context::current().is_none() {
        return RequestState::default();
    }

    ::laravel::context::get_hidden::<Stored>(KEY).map_or_else(RequestState::default, |stored| {
        RequestState::new(stored.path, &stored.query).with_base_url(stored.base_url)
    })
}
