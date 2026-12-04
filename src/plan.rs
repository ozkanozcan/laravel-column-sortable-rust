use crate::direction::Direction;
use crate::options::JoinType;

/// A column with the table (or alias) it is read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnRef {
    /// Table or alias.
    pub table: String,
    /// Column name.
    pub column: String,
}

impl ColumnRef {
    pub(crate) fn new(table: &str, column: &str) -> Self {
        Self {
            table: table.to_owned(),
            column: column.to_owned(),
        }
    }

    /// `table.column`.
    #[must_use]
    pub fn qualified(&self) -> String {
        format!("{}.{}", self.table, self.column)
    }
}

/// One condition of a join.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JoinOn {
    /// `left = right`.
    Columns {
        /// Column of the listed table.
        left: ColumnRef,
        /// Column of the joined table.
        right: ColumnRef,
    },
    /// `column = 'value'` (the type column of a morph relation).
    Equals {
        /// Column of the joined table.
        column: ColumnRef,
        /// The value.
        value: String,
    },
}

/// The join a relation sort needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinPlan {
    /// `left` or `inner`.
    pub join_type: JoinType,
    /// The related table.
    pub table: String,
    /// The alias of the related table in a self-join (`sortable_<table>`), `None` otherwise.
    pub alias: Option<String>,
    /// The conditions, all joined with `and`.
    pub on: Vec<JoinOn>,
}

impl JoinPlan {
    /// The name the joined table has in the query: the alias or the table.
    #[must_use]
    pub fn name(&self) -> &str {
        self.alias.as_deref().unwrap_or(&self.table)
    }
}

/// One `order by` term.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderTerm {
    /// The table to qualify the column with. `None` for an alias (`$sortableAs`), which is ordered as it is.
    pub table: Option<String>,
    /// The column or alias.
    pub column: String,
    /// The direction.
    pub direction: Direction,
}

impl OrderTerm {
    /// `table.column` or the bare alias.
    #[must_use]
    pub fn qualified(&self) -> String {
        match &self.table {
            Some(table) => format!("{table}.{}", self.column),
            None => self.column.clone(),
        }
    }
}

/// What a request asks the query to do, as plain data. The Laravel integration applies it to a query builder; other
/// code can turn it into SQL of its own.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SortPlan {
    /// The join to add before ordering, for a relation column.
    pub join: Option<JoinPlan>,
    /// The ordering, unless a hook takes over.
    pub order: Option<OrderTerm>,
    /// The sort parameter whose hook must be called (`SortableSpec::hook`), with [`direction`](Self::direction).
    pub hook: Option<String>,
    /// The direction after validation.
    pub direction: Direction,
}

impl SortPlan {
    /// Whether the plan changes nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.join.is_none() && self.order.is_none() && self.hook.is_none()
    }
}
