use crate::direction::Direction;
use crate::error::Result;
use crate::options::SortableOptions;
use crate::plan::SortPlan;
use crate::query::{QueryParams, QueryValue};
use crate::spec::SortableSpec;

/// The `sort` and `direction` of a request, as the user sent them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SortInput {
    /// The `sort` parameter.
    pub sort: Option<String>,
    /// The `direction` parameter.
    pub direction: Option<String>,
}

impl SortInput {
    /// Input with both values.
    pub fn new(sort: impl Into<String>, direction: impl Into<String>) -> Self {
        Self {
            sort: Some(sort.into()),
            direction: Some(direction.into()),
        }
    }
}

/// The default sort of a query (`->sortable('name')`, `->sortable(['name' => 'desc'])` in PHP). It applies when the
/// request has no usable `sort` and `direction`.
///
/// ```
/// use laravel_column_sortable::{DefaultSort, Direction};
///
/// let by_name = DefaultSort::column("name");
/// let newest = DefaultSort::new("created_at", Direction::Desc);
/// assert_eq!(by_name.direction(), None);
/// assert_eq!(newest.direction(), Some(Direction::Desc));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultSort {
    column: String,
    direction: Option<Direction>,
}

impl DefaultSort {
    /// Sort by `column` in the configured `default_direction`.
    pub fn column(column: impl Into<String>) -> Self {
        Self {
            column: column.into(),
            direction: None,
        }
    }

    /// Sort by `column` in `direction`.
    pub fn new(column: impl Into<String>, direction: Direction) -> Self {
        Self {
            column: column.into(),
            direction: Some(direction),
        }
    }

    /// The column (or `relation.column`).
    #[must_use]
    pub fn column_name(&self) -> &str {
        &self.column
    }

    /// The direction, when one was given.
    #[must_use]
    pub fn direction(&self) -> Option<Direction> {
        self.direction
    }
}

/// The part of the current request that sortable links and the sort scope read: the path and the query string.
///
/// Laravel's `request()` is global in PHP. Here the state is a value: the Laravel integration builds it from the
/// framework's request, and tests or plain code build it with [`RequestState::new`].
///
/// ```
/// use laravel_column_sortable::RequestState;
///
/// let request = RequestState::new("/users", "sort=name&direction=desc&page=2&tab=users");
/// assert_eq!(request.sort(), Some("name"));
/// assert_eq!(request.params().get_str("tab"), Some("users"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RequestState {
    path: String,
    params: QueryParams,
    base_url: String,
}

impl RequestState {
    /// The request path (`/users`) and its raw query string (`sort=name&direction=asc`, without the `?`).
    pub fn new(path: impl Into<String>, query: &str) -> Self {
        Self {
            path: path.into(),
            params: QueryParams::parse(query),
            base_url: String::new(),
        }
    }

    /// Links to the current page become absolute with this base (`https://example.com`). The default is empty: the
    /// links are root-relative (`/users?sort=name`).
    #[must_use]
    pub fn with_base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = base_url.into().trim_end_matches('/').to_owned();
        self
    }

    /// The path.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The base URL links are made absolute with.
    #[must_use]
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// The query parameters.
    #[must_use]
    pub fn params(&self) -> &QueryParams {
        &self.params
    }

    /// The query parameters, to change them for the rest of the request.
    pub fn params_mut(&mut self) -> &mut QueryParams {
        &mut self.params
    }

    /// The `sort` parameter.
    #[must_use]
    pub fn sort(&self) -> Option<&str> {
        self.params.get_str("sort")
    }

    /// The `direction` parameter.
    #[must_use]
    pub fn direction(&self) -> Option<&str> {
        self.params.get_str("direction")
    }

    /// The `sort` and `direction` of the request.
    #[must_use]
    pub fn input(&self) -> SortInput {
        SortInput {
            sort: self.sort().map(str::to_owned),
            direction: self.direction().map(str::to_owned),
        }
    }

    /// Set a query parameter for the rest of the request (`request()->merge()`).
    pub fn merge(&mut self, key: impl Into<String>, value: impl Into<QueryValue>) {
        self.params.set(key, value);
    }

    /// The raw query string, as [`QueryParams::build`] writes it.
    #[must_use]
    pub fn query_string(&self) -> String {
        self.params.build()
    }
}

impl SortableSpec {
    /// The `sortable()` scope: resolve the request, or the default sort when the request has no `sort` and
    /// `direction`, into a plan.
    ///
    /// `default` is the argument of `sortable()`. Without it, `options.default_first_column` makes the first
    /// sortable column the default. When a default applies and `options.allow_request_modification` is on, its
    /// `sort` and `direction` are merged into `request`, so the links of the same request show the column as
    /// sorted.
    ///
    /// # Errors
    ///
    /// The errors of [`SortableSpec::plan`].
    pub fn resolve(
        &self,
        request: &mut RequestState,
        default: Option<&DefaultSort>,
        options: &SortableOptions,
    ) -> Result<SortPlan> {
        if request.params.filled("sort") && request.params.filled("direction") {
            return self.plan(&request.input(), options);
        }

        let first;
        let default = match default {
            Some(default) => Some(default),
            None if options.default_first_column => {
                first = self.first_column().map(DefaultSort::column);
                first.as_ref()
            }
            None => None,
        };

        let Some(default) = default.filter(|default| !default.column.is_empty()) else {
            return Ok(SortPlan::default());
        };

        let direction = default.direction.unwrap_or(options.default_direction);
        let input = SortInput::new(default.column.clone(), direction.as_str());

        if options.allow_request_modification {
            request.merge("sort", default.column.as_str());
            request.merge("direction", direction.as_str());
        }

        self.plan(&input, options)
    }
}
