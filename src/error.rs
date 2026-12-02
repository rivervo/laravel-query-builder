//! The errors of an invalid query: `Spatie\QueryBuilder\Exceptions` in the PHP package.

use laravel::errors::Status;

/// A request asked for something the query builder doesn't allow. Every variant responds with
/// `400 Bad Request` and the PHP package's message, like its `InvalidQuery` exceptions.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Status)]
pub enum InvalidQuery {
    /// `InvalidFilterQuery`.
    #[error(transparent)]
    #[status(400)]
    Filter(#[from] InvalidFilterQuery),

    /// `InvalidSortQuery`.
    #[error(transparent)]
    #[status(400)]
    Sort(#[from] InvalidSortQuery),

    /// `InvalidIncludeQuery`.
    #[error(transparent)]
    #[status(400)]
    Include(#[from] InvalidIncludeQuery),

    /// `InvalidFieldQuery`.
    #[error(transparent)]
    #[status(400)]
    Field(#[from] InvalidFieldQuery),

    /// `InvalidFilterValue`.
    #[error(transparent)]
    #[status(400)]
    FilterValue(#[from] InvalidFilterValue),
}

fn implode(items: &[String]) -> String {
    items.join(", ")
}

/// The request names filters that `allowed_filters` doesn't list.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Status)]
#[error("Requested filter(s) `{}` are not allowed. Allowed filter(s) are `{}`.", implode(.unknown_filters), implode(.allowed_filters))]
#[status(400)]
pub struct InvalidFilterQuery {
    /// The filters that aren't allowed, in request order.
    pub unknown_filters: Vec<String>,
    /// The allowed filters.
    pub allowed_filters: Vec<String>,
}

/// The request names sorts that `allowed_sorts` doesn't list.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Status)]
#[error("Requested sort(s) `{}` is not allowed. Allowed sort(s) are `{}`.", implode(.unknown_sorts), implode(.allowed_sorts))]
#[status(400)]
pub struct InvalidSortQuery {
    /// The sorts that aren't allowed, without their `-`.
    pub unknown_sorts: Vec<String>,
    /// The allowed sorts.
    pub allowed_sorts: Vec<String>,
}

/// The request names includes that `allowed_includes` doesn't list.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Status)]
#[error("{}", include_message(.unknown_includes, .allowed_includes))]
#[status(400)]
pub struct InvalidIncludeQuery {
    /// The includes that aren't allowed.
    pub unknown_includes: Vec<String>,
    /// The allowed includes.
    pub allowed_includes: Vec<String>,
}

fn include_message(unknown: &[String], allowed: &[String]) -> String {
    let mut message = format!("Requested include(s) `{}` are not allowed. ", implode(unknown));

    if allowed.is_empty() {
        message.push_str("There are no allowed includes.");
    } else {
        message.push_str(&format!("Allowed include(s) are `{}`.", implode(allowed)));
    }

    message
}

/// The request names fields that `allowed_fields` doesn't list.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Status)]
#[error("Requested field(s) `{}` are not allowed. Allowed field(s) are `{}`.", implode(.unknown_fields), implode(.allowed_fields))]
#[status(400)]
pub struct InvalidFieldQuery {
    /// The fields that aren't allowed, with their table, such as `users.password`.
    pub unknown_fields: Vec<String>,
    /// The allowed fields, with their table.
    pub allowed_fields: Vec<String>,
}

/// A filter value can't be used, such as text for a filter [cast](crate::AllowedFilter::cast)
/// to a number.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Status)]
#[error("Filter value `{value}` is invalid.")]
#[status(400)]
pub struct InvalidFilterValue {
    /// The value as the request sent it.
    pub value: String,
}
