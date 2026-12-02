//! Sorts: `AllowedSort` and `Spatie\QueryBuilder\Sorts` in the PHP package.

use std::fmt;
use std::sync::Arc;

use laravel::db::{Builder, col};

/// A sort of your own, like a class implementing PHP's `Spatie\QueryBuilder\Sorts\Sort`.
pub trait Sort<M>: Send + Sync + 'static {
    /// Adds the ordering to `query`. `property` is the sort's internal name.
    fn apply(&self, query: Builder<M>, descending: bool, property: &str) -> Builder<M>;
}

struct SortsField;

impl<M> Sort<M> for SortsField {
    fn apply(&self, query: Builder<M>, descending: bool, property: &str) -> Builder<M> {
        let column = col(property);
        query.order_by(if descending { column.desc() } else { column.asc() })
    }
}

struct SortsCallback<F>(F);

impl<M, F> Sort<M> for SortsCallback<F>
where
    F: Fn(Builder<M>, bool, &str) -> Builder<M> + Send + Sync + 'static,
{
    fn apply(&self, query: Builder<M>, descending: bool, property: &str) -> Builder<M> {
        (self.0)(query, descending, property)
    }
}

/// The direction of a sort: PHP's `SortDirection` enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDirection {
    /// `desc`.
    Descending,
    /// `asc`.
    Ascending,
}

impl SortDirection {
    /// `desc` or `asc`.
    pub const fn value(self) -> &'static str {
        match self {
            Self::Descending => "desc",
            Self::Ascending => "asc",
        }
    }
}

/// A sort that a request may use, as `?sort=name` or `?sort=-name`: PHP's `AllowedSort`.
pub struct AllowedSort<M> {
    name: String,
    internal_name: String,
    default_direction: SortDirection,
    sort: Arc<dyn Sort<M>>,
}

impl<M> Clone for AllowedSort<M> {
    fn clone(&self) -> Self {
        Self {
            name: self.name.clone(),
            internal_name: self.internal_name.clone(),
            default_direction: self.default_direction,
            sort: Arc::clone(&self.sort),
        }
    }
}

impl<M> fmt::Debug for AllowedSort<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AllowedSort")
            .field("name", &self.name)
            .field("internal_name", &self.internal_name)
            .field("default_direction", &self.default_direction)
            .finish_non_exhaustive()
    }
}

/// A plain name allows a [field](AllowedSort::field) sort, as in PHP.
impl<M: 'static> From<&str> for AllowedSort<M> {
    fn from(name: &str) -> Self {
        Self::field(name)
    }
}

impl<M: 'static> From<String> for AllowedSort<M> {
    fn from(name: String) -> Self {
        Self::field(name)
    }
}

impl<M: 'static> AllowedSort<M> {
    fn new(name: impl Into<String>, sort: Arc<dyn Sort<M>>) -> Self {
        let name = name.into();
        let default_direction = Self::parse_sort_direction(&name);
        let name = name.trim_start_matches('-').to_owned();
        Self {
            internal_name: name.clone(),
            name,
            default_direction,
            sort,
        }
    }

    /// `Descending` for a name that starts with `-`.
    pub fn parse_sort_direction(name: &str) -> SortDirection {
        if name.starts_with('-') {
            SortDirection::Descending
        } else {
            SortDirection::Ascending
        }
    }

    /// Orders by the column. A leading `-`, as in `-created_at`, makes it descending by
    /// default.
    pub fn field(name: impl Into<String>) -> Self {
        Self::new(name, Arc::new(SortsField))
    }

    /// Calls `callback` with the query, whether the sort is descending, and its internal name.
    pub fn callback<F>(name: impl Into<String>, callback: F) -> Self
    where
        F: Fn(Builder<M>, bool, &str) -> Builder<M> + Send + Sync + 'static,
        M: 'static,
    {
        Self::new(name, Arc::new(SortsCallback(callback)))
    }

    /// Uses a [`Sort`] of your own.
    pub fn custom(name: impl Into<String>, sort: impl Sort<M>) -> Self {
        Self::new(name, Arc::new(sort))
    }

    /// Sorts by the column `internal_name` while the request uses the public name, as the
    /// `$internalName` argument does in PHP.
    #[must_use]
    pub fn internal_name(mut self, internal_name: impl Into<String>) -> Self {
        self.internal_name = internal_name.into();
        self
    }

    /// The direction the sort uses as a default sort.
    #[must_use]
    pub fn default_direction(mut self, direction: SortDirection) -> Self {
        self.default_direction = direction;
        self
    }

    /// The name the request uses, without `-`.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The column, or the name passed to a callback.
    pub fn get_internal_name(&self) -> &str {
        &self.internal_name
    }

    /// The direction the sort uses as a default sort.
    pub fn get_default_direction(&self) -> SortDirection {
        self.default_direction
    }

    /// Whether this sort is the one named `name`.
    pub fn is_sort(&self, name: &str) -> bool {
        self.name == name
    }

    pub(crate) fn apply(&self, query: Builder<M>, descending: Option<bool>) -> Builder<M> {
        let descending = descending.unwrap_or(self.default_direction == SortDirection::Descending);
        self.sort.apply(query, descending, &self.internal_name)
    }
}
