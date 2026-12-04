use std::fmt;
use std::str::FromStr;

use crate::direction::Direction;
use crate::error::Error;

/// How the joined table of a relation sort is attached: `join` or `leftJoin` in the PHP package.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum JoinType {
    /// `inner join`: parents without a related row disappear from the result.
    Inner,
    /// `left join` (default): parents without a related row stay and sort as NULL.
    #[default]
    Left,
}

impl FromStr for JoinType {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.to_ascii_lowercase().as_str() {
            "left" | "leftjoin" | "left_join" => Ok(Self::Left),
            "inner" | "join" => Ok(Self::Inner),
            _ => Err(Error::InvalidOption(format!(
                "`{value}` is not a join type (left or inner)"
            ))),
        }
    }
}

/// The function applied to link titles (`formatting_function`). The PHP package takes the name of a PHP function,
/// this crate the same names it is likely to be used with, or any `fn(&str) -> String`.
#[derive(Clone, Copy, Default)]
pub enum TitleFormat {
    /// Leave titles alone (`null` in PHP).
    None,
    /// Upper-case the first ASCII letter, like PHP's `ucfirst` (default).
    #[default]
    Ucfirst,
    /// Lower-case the first ASCII letter (`lcfirst`).
    Lcfirst,
    /// Upper-case the first ASCII letter of every word (`ucwords`).
    Ucwords,
    /// Lower-case everything (`strtolower`).
    Lower,
    /// Upper-case everything (`strtoupper`).
    Upper,
    /// Any function.
    Custom(fn(&str) -> String),
}

impl TitleFormat {
    /// Apply the format.
    #[must_use]
    pub fn apply(&self, title: &str) -> String {
        match self {
            Self::None => title.to_owned(),
            Self::Ucfirst => map_first(title, |letter| letter.to_ascii_uppercase()),
            Self::Lcfirst => map_first(title, |letter| letter.to_ascii_lowercase()),
            Self::Ucwords => {
                let mut out = String::with_capacity(title.len());
                let mut start = true;
                for letter in title.chars() {
                    if start {
                        out.push(letter.to_ascii_uppercase());
                    } else {
                        out.push(letter);
                    }
                    start = matches!(letter, ' ' | '\t' | '\r' | '\n' | '\u{c}' | '\u{b}');
                }
                out
            }
            Self::Lower => title.to_lowercase(),
            Self::Upper => title.to_uppercase(),
            Self::Custom(function) => function(title),
        }
    }
}

fn map_first(title: &str, map: impl Fn(char) -> char) -> String {
    let mut letters = title.chars();

    match letters.next() {
        Some(first) => {
            let mut out = String::with_capacity(title.len());
            out.push(map(first));
            out.push_str(letters.as_str());
            out
        }
        None => String::new(),
    }
}

impl fmt::Debug for TitleFormat {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => formatter.write_str("None"),
            Self::Ucfirst => formatter.write_str("Ucfirst"),
            Self::Lcfirst => formatter.write_str("Lcfirst"),
            Self::Ucwords => formatter.write_str("Ucwords"),
            Self::Lower => formatter.write_str("Lower"),
            Self::Upper => formatter.write_str("Upper"),
            Self::Custom(_) => formatter.write_str("Custom(..)"),
        }
    }
}

impl PartialEq for TitleFormat {
    fn eq(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
            && match (self, other) {
                (Self::Custom(left), Self::Custom(right)) => std::ptr::fn_addr_eq(*left, *right),
                _ => true,
            }
    }
}

impl FromStr for TitleFormat {
    type Err = Error;

    /// `none`, `null` and the empty string turn formatting off. Names are the PHP functions `ucfirst`, `lcfirst`,
    /// `ucwords`, `strtolower` (`lower`) and `strtoupper` (`upper`).
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "" | "none" | "null" | "false" => Ok(Self::None),
            "ucfirst" => Ok(Self::Ucfirst),
            "lcfirst" => Ok(Self::Lcfirst),
            "ucwords" => Ok(Self::Ucwords),
            "strtolower" | "lower" | "lowercase" => Ok(Self::Lower),
            "strtoupper" | "upper" | "uppercase" => Ok(Self::Upper),
            other => Err(Error::InvalidOption(format!(
                "`{other}` is not a title format (none, ucfirst, lcfirst, ucwords, strtolower, strtoupper)"
            ))),
        }
    }
}

/// One entry of the `columns` option: the column names of a type and the icon class they get when sorted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnType {
    /// The type name, such as `alpha`.
    pub name: String,
    /// The column names of this type (`rows` in the PHP config).
    pub rows: Vec<String>,
    /// The icon class of a sorted column of this type.
    pub class: String,
}

impl ColumnType {
    /// A column type.
    pub fn new<I, S>(name: impl Into<String>, rows: I, class: impl Into<String>) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            name: name.into(),
            rows: rows.into_iter().map(Into::into).collect(),
            class: class.into(),
        }
    }
}

/// The framework-independent settings of sorting and links: every key of `config/columnsortable.php`.
///
/// ```
/// use laravel_column_sortable::SortableOptions;
///
/// let options = SortableOptions::default();
/// assert_eq!(options.default_direction.as_str(), "asc");
/// assert_eq!(options.asc_suffix, "-asc");
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct SortableOptions {
    /// Column types and their icon classes. A later type wins when a column is listed in several.
    pub columns: Vec<ColumnType>,
    /// Render an icon next to the link.
    pub enable_icons: bool,
    /// The icon class of a sorted column that is none of the `columns` types.
    pub default_icon_set: String,
    /// The icon class of a column that is not sorted.
    pub sortable_icon: String,
    /// Put the icon inside the anchor so it is clickable.
    pub clickable_icon: bool,
    /// Text between the link and the icon.
    pub icon_text_separator: String,
    /// Appended to the icon class when ascending.
    pub asc_suffix: String,
    /// Appended to the icon class when descending.
    pub desc_suffix: String,
    /// A class every anchor gets.
    pub anchor_class: Option<String>,
    /// A class the anchor of the sorted column gets.
    pub active_anchor_class: Option<String>,
    /// A prefix for a class that names the direction (`prefix` + suffix) on the sorted column's anchor.
    pub direction_anchor_class_prefix: Option<String>,
    /// Separator between relation and column in `sort=relation.column`.
    pub uri_relation_column_separator: String,
    /// Applied to link titles.
    pub formatting_function: TitleFormat,
    /// Apply the formatting to custom titles too, not only to column names.
    pub format_custom_titles: bool,
    /// Add the formatted title to the request's query under this key (`inject_title_as`).
    pub inject_title_as: Option<String>,
    /// Make a default sort visible to the links of the same request.
    pub allow_request_modification: bool,
    /// The direction of a default sort and of an invalid direction.
    pub default_direction: Direction,
    /// The direction a link of a column that is not sorted yet points to.
    pub default_direction_unsorted: Direction,
    /// Use the first sortable column as the default sort.
    pub default_first_column: bool,
    /// `left` (default) or `inner` join for relation sorting.
    pub join_type: JoinType,
    /// Let the link's own query parameters win over the current query string.
    pub override_query_string: bool,
}

impl Default for SortableOptions {
    fn default() -> Self {
        Self {
            columns: vec![
                ColumnType::new("alpha", ["description", "email", "name", "slug"], "fa fa-sort-alpha"),
                ColumnType::new("amount", ["amount", "price"], "fa fa-sort-amount"),
                ColumnType::new(
                    "numeric",
                    ["created_at", "updated_at", "level", "id", "phone_number"],
                    "fa fa-sort-numeric",
                ),
            ],
            enable_icons: true,
            default_icon_set: "fa fa-sort".to_owned(),
            sortable_icon: "fa fa-sort".to_owned(),
            clickable_icon: false,
            icon_text_separator: " ".to_owned(),
            asc_suffix: "-asc".to_owned(),
            desc_suffix: "-desc".to_owned(),
            anchor_class: None,
            active_anchor_class: None,
            direction_anchor_class_prefix: None,
            uri_relation_column_separator: ".".to_owned(),
            formatting_function: TitleFormat::Ucfirst,
            format_custom_titles: true,
            inject_title_as: None,
            allow_request_modification: true,
            default_direction: Direction::Asc,
            default_direction_unsorted: Direction::Asc,
            default_first_column: false,
            join_type: JoinType::Left,
            override_query_string: false,
        }
    }
}

impl SortableOptions {
    /// The icon class of a sorted column: the class of the last column type that lists `column`, or
    /// `default_icon_set`.
    #[must_use]
    pub fn icon_for(&self, column: &str) -> &str {
        let mut icon = self.default_icon_set.as_str();

        for column_type in &self.columns {
            if column_type.rows.iter().any(|row| row == column) {
                icon = column_type.class.as_str();
            }
        }

        icon
    }

    /// Use Font Awesome 5 suffixes (`-up`, `-down`) instead of the Font Awesome 4 ones.
    #[must_use]
    pub fn font_awesome_5(mut self) -> Self {
        self.asc_suffix = "-up".to_owned();
        self.desc_suffix = "-down".to_owned();
        self
    }
}
