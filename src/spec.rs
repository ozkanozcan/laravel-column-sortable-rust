use std::fmt;
use std::sync::Arc;

use crate::direction::Direction;
use crate::error::{Error, Result};
use crate::options::SortableOptions;
use crate::plan::{ColumnRef, JoinOn, JoinPlan, OrderTerm, SortPlan};
use crate::request::SortInput;

type ColumnCheck = Arc<dyn Fn(&str) -> bool + Send + Sync>;

/// Which columns may be sorted by: the PHP model's `$sortable` array, or a function, or nothing.
#[derive(Clone, Default)]
struct Allowed {
    list: Option<Vec<String>>,
    check: Option<ColumnCheck>,
    aliases: Vec<String>,
}

impl Allowed {
    fn allows(&self, column: &str) -> bool {
        match (&self.list, &self.check) {
            (Some(list), _) => list.iter().any(|name| name == column),
            (None, Some(check)) => check(column),
            (None, None) => false,
        }
    }

    fn is_alias(&self, column: &str) -> bool {
        self.aliases.iter().any(|alias| alias == column)
    }
}

impl fmt::Debug for Allowed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Allowed")
            .field("list", &self.list)
            .field("check", &self.check.as_ref().map(|_| ".."))
            .field("aliases", &self.aliases)
            .finish()
    }
}

/// The kind of a relation and the keys that join it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelationKind {
    /// `hasOne`: the related table holds `foreign_key`, which points at the parent's `local_key`.
    HasOne {
        /// Column of the related table.
        foreign_key: String,
        /// Column of the parent table.
        local_key: String,
    },
    /// `belongsTo`: the parent holds `foreign_key`, which points at the related table's `owner_key`.
    BelongsTo {
        /// Column of the parent table.
        foreign_key: String,
        /// Column of the related table.
        owner_key: String,
    },
    /// `morphOne`: like `HasOne`, and only rows whose `morph_type` column equals `morph_class` join.
    MorphOne {
        /// Column of the related table.
        foreign_key: String,
        /// Column of the parent table.
        local_key: String,
        /// The type column of the related table.
        morph_type: String,
        /// The value of the type column for this parent (the morph map alias or class name).
        morph_class: String,
    },
    /// A relation that exists but cannot be joined for sorting (`hasMany`, `morphMany`, `morphTo`, ...). Sorting by
    /// it is [`Error::NotJoinable`]. The label names the kind in the error.
    Unsupported(String),
}

impl RelationKind {
    fn label(&self) -> &str {
        match self {
            Self::HasOne { .. } => "has_one",
            Self::BelongsTo { .. } => "belongs_to",
            Self::MorphOne { .. } => "morph_one",
            Self::Unsupported(label) => label,
        }
    }
}

/// A relation that `?sort=relation.column` may sort by. Laravel Rust's `#[has_one]` and `#[belongs_to]` fields do not
/// expose their keys, so the relation is declared here: this list is the PHP package's `$sortableRelations`.
///
/// ```
/// use laravel_column_sortable::RelationSpec;
///
/// let detail = RelationSpec::has_one("detail", "user_details", "user_id", "id").sortable(["address", "phone_number"]);
/// assert_eq!(detail.name(), "detail");
/// ```
#[derive(Debug, Clone)]
pub struct RelationSpec {
    name: String,
    related_table: String,
    kind: RelationKind,
    allowed: Allowed,
}

impl RelationSpec {
    fn new(name: impl Into<String>, related_table: impl Into<String>, kind: RelationKind) -> Self {
        Self {
            name: name.into(),
            related_table: related_table.into(),
            kind,
            allowed: Allowed::default(),
        }
    }

    /// A `hasOne` relation: `related_table.foreign_key = parent.local_key`.
    pub fn has_one(
        name: impl Into<String>,
        related_table: impl Into<String>,
        foreign_key: impl Into<String>,
        local_key: impl Into<String>,
    ) -> Self {
        Self::new(
            name,
            related_table,
            RelationKind::HasOne {
                foreign_key: foreign_key.into(),
                local_key: local_key.into(),
            },
        )
    }

    /// A `belongsTo` relation: `parent.foreign_key = related_table.owner_key`.
    pub fn belongs_to(
        name: impl Into<String>,
        related_table: impl Into<String>,
        foreign_key: impl Into<String>,
        owner_key: impl Into<String>,
    ) -> Self {
        Self::new(
            name,
            related_table,
            RelationKind::BelongsTo {
                foreign_key: foreign_key.into(),
                owner_key: owner_key.into(),
            },
        )
    }

    /// A `morphOne` relation: `related_table.foreign_key = parent.local_key` and
    /// `related_table.morph_type = morph_class`.
    pub fn morph_one(
        name: impl Into<String>,
        related_table: impl Into<String>,
        foreign_key: impl Into<String>,
        local_key: impl Into<String>,
        morph_type: impl Into<String>,
        morph_class: impl Into<String>,
    ) -> Self {
        Self::new(
            name,
            related_table,
            RelationKind::MorphOne {
                foreign_key: foreign_key.into(),
                local_key: local_key.into(),
                morph_type: morph_type.into(),
                morph_class: morph_class.into(),
            },
        )
    }

    /// A relation that exists but cannot be sorted by (`has_many`, `morph_many`, `morph_to`, ...): the request gets
    /// [`Error::NotJoinable`] (code 2) instead of the "unknown relation" error (code 1).
    pub fn unsupported(name: impl Into<String>, kind: impl Into<String>) -> Self {
        Self::new(name, String::new(), RelationKind::Unsupported(kind.into()))
    }

    /// The columns of the related table that may be sorted by (`$sortable` of the related model).
    #[must_use]
    pub fn sortable<I, S>(mut self, columns: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.allowed.list = Some(columns.into_iter().map(Into::into).collect());
        self
    }

    /// Decide per column with a function, for example against the related model's real columns.
    #[must_use]
    pub fn sortable_with(mut self, check: impl Fn(&str) -> bool + Send + Sync + 'static) -> Self {
        self.allowed.check = Some(Arc::new(check));
        self
    }

    /// Aliases of the related model (`$sortableAs`): sorted by without a table prefix and without a column check.
    #[must_use]
    pub fn sortable_as<I, S>(mut self, aliases: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.allowed.aliases = aliases.into_iter().map(Into::into).collect();
        self
    }

    /// The relation name used in `sort=name.column`.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The related table.
    #[must_use]
    pub fn related_table(&self) -> &str {
        &self.related_table
    }

    /// The relation kind.
    #[must_use]
    pub fn kind(&self) -> &RelationKind {
        &self.kind
    }
}

/// What a model lets requests sort by. This is the PHP model's `$sortable`, `$sortableAs`, `$sortableRelations` and
/// `{column}Sortable` hooks as data, so the core can resolve a request without the framework.
///
/// ```
/// use laravel_column_sortable::{RelationSpec, SortableSpec};
///
/// let users = SortableSpec::new("users")
///     .sortable(["id", "name", "email", "created_at"])
///     .sortable_as(["posts_count"])
///     .relation(RelationSpec::has_one("detail", "user_details", "user_id", "id").sortable(["address"]));
///
/// assert!(users.allows("name"));
/// assert!(!users.allows("password"));
/// ```
#[derive(Debug, Clone)]
pub struct SortableSpec {
    table: String,
    allowed: Allowed,
    relations: Vec<RelationSpec>,
    hooks: Vec<String>,
}

impl SortableSpec {
    /// A spec for `table` that allows nothing yet. Add columns with [`sortable`](Self::sortable) (or
    /// [`sortable_with`](Self::sortable_with)): unlike the PHP package there is no database look-up to fall back on.
    pub fn new(table: impl Into<String>) -> Self {
        Self {
            table: table.into(),
            allowed: Allowed::default(),
            relations: Vec::new(),
            hooks: Vec::new(),
        }
    }

    /// The columns that may be sorted by (`$sortable`).
    #[must_use]
    pub fn sortable<I, S>(mut self, columns: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.allowed.list = Some(columns.into_iter().map(Into::into).collect());
        self
    }

    /// Decide per column with a function. It is used when no [`sortable`](Self::sortable) list is set.
    #[must_use]
    pub fn sortable_with(mut self, check: impl Fn(&str) -> bool + Send + Sync + 'static) -> Self {
        self.allowed.check = Some(Arc::new(check));
        self
    }

    /// Aliases (`$sortableAs`): sorted by as they are, without a table prefix and without a column check. Use them
    /// for `select name as nick_name` and for `with_count` columns.
    #[must_use]
    pub fn sortable_as<I, S>(mut self, aliases: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.allowed.aliases = aliases.into_iter().map(Into::into).collect();
        self
    }

    /// Declare a relation that may be sorted by (`$sortableRelations`).
    #[must_use]
    pub fn relation(mut self, relation: RelationSpec) -> Self {
        self.relations.push(relation);
        self
    }

    /// Mark a sort parameter as handled by a hook (the PHP `{column}Sortable` method): `column` for a column of this
    /// model, `relation.column` for a relation column. [`SortPlan::hook`] then names it and no `order by` is planned.
    #[must_use]
    pub fn hook(mut self, parameter: impl Into<String>) -> Self {
        self.hooks.push(parameter.into());
        self
    }

    /// The table of the model.
    #[must_use]
    pub fn table(&self) -> &str {
        &self.table
    }

    /// Whether `column` may be sorted by (a real column, not an alias).
    #[must_use]
    pub fn allows(&self, column: &str) -> bool {
        self.allowed.allows(column)
    }

    /// The first listed sortable column, used by `default_first_column`.
    #[must_use]
    pub fn first_column(&self) -> Option<&str> {
        self.allowed
            .list
            .as_ref()
            .and_then(|list| list.first())
            .map(String::as_str)
    }

    /// Resolve a request into a plan: the join, the `order by` or the hook to call.
    ///
    /// Without a `sort` (or with an empty one) the plan is empty. A direction that is not `asc` or `desc` becomes
    /// `options.default_direction`. A column that is neither allowed nor an alias plans no ordering (the request is
    /// ignored), like the PHP scope.
    ///
    /// # Errors
    ///
    /// [`Error::MalformedSort`] (code 0), [`Error::UnknownRelation`] (code 1) or [`Error::NotJoinable`] (code 2).
    pub fn plan(&self, input: &SortInput, options: &SortableOptions) -> Result<SortPlan> {
        let Some(sort) = input.sort.as_deref().filter(|sort| !sort.is_empty()) else {
            return Ok(SortPlan::default());
        };

        let direction = input
            .direction
            .as_deref()
            .and_then(Direction::parse_lenient)
            .unwrap_or(options.default_direction);

        let separator = options.uri_relation_column_separator.as_str();
        let parts = split_sort(sort, separator)?;
        let mut plan = SortPlan::default();

        let (allowed, order_table, column) = match parts {
            None => (&self.allowed, self.table.clone(), sort),
            Some((relation_name, column)) => {
                let relation = self.relation_named(relation_name)?;
                let (join, alias) = self.join(relation, options)?;

                plan.join = Some(join);

                (&relation.allowed, alias, column)
            }
        };

        if self.hooks.iter().any(|hook| hook == sort) {
            plan.hook = Some(sort.to_owned());
            plan.direction = direction;

            return Ok(plan);
        }

        if allowed.is_alias(column) {
            plan.order = Some(OrderTerm {
                table: None,
                column: column.to_owned(),
                direction,
            });
        } else if allowed.allows(column) {
            plan.order = Some(OrderTerm {
                table: Some(order_table),
                column: column.to_owned(),
                direction,
            });
        } else {
            // Nothing to order by: do not join a table for it either.
            plan.join = None;
        }

        plan.direction = direction;

        Ok(plan)
    }

    fn relation_named(&self, name: &str) -> Result<&RelationSpec> {
        if !is_identifier(name) {
            return Err(Error::UnknownRelation(name.to_owned()));
        }

        self.relations
            .iter()
            .find(|relation| relation.name == name)
            .ok_or_else(|| Error::UnknownRelation(name.to_owned()))
    }

    /// The join of a relation and the name the related table has in it.
    fn join(&self, relation: &RelationSpec, options: &SortableOptions) -> Result<(JoinPlan, String)> {
        // A self-referencing relation joins an alias of the table, never the base table: where clauses and global
        // scopes written against "table.column" must keep filtering the listed rows.
        let alias = if relation.related_table == self.table {
            format!("sortable_{}", self.table)
        } else {
            relation.related_table.clone()
        };
        let aliased = (alias != relation.related_table).then(|| alias.clone());
        let related = |column: &str| ColumnRef::new(&alias, column);
        let parent = |column: &str| ColumnRef::new(&self.table, column);

        let mut on = Vec::new();

        match &relation.kind {
            RelationKind::HasOne { foreign_key, local_key } => {
                on.push(JoinOn::Columns {
                    left: parent(local_key),
                    right: related(foreign_key),
                });
            }
            RelationKind::BelongsTo { foreign_key, owner_key } => {
                on.push(JoinOn::Columns {
                    left: parent(foreign_key),
                    right: related(owner_key),
                });
            }
            RelationKind::MorphOne {
                foreign_key,
                local_key,
                morph_type,
                morph_class,
            } => {
                on.push(JoinOn::Columns {
                    left: parent(local_key),
                    right: related(foreign_key),
                });
                on.push(JoinOn::Equals {
                    column: related(morph_type),
                    value: morph_class.clone(),
                });
            }
            RelationKind::Unsupported(_) => {
                return Err(Error::NotJoinable {
                    relation: relation.name.clone(),
                    kind: relation.kind.label().to_owned(),
                });
            }
        }

        Ok((
            JoinPlan {
                join_type: options.join_type,
                table: relation.related_table.clone(),
                alias: aliased,
                on,
            },
            alias,
        ))
    }
}

/// Split `sort` at the relation separator. `None` when it has no separator, `(relation, column)` when it has exactly
/// one, [`Error::MalformedSort`] otherwise.
pub(crate) fn split_sort<'a>(sort: &'a str, separator: &str) -> Result<Option<(&'a str, &'a str)>> {
    if separator.is_empty() || !sort.contains(separator) {
        return Ok(None);
    }

    let mut parts = sort.split(separator);

    match (parts.next(), parts.next(), parts.next()) {
        (Some(relation), Some(column), None) => Ok(Some((relation, column))),
        _ => Err(Error::MalformedSort(sort.to_owned())),
    }
}

fn is_identifier(name: &str) -> bool {
    let mut letters = name.chars();

    letters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && letters.all(|letter| letter.is_ascii_alphanumeric() || letter == '_')
}
