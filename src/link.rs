use crate::direction::Direction;
use crate::error::Result;
use crate::options::SortableOptions;
use crate::query::{QueryParams, QueryValue};
use crate::request::RequestState;
use crate::spec::split_sort;

/// The title of a link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Title {
    /// Plain text: formatted by `formatting_function` and escaped.
    Text(String),
    /// Markup that is written as it is and never formatted (`Htmlable` in PHP). Make sure it is safe.
    Html(String),
}

/// A sortable table header link (`@sortablelink` in Blade).
///
/// ```
/// use laravel_column_sortable::{RequestState, SortableLink, SortableOptions};
///
/// let mut request = RequestState::new("/users", "sort=name&direction=asc");
/// let html = SortableLink::new("name")
///     .title("User name")
///     .render(&mut request, &SortableOptions::default())
///     .unwrap();
///
/// assert_eq!(
///     html,
///     r#"<a href="/users?sort=name&amp;direction=desc">User name</a> <i class="fa fa-sort-alpha-asc"></i>"#
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SortableLink {
    column: String,
    title: Option<Title>,
    query: QueryParams,
    attributes: Vec<(String, String)>,
}

impl SortableLink {
    /// A link that sorts by `column`, or by `relation.column`.
    pub fn new(column: impl Into<String>) -> Self {
        Self {
            column: column.into(),
            title: None,
            query: QueryParams::new(),
            attributes: Vec::new(),
        }
    }

    /// The link text. Without it the column name is used.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(Title::Text(title.into()));
        self
    }

    /// Markup as the link text, written unescaped and unformatted.
    #[must_use]
    pub fn html_title(mut self, html: impl Into<String>) -> Self {
        self.title = Some(Title::Html(html.into()));
        self
    }

    /// Default query parameters of the link (the 3rd `@sortablelink` parameter). A `direction` of `asc` or `desc`
    /// fixes the direction instead of toggling it. A `null` value drops a key when `override_query_string` is on.
    #[must_use]
    pub fn query(mut self, query: QueryParams) -> Self {
        self.query = query;
        self
    }

    /// Add one default query parameter.
    #[must_use]
    pub fn query_param(mut self, key: impl Into<String>, value: impl Into<QueryValue>) -> Self {
        self.query.set(key, value);
        self
    }

    /// Add an anchor attribute (the 4th `@sortablelink` parameter). A `class` is added to the configured classes and
    /// `href` replaces the target URL: the sort query string is appended to it.
    #[must_use]
    pub fn attribute(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.attributes.push((name.into(), value.into()));
        self
    }

    /// Link to `href` instead of the current page.
    #[must_use]
    pub fn href(self, href: impl Into<String>) -> Self {
        self.attribute("href", href)
    }

    /// The anchor markup, followed or wrapped by the icon.
    ///
    /// With `inject_title_as` the formatted title is merged into `request` first, so this and every later link of the
    /// request carries it.
    ///
    /// # Errors
    ///
    /// [`Error::MalformedSort`](crate::Error::MalformedSort) when the column has more than one relation separator.
    pub fn render(&self, request: &mut RequestState, options: &SortableOptions) -> Result<String> {
        let sort_column = column_of(&self.column, options)?;
        let title = self.formatted_title(sort_column, options);

        if let Some(key) = options.inject_title_as.as_deref().filter(|key| !key.is_empty()) {
            let text = match &title {
                Title::Text(text) | Title::Html(text) => text.clone(),
            };
            request.merge(key, text);
        }

        let (icon, direction) = determine_direction(request, sort_column, &self.column, options);
        let mut query = self.query.clone();
        let direction = fixed_direction(direction, &mut query);

        let mut attributes = self.attributes.clone();
        let class = anchor_class(request, &self.column, &mut attributes, options);
        let url = build_url(
            &build_query(request, &query, &self.column, direction, options),
            &attributes,
            request,
        );

        let mut html = String::from("<a");

        if !class.is_empty() {
            html.push_str(" class=\"");
            html.push_str(&escape(&class.join(" ")));
            html.push('"');
        }

        html.push_str(" href=\"");
        html.push_str(&escape(&url));
        html.push('"');
        html.push_str(&attribute_string(&attributes));
        html.push('>');
        html.push_str(&match &title {
            Title::Text(text) => escape(text),
            Title::Html(markup) => markup.clone(),
        });
        html.push_str(&trailing_tag(&icon, options));

        Ok(html)
    }

    /// The URL the link points to, without the `<a>` tag (`@sortableurl`). It is not HTML-escaped. Only the column,
    /// the query parameters and `href` matter.
    ///
    /// # Errors
    ///
    /// [`Error::MalformedSort`](crate::Error::MalformedSort) when the column has more than one relation separator.
    pub fn url(&self, request: &RequestState, options: &SortableOptions) -> Result<String> {
        let sort_column = column_of(&self.column, options)?;
        let (_, direction) = determine_direction(request, sort_column, &self.column, options);
        let mut query = self.query.clone();
        let direction = fixed_direction(direction, &mut query);
        let attributes: Vec<(String, String)> = self
            .attributes
            .iter()
            .filter(|(name, _)| name == "href")
            .cloned()
            .collect();

        Ok(build_url(
            &build_query(request, &query, &self.column, direction, options),
            &attributes,
            request,
        ))
    }

    fn formatted_title(&self, sort_column: &str, options: &SortableOptions) -> Title {
        match &self.title {
            Some(Title::Html(markup)) => Title::Html(markup.clone()),
            Some(Title::Text(text)) if !options.format_custom_titles => Title::Text(text.clone()),
            Some(Title::Text(text)) => Title::Text(options.formatting_function.apply(text)),
            None => Title::Text(options.formatting_function.apply(sort_column)),
        }
    }
}

/// The column part of a sort parameter: the part after the relation separator, or the parameter itself.
fn column_of<'a>(parameter: &'a str, options: &SortableOptions) -> Result<&'a str> {
    Ok(split_sort(parameter, &options.uri_relation_column_separator)?.map_or(parameter, |(_, column)| column))
}

/// The icon class and the direction the link points to.
fn determine_direction(
    request: &RequestState,
    sort_column: &str,
    parameter: &str,
    options: &SortableOptions,
) -> (String, Direction) {
    let sorted_now = (request.sort() == Some(parameter))
        .then(|| request.direction().and_then(Direction::parse_exact))
        .flatten();

    match sorted_now {
        Some(current) => {
            let suffix = match current {
                Direction::Asc => &options.asc_suffix,
                Direction::Desc => &options.desc_suffix,
            };

            (format!("{}{suffix}", options.icon_for(sort_column)), current.reverse())
        }
        None => (options.sortable_icon.clone(), options.default_direction_unsorted),
    }
}

/// A `direction` of `asc` or `desc` in the link's query parameters fixes the direction. Any other value is ignored.
/// The key is removed so it never reaches the query string twice.
fn fixed_direction(direction: Direction, query: &mut QueryParams) -> Direction {
    let fixed = query.get_str("direction").and_then(Direction::parse_exact);
    query.remove("direction");

    fixed.unwrap_or(direction)
}

fn trailing_tag(icon: &str, options: &SortableOptions) -> String {
    if !options.enable_icons {
        return "</a>".to_owned();
    }

    let separator = &options.icon_text_separator;
    let icon = format!("<i class=\"{}\"></i>", escape(icon));

    if options.clickable_icon {
        format!("{separator}{icon}</a>")
    } else {
        format!("</a>{separator}{icon}")
    }
}

/// The classes of the anchor. A `class` attribute is taken out of `attributes` and appended.
fn anchor_class(
    request: &RequestState,
    parameter: &str,
    attributes: &mut Vec<(String, String)>,
    options: &SortableOptions,
) -> Vec<String> {
    let mut class = Vec::new();
    let active = request.params().contains("sort") && request.sort() == Some(parameter);

    if let Some(anchor) = &options.anchor_class {
        class.push(anchor.clone());
    }

    if let (Some(active_class), true) = (&options.active_anchor_class, active) {
        class.push(active_class.clone());
    }

    if let (Some(prefix), true) = (&options.direction_anchor_class_prefix, active) {
        let suffix = if request.direction() == Some("asc") {
            &options.asc_suffix
        } else {
            &options.desc_suffix
        };

        class.push(format!("{prefix}{suffix}"));
    }

    if let Some(position) = attributes.iter().position(|(name, _)| name == "class") {
        let (_, own) = attributes.remove(position);
        class.extend(own.split(' ').filter(|part| !part.is_empty()).map(str::to_owned));
    }

    class
}

/// The current query string without `sort`, `direction` and `page`, plus the link's parameters, plus the new sort.
fn build_query(
    request: &RequestState,
    query: &QueryParams,
    parameter: &str,
    direction: Direction,
    options: &SortableOptions,
) -> String {
    let persisted: QueryParams = request
        .params()
        .except(&["sort", "direction", "page"])
        .iter()
        .filter(|(_, value)| !value.is_blank())
        .map(|(key, value)| (key.to_owned(), value.clone()))
        .collect();

    // By default the current request wins over the link's own parameters, which then only fill in missing keys. With
    // override_query_string the link wins, so it can change or (with null) drop a value.
    let mut merged = if options.override_query_string {
        query.merged_into(&persisted)
    } else {
        persisted.merged_into(query)
    };

    merged.set("sort", parameter);
    merged.set("direction", direction.as_str());

    merged.build()
}

fn attribute_string(attributes: &[(String, String)]) -> String {
    let mut out = String::new();

    for (name, value) in attributes {
        if name == "href" || !is_attribute_name(name) {
            continue;
        }

        out.push(' ');
        out.push_str(name);

        if !value.is_empty() {
            out.push_str("=\"");
            out.push_str(&escape(value));
            out.push('"');
        }
    }

    out
}

fn is_attribute_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '-' | '_' | ':' | '.' | '@'))
}

/// The target URL: the `href` attribute (or the current path) with the query string, and the fragment at the very end.
fn build_url(query: &str, attributes: &[(String, String)], request: &RequestState) -> String {
    let mut href = attributes
        .iter()
        .find(|(name, _)| name == "href")
        .map_or("", |(_, value)| value.as_str());
    let mut fragment = "";

    // A fragment must follow the query string: in "/page#tab?sort=x" the browser reads "tab?sort=x" as the fragment.
    if let Some(position) = href.find('#') {
        fragment = &href[position..];
        href = &href[..position];
    }

    if href.is_empty() {
        // Root-relative, so a request to /javascript://x/ can never become the href by being mistaken for an
        // absolute URL.
        let path = format!("/{}", request.path().trim_start_matches('/'));

        return format!("{}{path}?{query}{fragment}", request.base_url());
    }

    let separator = if href.contains('?') { '&' } else { '?' };

    format!("{}{separator}{query}{fragment}", to_url(href, request.base_url()))
}

/// Laravel's `url()` for a path: absolute URLs stay as they are, anything else is joined to the base URL.
fn to_url(path: &str, base_url: &str) -> String {
    if is_absolute(path) {
        return path.to_owned();
    }

    format!("{base_url}/{}", path.trim_start_matches('/'))
}

fn is_absolute(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();

    if ["#", "//", "mailto:", "tel:", "sms:", "http://", "https://"]
        .iter()
        .any(|prefix| lower.starts_with(prefix))
    {
        return true;
    }

    lower.split_once("://").is_some_and(|(scheme, _)| {
        !scheme.is_empty()
            && scheme.starts_with(|letter: char| letter.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '+' | '-' | '.'))
    })
}

/// `htmlspecialchars` with quotes, like Laravel's `e()`.
pub(crate) fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());

    for letter in value.chars() {
        match letter {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#039;"),
            other => out.push(other),
        }
    }

    out
}
