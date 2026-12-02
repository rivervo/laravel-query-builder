//! Includes: `AllowedInclude` and `Spatie\QueryBuilder\Includes` in the PHP package.

use std::fmt;
use std::sync::Arc;

use laravel::db::Builder;
use laravel::model::{Column, IntoAggregate, IntoCount, IntoEager, Model, Numeric, Ordered, QueryTable};

use crate::config;

/// An include of your own, like a class implementing PHP's `IncludeInterface`.
pub trait Include<M>: Send + Sync + 'static {
    /// Adds the include to `query`. `include` is the include's name.
    fn apply(&self, query: Builder<M>, include: &str) -> Builder<M>;
}

struct IncludedCallback<F>(F);

impl<M, F> Include<M> for IncludedCallback<F>
where
    F: Fn(Builder<M>) -> Builder<M> + Send + Sync + 'static,
{
    fn apply(&self, query: Builder<M>, _include: &str) -> Builder<M> {
        (self.0)(query)
    }
}

/// An include that a request may ask for, as `?include=posts`: PHP's `AllowedInclude`.
///
/// Laravel Rust names relations with their methods, such as `User::posts`, rather than with
/// strings, so each include takes the relation it loads.
pub struct AllowedInclude<M> {
    name: String,
    include: Arc<dyn Include<M>>,
    table: Option<String>,
}

impl<M> Clone for AllowedInclude<M> {
    fn clone(&self) -> Self {
        Self {
            name: self.name.clone(),
            include: Arc::clone(&self.include),
            table: self.table.clone(),
        }
    }
}

impl<M> fmt::Debug for AllowedInclude<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AllowedInclude")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl<M: Model> AllowedInclude<M> {
    fn with(name: impl Into<String>, apply: impl Fn(Builder<M>) -> Builder<M> + Send + Sync + 'static) -> Self {
        Self {
            name: name.into(),
            include: Arc::new(IncludedCallback(apply)),
            table: None,
        }
    }

    /// Eager loads the relation, as `with`: `AllowedInclude::relationship("posts", User::posts)`.
    ///
    /// For a nested include such as `posts.comments`, or a constrained one, use
    /// [`callback`](Self::callback) with the eager load it needs.
    pub fn relationship<R>(name: impl Into<String>, relation: R) -> Self
    where
        R: IntoEager<M> + Copy + Send + Sync + 'static,
    {
        Self::with(name, move |query| query.with(relation))
    }

    /// Counts the related rows, as `with_count`: `AllowedInclude::count("postsCount", User::posts)`.
    pub fn count<R>(name: impl Into<String>, relation: R) -> Self
    where
        R: IntoCount<M> + Copy + Send + Sync + 'static,
    {
        Self::with(name, move |query| query.with_count(relation))
    }

    /// Checks whether related rows exist, as `with_exists`:
    /// `AllowedInclude::exists("postsExists", User::posts)`.
    pub fn exists<R>(name: impl Into<String>, relation: R) -> Self
    where
        R: IntoCount<M> + Copy + Send + Sync + 'static,
    {
        Self::with(name, move |query| query.with_exists(relation))
    }

    /// Adds up a column of the related rows, as `with_sum`.
    pub fn sum<R, C, T>(name: impl Into<String>, relation: R, column: Column<C, T>) -> Self
    where
        R: IntoAggregate<M> + Copy + Send + Sync + 'static,
        C: QueryTable<R::Related> + 'static,
        T: Numeric + 'static,
        Column<C, T>: Copy + Send + Sync,
    {
        Self::with(name, move |query| query.with_sum(relation, column))
    }

    /// Averages a column of the related rows, as `with_avg`.
    pub fn avg<R, C, T>(name: impl Into<String>, relation: R, column: Column<C, T>) -> Self
    where
        R: IntoAggregate<M> + Copy + Send + Sync + 'static,
        C: QueryTable<R::Related> + 'static,
        T: Numeric + 'static,
        Column<C, T>: Copy + Send + Sync,
    {
        Self::with(name, move |query| query.with_avg(relation, column))
    }

    /// Picks the smallest value of a column of the related rows, as `with_min`.
    pub fn min<R, C, T>(name: impl Into<String>, relation: R, column: Column<C, T>) -> Self
    where
        R: IntoAggregate<M> + Copy + Send + Sync + 'static,
        C: QueryTable<R::Related> + 'static,
        T: Ordered + 'static,
        Column<C, T>: Copy + Send + Sync,
    {
        Self::with(name, move |query| query.with_min(relation, column))
    }

    /// Picks the largest value of a column of the related rows, as `with_max`.
    pub fn max<R, C, T>(name: impl Into<String>, relation: R, column: Column<C, T>) -> Self
    where
        R: IntoAggregate<M> + Copy + Send + Sync + 'static,
        C: QueryTable<R::Related> + 'static,
        T: Ordered + 'static,
        Column<C, T>: Copy + Send + Sync,
    {
        Self::with(name, move |query| query.with_max(relation, column))
    }

    /// Calls `callback` with the query, for any eager load or aggregate, such as a nested or
    /// constrained one:
    ///
    /// ```ignore
    /// AllowedInclude::callback("posts.comments", |query| query.with(User::posts.with(Post::comments)))
    /// ```
    pub fn callback<F>(name: impl Into<String>, callback: F) -> Self
    where
        F: Fn(Builder<M>) -> Builder<M> + Send + Sync + 'static,
    {
        Self::with(name, callback)
    }

    /// Uses an [`Include`] of your own.
    pub fn custom(name: impl Into<String>, include: impl Include<M>) -> Self {
        Self {
            name: name.into(),
            include: Arc::new(include),
            table: None,
        }
    }

    /// The relation, its count, and its existence, as PHP allows them for a plain include name:
    /// `posts`, `postsCount`, and `postsExists` with the configured suffixes.
    pub fn relationship_with_count_and_exists<R>(name: impl Into<String>, relation: R) -> [Self; 3]
    where
        R: IntoEager<M> + IntoCount<M> + Copy + Send + Sync + 'static,
    {
        let name = name.into();
        let suffixes = config::current().suffixes;
        [
            Self::relationship(name.clone(), relation),
            Self::count(format!("{name}{}", suffixes.count), relation),
            Self::exists(format!("{name}{}", suffixes.exists), relation),
        ]
    }
}

impl<M: 'static> AllowedInclude<M> {
    /// The name the request uses.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether this include is the one named `name`.
    pub fn is_for_include(&self, name: &str) -> bool {
        self.name == name
    }

    /// The related table's name, for the `convert_relation_table_name_strategy` setting, which
    /// lets `fields[<table>]` select the included relation's fields.
    #[must_use]
    pub fn table(mut self, table: impl Into<String>) -> Self {
        self.table = Some(table.into());
        self
    }

    pub(crate) fn related_table(&self) -> Option<&str> {
        self.table.as_deref()
    }

    pub(crate) fn apply(&self, query: Builder<M>) -> Builder<M> {
        self.include.apply(query, &self.name)
    }
}
