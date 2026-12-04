use ::laravel::db::{Builder, Condition, Order, col};
use ::laravel::http::Request;
use ::laravel::model::Model;

use crate::direction::Direction;
use crate::error::Result;
use crate::integration::config::ColumnSortableConfig;
use crate::integration::request::{SortableRequest, remember};
use crate::options::{JoinType, SortableOptions};
use crate::plan::{JoinOn, JoinPlan, SortPlan};
use crate::request::{DefaultSort, RequestState};
use crate::spec::SortableSpec;

/// A `{column}Sortable` hook of the PHP package: custom joins and ordering for one sort parameter.
///
/// ```ignore
/// fn sortable_hooks() -> Vec<SortHook<Self>> {
///     vec![SortHook::new("address", |query, direction| {
///         query
///             .left_join("user_details", col("users.id").eq(col("user_details.user_id")))
///             .order_by(order("user_details.address", direction))
///     })]
/// }
/// ```
pub struct SortHook<M: Model> {
    /// The sort parameter: `address`, or `detail.address` for a relation column.
    pub parameter: &'static str,
    /// Applies the joins and the ordering.
    pub apply: fn(Builder<M>, Direction) -> Builder<M>,
}

impl<M: Model> SortHook<M> {
    /// A hook for `parameter`.
    #[must_use]
    pub const fn new(parameter: &'static str, apply: fn(Builder<M>, Direction) -> Builder<M>) -> Self {
        Self { parameter, apply }
    }
}

impl<M: Model> Clone for SortHook<M> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<M: Model> Copy for SortHook<M> {}

impl<M: Model> std::fmt::Debug for SortHook<M> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_tuple("SortHook").field(&self.parameter).finish()
    }
}

/// A model that requests may sort by: the PHP `Sortable` trait.
///
/// Every method has a default, so `impl Sortable for User {}` makes every column of the model sortable. Narrow it
/// down by overriding [`sortable`](Self::sortable), which is the model's `$sortable`, `$sortableAs` and
/// `$sortableRelations` in one place:
///
/// ```ignore
/// impl Sortable for User {
///     fn sortable() -> SortableSpec {
///         SortableSpec::new("users")
///             .sortable(["id", "name", "email", "created_at"])
///             .sortable_as(["posts_count"])
///             .relation(relations::has_one::<User, UserDetail>("detail", "user_id").sortable(["phone_number"]))
///     }
/// }
/// ```
pub trait Sortable: Model {
    /// What requests may sort by. The default allows every column of the model, which is what the PHP package does
    /// when `$sortable` is not defined (it asks the schema, this crate asks the model).
    #[must_use]
    fn sortable() -> SortableSpec {
        SortableSpec::new(Self::META.table).sortable(Self::META.columns.iter().map(|field| field.name))
    }

    /// The hooks, by sort parameter. The spec must name the same parameters: use [`SortHook`] here and let
    /// [`hooked_spec`] add them, or call [`SortableSpec::hook`] yourself.
    #[must_use]
    fn sortable_hooks() -> Vec<SortHook<Self>> {
        Vec::new()
    }
}

/// The model's spec with the parameters of its hooks marked.
#[must_use]
pub fn hooked_spec<M: Sortable>() -> SortableSpec {
    M::sortable_hooks()
        .into_iter()
        .fold(M::sortable(), |spec, hook| spec.hook(hook.parameter))
}

/// Relation specs from model types, with the keys the framework does not expose spelled out once.
pub mod relations {
    use ::laravel::model::Model;

    use crate::spec::RelationSpec;

    /// A `hasOne` of `P` to `R`: `r.foreign_key = p.<key of P>`. Every column of `R` may be sorted by.
    #[must_use]
    pub fn has_one<P: Model, R: Model>(name: &str, foreign_key: &str) -> RelationSpec {
        RelationSpec::has_one(name, R::META.table, foreign_key, P::META.key.name())
            .sortable(R::META.columns.iter().map(|field| field.name))
    }

    /// A `belongsTo` of `P` to `R`: `p.foreign_key = r.<key of R>`. Every column of `R` may be sorted by.
    #[must_use]
    pub fn belongs_to<P: Model, R: Model>(name: &str, foreign_key: &str) -> RelationSpec {
        RelationSpec::belongs_to(name, R::META.table, foreign_key, R::META.key.name())
            .sortable(R::META.columns.iter().map(|field| field.name))
    }

    /// A `morphOne` of `P` to `R` with the type column `<name>_type` and the id column `<name>_id` (`morph_name`
    /// such as `imageable`). Only rows whose type column equals `P`'s morph name join.
    #[must_use]
    pub fn morph_one<P: Model, R: Model>(name: &str, morph_name: &str) -> RelationSpec {
        RelationSpec::morph_one(
            name,
            R::META.table,
            format!("{morph_name}_id"),
            P::META.key.name(),
            format!("{morph_name}_type"),
            P::META.morph,
        )
        .sortable(R::META.columns.iter().map(|field| field.name))
    }
}

/// The `sortable()` scope on a model query.
pub trait SortableQuery<M: Sortable>: Sized {
    /// Sort by the request's `sort` and `direction`.
    ///
    /// # Errors
    ///
    /// [`Error::MalformedSort`](crate::Error::MalformedSort), [`Error::UnknownRelation`](crate::Error::UnknownRelation)
    /// or [`Error::NotJoinable`](crate::Error::NotJoinable) for a `sort` the model does not accept. They come from
    /// user input: answer with a 400 or ignore the sorting.
    fn sortable(self, request: &Request) -> Result<Self>;

    /// Like [`sortable`](Self::sortable), with a default sort for requests without `sort` and `direction`.
    ///
    /// # Errors
    ///
    /// The errors of [`sortable`](Self::sortable).
    fn sortable_default(self, request: &Request, default: DefaultSort) -> Result<Self>;

    /// The scope with everything explicit: the request state, the default and the options. The `request` is updated
    /// when a default sort applies and `allow_request_modification` is on.
    ///
    /// # Errors
    ///
    /// The errors of [`sortable`](Self::sortable).
    fn sortable_with(
        self,
        request: &mut RequestState,
        default: Option<&DefaultSort>,
        options: &SortableOptions,
    ) -> Result<Self>;
}

impl<M: Sortable> SortableQuery<M> for Builder<M> {
    fn sortable(self, request: &Request) -> Result<Self> {
        scope(self, request, None)
    }

    fn sortable_default(self, request: &Request, default: DefaultSort) -> Result<Self> {
        scope(self, request, Some(&default))
    }

    fn sortable_with(
        self,
        request: &mut RequestState,
        default: Option<&DefaultSort>,
        options: &SortableOptions,
    ) -> Result<Self> {
        let plan = hooked_spec::<M>().resolve(request, default, options)?;

        Ok(apply(self, &plan))
    }
}

fn scope<M: Sortable>(query: Builder<M>, request: &Request, default: Option<&DefaultSort>) -> Result<Builder<M>> {
    let mut state = request.sort_state();
    let before = state.clone();
    let query = query.sortable_with(&mut state, default, &ColumnSortableConfig::current())?;

    // A default sort changed the state: the links later in this request show the column as sorted.
    if state != before {
        remember(&state);
    }

    Ok(query)
}

/// An `order by` term for a column name (`table.column` or an alias) and a direction.
#[must_use]
pub fn order(column: impl AsRef<str>, direction: Direction) -> Order {
    match direction {
        Direction::Asc => col(column).asc(),
        Direction::Desc => col(column).desc(),
    }
}

/// Apply a plan to a model query: the join, then the hook or the `order by`.
pub fn apply<M: Sortable>(query: Builder<M>, plan: &SortPlan) -> Builder<M> {
    let mut query = query;

    if let Some(join) = &plan.join {
        query = add_join(query, join);
    }

    if let Some(parameter) = &plan.hook {
        if let Some(hook) = M::sortable_hooks().into_iter().find(|hook| hook.parameter == parameter) {
            return (hook.apply)(query, plan.direction);
        }

        return query;
    }

    match &plan.order {
        Some(term) => query.order_by(order(term.qualified(), term.direction)),
        None => query,
    }
}

fn add_join<M: Model>(query: Builder<M>, join: &JoinPlan) -> Builder<M> {
    let source = match &join.alias {
        Some(alias) => format!("{} as {alias}", join.table),
        None => join.table.clone(),
    };

    let mut conditions: Option<Condition> = None;

    for on in &join.on {
        let condition = match on {
            JoinOn::Columns { left, right } => col(left.qualified()).eq(col(right.qualified())),
            JoinOn::Equals { column, value } => col(column.qualified()).eq(value.as_str()),
        };

        conditions = Some(match conditions {
            Some(previous) => previous & condition,
            None => condition,
        });
    }

    let Some(conditions) = conditions else {
        return query;
    };

    match join.join_type {
        JoinType::Left => query.left_join(source, conditions),
        JoinType::Inner => query.join(source, conditions),
    }
}
