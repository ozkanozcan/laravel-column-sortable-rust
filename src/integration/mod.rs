//! The Laravel Rust integration, behind the `laravel` feature.
//!
//! Everything that touches the framework's API lives in this module so beta changes stay local. The core
//! ([`crate::SortableSpec`], [`crate::SortableLink`]) never depends on it.

mod config;
mod model;
mod provider;
mod request;
#[cfg(feature = "minijinja")]
mod view;

pub use config::ColumnSortableConfig;
pub use model::{SortHook, Sortable, SortableQuery, apply, hooked_spec, order, relations};
pub use provider::ColumnSortableServiceProvider;
pub use request::SortableRequest;
#[cfg(feature = "minijinja")]
pub use view::RememberRequest;
