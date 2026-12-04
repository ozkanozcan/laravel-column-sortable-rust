//! Column sorting for [Laravel Rust](https://laravel.com/rust), the counterpart of the PHP package
//! `kyslik/column-sortable`.
//!
//! The crate has two layers:
//!
//! - The **core** ([`SortableSpec`], [`RelationSpec`], [`SortableLink`], [`SortableOptions`], [`QueryParams`]) does not
//!   depend on any framework and compiles with `--no-default-features`. A [`SortableSpec`] says which columns a model
//!   lets requests sort by (the PHP `$sortable`, `$sortableAs` and `$sortableRelations`), turns the `sort` and
//!   `direction` of a request into a [`SortPlan`] (join, `order by`, hook) and [`SortableLink`] renders the sortable
//!   table header links with icons, query string handling and fixed directions.
//! - The **`laravel` feature** (on by default) adds the integration in [`integration`]: the `columnsortable` config
//!   section, [`ColumnSortableServiceProvider`], the `Sortable` model trait that adds `.sortable(..)` to a model
//!   query, request helpers and, with the `minijinja` feature, the `sortablelink()` and `sortableurl()` view
//!   functions.
//!
//! ```
//! use laravel_column_sortable::{RequestState, SortableLink, SortableOptions, SortableSpec};
//!
//! let users = SortableSpec::new("users").sortable(["id", "name", "email"]);
//! let options = SortableOptions::default();
//! let mut request = RequestState::new("/users", "sort=name&direction=desc");
//!
//! let plan = users.resolve(&mut request, None, &options).unwrap();
//! assert_eq!(plan.order.unwrap().qualified(), "users.name");
//!
//! let link = SortableLink::new("name").render(&mut request, &options).unwrap();
//! assert!(link.contains("direction=asc"));
//! ```

mod direction;
mod error;
mod link;
mod options;
mod plan;
mod query;
mod request;
mod spec;

#[cfg(feature = "laravel")]
pub mod integration;

pub use direction::Direction;
pub use error::{Error, Result};
pub use link::{SortableLink, Title};
pub use options::{ColumnType, JoinType, SortableOptions, TitleFormat};
pub use plan::{ColumnRef, JoinOn, JoinPlan, OrderTerm, SortPlan};
pub use query::{QueryParams, QueryValue};
pub use request::{DefaultSort, RequestState, SortInput};
pub use spec::{RelationKind, RelationSpec, SortableSpec};

#[cfg(feature = "laravel")]
pub use integration::{
    ColumnSortableConfig, ColumnSortableServiceProvider, SortHook, Sortable, SortableQuery, SortableRequest,
};
