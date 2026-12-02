//! Build database queries from API requests in Laravel Rust: filter, sort, include, and select
//! fields from the query string, allowing only what you list.
//!
//! A community port of [spatie/laravel-query-builder](https://github.com/spatie/laravel-query-builder)
//! by Rivervo, following its version 7.3.9. See the README for installation and usage.

mod config;
mod error;
mod filter;
mod include;
mod provider;
mod query_builder;
mod request;
mod sort;

pub use config::{IncludeSuffixes, QueryBuilderConfig, QueryParameters};
pub use error::{
    InvalidFieldQuery, InvalidFilterQuery, InvalidFilterValue, InvalidIncludeQuery, InvalidQuery, InvalidSortQuery,
};
pub use filter::{AllowedFilter, Boolean, Filter, FilterOperator};
pub use include::{AllowedInclude, Include};
pub use provider::QueryBuilderServiceProvider;
pub use query_builder::QueryBuilder;
pub use request::QueryBuilderRequest;
pub use sort::{AllowedSort, Sort, SortDirection};
