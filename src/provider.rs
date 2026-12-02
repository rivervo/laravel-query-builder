//! The service provider: `QueryBuilderServiceProvider` in the PHP package.

use laravel::config::{Config, Env};
use laravel::foundation::ServiceProvider;

/// Registers the [`QueryBuilderConfig`](crate::QueryBuilderConfig) section with its defaults,
/// like the PHP package's `config/query-builder.php`:
///
/// ```ignore
/// use laravel_query_builder::QueryBuilderServiceProvider;
///
/// Application::configure()
///     .with_providers(|providers| {
///         providers.add(QueryBuilderServiceProvider);
///     })
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct QueryBuilderServiceProvider;

impl ServiceProvider for QueryBuilderServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }
}
