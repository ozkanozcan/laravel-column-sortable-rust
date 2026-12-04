use ::laravel::config::{Config, Env};
use ::laravel::container::Registrar;
use ::laravel::foundation::ServiceProvider;

/// Registers the `columnsortable` config section. With the `minijinja` feature it also adds the `sortablelink()` and
/// `sortableurl()` view functions and the `web` middleware that feeds them the current request.
///
/// ```ignore
/// Application::configure().with_providers(|providers| {
///     providers.add(laravel_column_sortable::ColumnSortableServiceProvider);
/// })
/// ```
///
/// The provider is optional for the query scope: without it every setting has its default.
#[derive(Debug, Clone, Copy, Default)]
pub struct ColumnSortableServiceProvider;

impl ServiceProvider for ColumnSortableServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    #[cfg_attr(not(feature = "minijinja"), allow(unused_variables))]
    fn register(&self, app: &mut Registrar) {
        #[cfg(feature = "minijinja")]
        {
            app.middleware().web(|web| {
                web.append(crate::integration::view::RememberRequest);
            });
            app.views().minijinja(crate::integration::view::install);
        }
    }
}
