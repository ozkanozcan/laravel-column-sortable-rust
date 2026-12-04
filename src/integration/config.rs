use ::laravel::config::Section;

use crate::direction::Direction;
use crate::options::{ColumnType, JoinType, SortableOptions, TitleFormat};

/// The `columnsortable` configuration, read from the environment (`config/columnsortable.php` in the PHP package).
///
/// Every field has the default of the PHP config. Change single fields in `src/app.rs` with
/// `config.section_mut::<ColumnSortableConfig>().asc_suffix = "-up".into()`, or add column types with
/// [`extra_columns`](Self::extra_columns).
#[derive(Debug, Clone, Section)]
pub struct ColumnSortableConfig {
    /// Column names of the `alpha` type.
    #[env("COLUMNSORTABLE_ALPHA_ROWS", separator = ",", default = vec!["description".to_owned(), "email".to_owned(), "name".to_owned(), "slug".to_owned()])]
    pub alpha_rows: Vec<String>,
    /// Icon class of a sorted `alpha` column.
    #[env("COLUMNSORTABLE_ALPHA_CLASS", default = "fa fa-sort-alpha")]
    pub alpha_class: String,
    /// Column names of the `amount` type.
    #[env("COLUMNSORTABLE_AMOUNT_ROWS", separator = ",", default = vec!["amount".to_owned(), "price".to_owned()])]
    pub amount_rows: Vec<String>,
    /// Icon class of a sorted `amount` column.
    #[env("COLUMNSORTABLE_AMOUNT_CLASS", default = "fa fa-sort-amount")]
    pub amount_class: String,
    /// Column names of the `numeric` type.
    #[env("COLUMNSORTABLE_NUMERIC_ROWS", separator = ",", default = vec!["created_at".to_owned(), "updated_at".to_owned(), "level".to_owned(), "id".to_owned(), "phone_number".to_owned()])]
    pub numeric_rows: Vec<String>,
    /// Icon class of a sorted `numeric` column.
    #[env("COLUMNSORTABLE_NUMERIC_CLASS", default = "fa fa-sort-numeric")]
    pub numeric_class: String,
    /// More column types, after the three above (set in code: the environment has no syntax for them).
    #[section(default = Vec::new())]
    pub extra_columns: Vec<ColumnType>,
    /// Render icons next to the links.
    #[env("COLUMNSORTABLE_ENABLE_ICONS", default = true)]
    pub enable_icons: bool,
    /// Icon class of a sorted column that matches no type.
    #[env("COLUMNSORTABLE_DEFAULT_ICON_SET", default = "fa fa-sort")]
    pub default_icon_set: String,
    /// Icon class of a column that is not sorted.
    #[env("COLUMNSORTABLE_SORTABLE_ICON", default = "fa fa-sort")]
    pub sortable_icon: String,
    /// Put the icon inside the anchor.
    #[env("COLUMNSORTABLE_CLICKABLE_ICON", default = false)]
    pub clickable_icon: bool,
    /// Text between link and icon.
    #[env("COLUMNSORTABLE_ICON_TEXT_SEPARATOR", default = " ")]
    pub icon_text_separator: String,
    /// Appended to the icon class when ascending (`-up` for Font Awesome 5).
    #[env("COLUMNSORTABLE_ASC_SUFFIX", default = "-asc")]
    pub asc_suffix: String,
    /// Appended to the icon class when descending (`-down` for Font Awesome 5).
    #[env("COLUMNSORTABLE_DESC_SUFFIX", default = "-desc")]
    pub desc_suffix: String,
    /// A class every anchor gets.
    #[env("COLUMNSORTABLE_ANCHOR_CLASS")]
    pub anchor_class: Option<String>,
    /// A class the anchor of the sorted column gets.
    #[env("COLUMNSORTABLE_ACTIVE_ANCHOR_CLASS")]
    pub active_anchor_class: Option<String>,
    /// Prefix of a direction class on the sorted column's anchor.
    #[env("COLUMNSORTABLE_DIRECTION_ANCHOR_CLASS_PREFIX")]
    pub direction_anchor_class_prefix: Option<String>,
    /// Separator between relation and column in `sort=relation.column`.
    #[env("COLUMNSORTABLE_URI_RELATION_COLUMN_SEPARATOR", default = ".")]
    pub uri_relation_column_separator: String,
    /// Applied to titles: `ucfirst`, `lcfirst`, `ucwords`, `strtolower`, `strtoupper` or `none`.
    #[env("COLUMNSORTABLE_FORMATTING_FUNCTION", default = TitleFormat::Ucfirst)]
    pub formatting_function: TitleFormat,
    /// Apply the formatting to custom titles too.
    #[env("COLUMNSORTABLE_FORMAT_CUSTOM_TITLES", default = true)]
    pub format_custom_titles: bool,
    /// Add the formatted title to the query string under this key.
    #[env("COLUMNSORTABLE_INJECT_TITLE_AS")]
    pub inject_title_as: Option<String>,
    /// Make a default sort visible to the links of the request.
    #[env("COLUMNSORTABLE_ALLOW_REQUEST_MODIFICATION", default = true)]
    pub allow_request_modification: bool,
    /// Direction of a default sort and of an invalid direction.
    #[env("COLUMNSORTABLE_DEFAULT_DIRECTION", default = Direction::Asc)]
    pub default_direction: Direction,
    /// Direction a link of a column that is not sorted yet points to.
    #[env("COLUMNSORTABLE_DEFAULT_DIRECTION_UNSORTED", default = Direction::Asc)]
    pub default_direction_unsorted: Direction,
    /// Use the first sortable column as the default sort.
    #[env("COLUMNSORTABLE_DEFAULT_FIRST_COLUMN", default = false)]
    pub default_first_column: bool,
    /// `left` or `inner` join for relation sorting.
    #[env("COLUMNSORTABLE_JOIN_TYPE", default = JoinType::Left)]
    pub join_type: JoinType,
    /// Let a link's own query parameters win over the current query string.
    #[env("COLUMNSORTABLE_OVERRIDE_QUERY_STRING", default = false)]
    pub override_query_string: bool,
}

impl ColumnSortableConfig {
    /// The framework-independent options of this section.
    #[must_use]
    pub fn options(&self) -> SortableOptions {
        let mut columns = vec![
            ColumnType::new("alpha", self.alpha_rows.clone(), self.alpha_class.clone()),
            ColumnType::new("amount", self.amount_rows.clone(), self.amount_class.clone()),
            ColumnType::new("numeric", self.numeric_rows.clone(), self.numeric_class.clone()),
        ];
        columns.extend(self.extra_columns.iter().cloned());

        SortableOptions {
            columns,
            enable_icons: self.enable_icons,
            default_icon_set: self.default_icon_set.clone(),
            sortable_icon: self.sortable_icon.clone(),
            clickable_icon: self.clickable_icon,
            icon_text_separator: self.icon_text_separator.clone(),
            asc_suffix: self.asc_suffix.clone(),
            desc_suffix: self.desc_suffix.clone(),
            anchor_class: self.anchor_class.clone().filter(|value| !value.is_empty()),
            active_anchor_class: self.active_anchor_class.clone().filter(|value| !value.is_empty()),
            direction_anchor_class_prefix: self
                .direction_anchor_class_prefix
                .clone()
                .filter(|value| !value.is_empty()),
            uri_relation_column_separator: self.uri_relation_column_separator.clone(),
            formatting_function: self.formatting_function,
            format_custom_titles: self.format_custom_titles,
            inject_title_as: self.inject_title_as.clone().filter(|value| !value.is_empty()),
            allow_request_modification: self.allow_request_modification,
            default_direction: self.default_direction,
            default_direction_unsorted: self.default_direction_unsorted,
            default_first_column: self.default_first_column,
            join_type: self.join_type,
            override_query_string: self.override_query_string,
        }
    }

    /// The options of the application's `columnsortable` section, or the defaults when
    /// [`ColumnSortableServiceProvider`](crate::ColumnSortableServiceProvider) is not registered.
    ///
    /// Call it inside the application (a handler, a job, a test with an `Application`).
    #[must_use]
    pub fn current() -> SortableOptions {
        ::laravel::config()
            .get::<Self>()
            .map(|section| section.options())
            .unwrap_or_default()
    }
}
