use thiserror::Error;

/// Errors of sorting and of building sortable links.
///
/// The first three variants mirror the exception codes of `Kyslik\ColumnSortable\Exceptions\ColumnSortableException`
/// (see [`Error::code`]). They are caused by user input (the `sort` query parameter), so catch them and answer with a
/// 400 or ignore the sorting.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Error {
    /// The sort parameter does not split into one relation and one column, as in `sort=detail..phone_number`
    /// (PHP code 0).
    #[error("the sort parameter `{0}` is not a column or a relation and a column")]
    MalformedSort(String),
    /// The relation name is not declared on the model (PHP code 1).
    #[error("`{0}` is not a sortable relation of the model")]
    UnknownRelation(String),
    /// The relation is declared but cannot be joined for sorting, for example a has-many relation (PHP code 2).
    #[error("the relation `{relation}` is a {kind} relation and cannot be joined for sorting")]
    NotJoinable {
        /// The relation name.
        relation: String,
        /// The relation kind, such as `has_many`.
        kind: String,
    },
    /// An option has a value that makes no sense.
    #[error("invalid option: {0}")]
    InvalidOption(String),
}

impl Error {
    /// The code of the PHP `ColumnSortableException` this error corresponds to: `0` malformed sort parameter, `1`
    /// relation not accepted, `2` relation not joinable. `None` for [`Error::InvalidOption`].
    #[must_use]
    pub fn code(&self) -> Option<u8> {
        match self {
            Self::MalformedSort(_) => Some(0),
            Self::UnknownRelation(_) => Some(1),
            Self::NotJoinable { .. } => Some(2),
            Self::InvalidOption(_) => None,
        }
    }
}

/// The result type of this crate.
pub type Result<T, E = Error> = std::result::Result<T, E>;
