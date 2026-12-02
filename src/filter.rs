//! Filters: `AllowedFilter` and `Spatie\QueryBuilder\Filters` in the PHP package.

use std::fmt;
use std::str::FromStr;
use std::sync::Arc;

use laravel::db::{Builder, Condition, Expr, IntoExpr, col, expr};
use serde_json::{Map, Value};

use crate::config::QueryBuilderConfig;
use crate::error::{InvalidFilterValue, InvalidQuery};
use crate::request::{is_scalar, scalar_string};

/// A filter of your own, like a class implementing PHP's `Spatie\QueryBuilder\Filters\Filter`.
///
/// `value` is the request's value after splitting and ignoring, and `property` is the filter's
/// internal name:
///
/// ```ignore
/// use laravel::db::Builder;
/// use laravel_query_builder::{Filter, InvalidQuery};
/// use serde_json::Value;
///
/// struct FiltersPublished;
///
/// impl Filter<Post> for FiltersPublished {
///     fn apply(&self, query: Builder<Post>, value: &Value, _property: &str) -> Result<Builder<Post>, InvalidQuery> {
///         Ok(if value == &Value::Bool(true) {
///             query.filter(Post::published_at.is_not_null())
///         } else {
///             query
///         })
///     }
/// }
/// ```
pub trait Filter<M>: Send + Sync + 'static {
    /// Adds the filter's clauses to `query`.
    ///
    /// # Errors
    ///
    /// Return an [`InvalidQuery`], such as an [`InvalidFilterValue`], to answer the request with
    /// `400 Bad Request`.
    fn apply(&self, query: Builder<M>, value: &Value, property: &str) -> Result<Builder<M>, InvalidQuery>;
}

struct CallbackFilter<F>(F);

impl<M, F> Filter<M> for CallbackFilter<F>
where
    F: Fn(Builder<M>, &Value, &str) -> Builder<M> + Send + Sync + 'static,
{
    fn apply(&self, query: Builder<M>, value: &Value, property: &str) -> Result<Builder<M>, InvalidQuery> {
        Ok((self.0)(query, value, property))
    }
}

struct ScopeFilter<F>(F);

impl<M, F> Filter<M> for ScopeFilter<F>
where
    F: Fn(Builder<M>, Vec<Value>) -> Builder<M> + Send + Sync + 'static,
{
    fn apply(&self, query: Builder<M>, value: &Value, _property: &str) -> Result<Builder<M>, InvalidQuery> {
        let values = match value {
            Value::Null => Vec::new(),
            Value::Array(list) => list.clone(),
            Value::Object(map) => map.values().cloned().collect(),
            other => vec![other.clone()],
        };

        Ok((self.0)(query, values))
    }
}

/// The comparison of an [`AllowedFilter::operator`] filter: PHP's `FilterOperator` enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterOperator {
    /// Reads the operator from the start of the value, such as `>=100`, and uses `=` without one.
    Dynamic,
    /// `=`.
    Equal,
    /// `<`.
    LessThan,
    /// `>`.
    GreaterThan,
    /// `<=`.
    LessThanOrEqual,
    /// `>=`.
    GreaterThanOrEqual,
    /// `<>`.
    NotEqual,
}

impl FilterOperator {
    /// Every operator, in the PHP enum's order.
    pub const CASES: [Self; 7] = [
        Self::Dynamic,
        Self::Equal,
        Self::LessThan,
        Self::GreaterThan,
        Self::LessThanOrEqual,
        Self::GreaterThanOrEqual,
        Self::NotEqual,
    ];

    /// The SQL operator: `""` for [`Dynamic`](Self::Dynamic).
    pub const fn value(self) -> &'static str {
        match self {
            Self::Dynamic => "",
            Self::Equal => "=",
            Self::LessThan => "<",
            Self::GreaterThan => ">",
            Self::LessThanOrEqual => "<=",
            Self::GreaterThanOrEqual => ">=",
            Self::NotEqual => "<>",
        }
    }

    /// Whether the operator comes from the value.
    pub const fn is_dynamic(self) -> bool {
        matches!(self, Self::Dynamic)
    }

    fn compare(self, column: Expr, value: Expr) -> Condition {
        match self {
            Self::Dynamic | Self::Equal => column.eq(value),
            Self::LessThan => column.lt(value),
            Self::GreaterThan => column.gt(value),
            Self::LessThanOrEqual => column.le(value),
            Self::GreaterThanOrEqual => column.ge(value),
            Self::NotEqual => column.ne(value),
        }
    }
}

/// How an [`AllowedFilter::operator`] filter combines the items of an array value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Boolean {
    /// `and`: every item must match.
    #[default]
    And,
    /// `or`: any item may match.
    Or,
}

type Cast = Arc<dyn Fn(&str) -> Option<Expr> + Send + Sync>;

enum Kind<M> {
    Exact,
    Partial,
    BeginsWith,
    EndsWith,
    Operator(FilterOperator, Boolean),
    Custom(Arc<dyn Filter<M>>),
    Trashed(String),
    BelongsTo(BelongsToFn<M>),
    Group(Boolean, Vec<AllowedFilter<M>>),
}

/// Selects a query's key column as a subquery, for filter groups.
pub(crate) type KeySelect<M> = fn(Builder<M>, &str) -> Builder;

type BelongsToFn<M> = Arc<dyn Fn(Builder<M>, Vec<Expr>) -> Builder<M> + Send + Sync>;

impl<M> Clone for Kind<M> {
    fn clone(&self) -> Self {
        match self {
            Self::Exact => Self::Exact,
            Self::Partial => Self::Partial,
            Self::BeginsWith => Self::BeginsWith,
            Self::EndsWith => Self::EndsWith,
            Self::Operator(operator, boolean) => Self::Operator(*operator, *boolean),
            Self::Custom(filter) => Self::Custom(Arc::clone(filter)),
            Self::Trashed(column) => Self::Trashed(column.clone()),
            Self::BelongsTo(filter) => Self::BelongsTo(Arc::clone(filter)),
            Self::Group(boolean, members) => Self::Group(*boolean, members.clone()),
        }
    }
}

/// A filter that a request may use, as `?filter[name]=value`: PHP's `AllowedFilter`.
pub struct AllowedFilter<M> {
    name: String,
    internal_name: String,
    kind: Kind<M>,
    ignored: Vec<Value>,
    default: Option<Value>,
    nullable: bool,
    delimiter: Option<String>,
    cast: Option<Cast>,
}

impl<M> Clone for AllowedFilter<M> {
    fn clone(&self) -> Self {
        Self {
            name: self.name.clone(),
            internal_name: self.internal_name.clone(),
            kind: self.kind.clone(),
            ignored: self.ignored.clone(),
            default: self.default.clone(),
            nullable: self.nullable,
            delimiter: self.delimiter.clone(),
            cast: self.cast.clone(),
        }
    }
}

impl<M> fmt::Debug for AllowedFilter<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AllowedFilter")
            .field("name", &self.name)
            .field("internal_name", &self.internal_name)
            .field("ignored", &self.ignored)
            .field("default", &self.default)
            .field("nullable", &self.nullable)
            .finish_non_exhaustive()
    }
}

/// A plain name allows a [partial](AllowedFilter::partial) filter, as in PHP.
impl<M: 'static> From<&str> for AllowedFilter<M> {
    fn from(name: &str) -> Self {
        Self::partial(name)
    }
}

impl<M: 'static> From<String> for AllowedFilter<M> {
    fn from(name: String) -> Self {
        Self::partial(name)
    }
}

impl<M: 'static> AllowedFilter<M> {
    fn new(name: impl Into<String>, kind: Kind<M>) -> Self {
        let name = name.into();
        Self {
            internal_name: name.clone(),
            name,
            kind,
            ignored: Vec::new(),
            default: None,
            nullable: false,
            delimiter: None,
            cast: None,
        }
    }

    /// Matches the column exactly, or any of several values: `where column = ?` or
    /// `where column in (...)`.
    pub fn exact(name: impl Into<String>) -> Self {
        Self::new(name, Kind::Exact)
    }

    /// Matches rows whose column contains the value, ignoring case: `?filter[name]=john` finds
    /// `John Doe`. Several values match rows that contain any of them.
    pub fn partial(name: impl Into<String>) -> Self {
        Self::new(name, Kind::Partial)
    }

    /// Matches rows whose column starts with the value.
    pub fn begins_with(name: impl Into<String>) -> Self {
        Self::new(name, Kind::BeginsWith)
    }

    /// Matches rows whose column ends with the value.
    pub fn ends_with(name: impl Into<String>) -> Self {
        Self::new(name, Kind::EndsWith)
    }

    /// Compares the column with the value using `operator`. With [`FilterOperator::Dynamic`],
    /// the request picks the operator, as in `?filter[salary]=>=3000`.
    ///
    /// `boolean` says how the items of an array value combine. A single value always narrows
    /// the query like every other filter.
    pub fn operator(name: impl Into<String>, operator: FilterOperator, boolean: Boolean) -> Self {
        Self::new(name, Kind::Operator(operator, boolean))
    }

    /// Calls `scope` with the query and the values, like PHP's scope filters. Pass a closure
    /// that calls your model's scope:
    ///
    /// ```ignore
    /// AllowedFilter::scope("starts_between", |query: Builder<Event>, values| {
    ///     let from = values.first().and_then(Value::as_str).unwrap_or_default().to_owned();
    ///     let to = values.get(1).and_then(Value::as_str).unwrap_or_default().to_owned();
    ///     query.filter(Event::starts_between(from, to))
    /// })
    /// ```
    pub fn scope<F>(name: impl Into<String>, scope: F) -> Self
    where
        F: Fn(Builder<M>, Vec<Value>) -> Builder<M> + Send + Sync + 'static,
        M: 'static,
    {
        Self::new(name, Kind::Custom(Arc::new(ScopeFilter(scope))))
    }

    /// Calls `callback` with the query, the value, and the filter's internal name.
    pub fn callback<F>(name: impl Into<String>, callback: F) -> Self
    where
        F: Fn(Builder<M>, &Value, &str) -> Builder<M> + Send + Sync + 'static,
        M: 'static,
    {
        Self::new(name, Kind::Custom(Arc::new(CallbackFilter(callback))))
    }

    /// Filters soft deleted rows by their `deleted_at` column: `AllowedFilter::trashed()`, named
    /// `trashed` by PHP's default. `?filter[trashed]=with` keeps every row, `only` keeps the
    /// deleted ones, and any other value the rest, as PHP's `withTrashed`, `onlyTrashed` and
    /// `withoutTrashed`. Laravel Rust has no soft-delete scope, so the filter reads the column;
    /// set another one with [`internal_name`](Self::internal_name).
    pub fn trashed(name: impl Into<String>) -> Self {
        let mut filter = Self::new(name, Kind::Trashed(String::new()));
        "deleted_at".clone_into(&mut filter.internal_name);
        filter
    }

    /// Keeps the rows whose `relation` points at one of the requested keys:
    /// `AllowedFilter::belongsTo('author')`, as `?filter[author]=1,2`.
    ///
    /// ```ignore
    /// AllowedFilter::belongs_to("author", Post::author)
    /// ```
    pub fn belongs_to<R>(name: impl Into<String>, relation: R) -> Self
    where
        M: laravel::model::Model,
        R: laravel::model::IntoHas<M> + Copy + Send + Sync + 'static,
        R::Related: laravel::model::Model,
    {
        let related = <R::Related as laravel::model::Model>::META;
        let key = format!("{}.{}", related.table, related.key.name());
        Self::new(
            name,
            Kind::BelongsTo(Arc::new(move |query: Builder<M>, keys: Vec<Expr>| {
                query.has_where(relation, col(&key).is_in(keys))
            })),
        )
    }

    /// Matches when any of `members` matches the value: `AllowedFilter::groupOr()`, as
    /// `?filter[search]=john` over several columns.
    ///
    /// ```ignore
    /// AllowedFilter::group_or("search", [AllowedFilter::partial("name"), AllowedFilter::partial("email")])
    /// ```
    pub fn group_or(name: impl Into<String>, members: impl IntoIterator<Item = Self>) -> Self {
        Self::new(name, Kind::Group(Boolean::Or, members.into_iter().collect()))
    }

    /// Matches when every one of `members` matches the value: `AllowedFilter::groupAnd()`.
    pub fn group_and(name: impl Into<String>, members: impl IntoIterator<Item = Self>) -> Self {
        Self::new(name, Kind::Group(Boolean::And, members.into_iter().collect()))
    }

    /// Uses a [`Filter`] of your own.
    pub fn custom(name: impl Into<String>, filter: impl Filter<M>) -> Self {
        Self::new(name, Kind::Custom(Arc::new(filter)))
    }

    /// Filters the column `internal_name` while the request uses the filter's public name, as
    /// the `$internalName` argument does in PHP.
    #[must_use]
    pub fn internal_name(mut self, internal_name: impl Into<String>) -> Self {
        self.internal_name = internal_name.into();
        self
    }

    /// Splits the value at `delimiter` instead of the configured one.
    #[must_use]
    pub fn delimiter(mut self, delimiter: impl Into<String>) -> Self {
        self.delimiter = Some(delimiter.into());
        self
    }

    /// Skips these values. A filter whose values are all ignored does nothing.
    #[must_use]
    pub fn ignore<V: Into<Value>>(mut self, values: impl IntoIterator<Item = V>) -> Self {
        for value in values {
            match value.into() {
                Value::Array(list) => self.ignored.extend(list),
                value => self.ignored.push(value),
            }
        }
        self
    }

    /// Filters with `value` when the request doesn't name the filter. A `null` default makes the
    /// filter [nullable](Self::nullable).
    #[must_use]
    pub fn default(mut self, value: impl Into<Value>) -> Self {
        let value = value.into();
        if value.is_null() {
            self.nullable = true;
        }
        self.default = Some(value);
        self
    }

    /// Forgets the default value.
    #[must_use]
    pub fn unset_default(mut self) -> Self {
        self.default = None;
        self
    }

    /// Filters with a `null` value too (`where column is null`), which a filter skips otherwise.
    #[must_use]
    pub fn nullable(mut self, nullable: bool) -> Self {
        self.nullable = nullable;
        self
    }

    /// Binds each text value as a `T`, such as `cast::<i64>()` for an integer column on
    /// PostgreSQL, which doesn't compare integers with text. A value that doesn't parse
    /// answers with [`InvalidFilterValue`]. Applies to the exact and operator filters.
    #[must_use]
    pub fn cast<T>(mut self) -> Self
    where
        T: FromStr + IntoExpr + 'static,
    {
        self.cast = Some(Arc::new(|text: &str| text.parse::<T>().ok().map(IntoExpr::into_expr)));
        self
    }

    /// The name the request uses.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The name of the column, or the name passed to a callback or scope.
    pub fn get_internal_name(&self) -> &str {
        &self.internal_name
    }

    /// The ignored values.
    pub fn ignored(&self) -> &[Value] {
        &self.ignored
    }

    /// The default value, if the filter has one.
    pub fn get_default(&self) -> Option<&Value> {
        self.default.as_ref()
    }

    /// Whether the filter has a default value.
    pub fn has_default(&self) -> bool {
        self.default.is_some()
    }

    /// Whether this filter is the one named `name`.
    pub fn is_for_filter(&self, name: &str) -> bool {
        self.name == name
    }

    /// Applies the filter with `value`, as PHP's `applyTo`.
    pub(crate) fn apply(
        &self,
        query: Builder<M>,
        value: &Value,
        table: Option<&str>,
        key: Option<(&str, KeySelect<M>)>,
        config: &QueryBuilderConfig,
    ) -> Result<Builder<M>, InvalidQuery> {
        let value = self.split(value, config);

        if self.contains_only_ignored(&value) {
            return Ok(query);
        }

        let value = self.resolve(&value);

        if !self.nullable && value.is_null() {
            return Ok(query);
        }

        let property = self.internal_name.as_str();
        match &self.kind {
            Kind::Exact => self.exact_filter(query, &value, &qualify(property, table)),
            Kind::Partial => Ok(like_filter(query, &value, &qualify(property, table), Like::Contains)),
            Kind::BeginsWith => Ok(like_filter(query, &value, &qualify(property, table), Like::StartsWith)),
            Kind::EndsWith => Ok(like_filter(query, &value, &qualify(property, table), Like::EndsWith)),
            Kind::Operator(operator, boolean) => {
                let condition = self.operator_condition(&value, &qualify(property, table), *operator, *boolean)?;
                Ok(query.filter(condition))
            }
            Kind::Custom(filter) => filter.apply(query, &value, property),
            Kind::Trashed(_) => {
                let column = col(qualify(property, table));
                Ok(match value.as_str() {
                    Some("with") => query,
                    Some("only") => query.filter(column.is_not_null()),
                    _ => query.filter(column.is_null()),
                })
            }
            Kind::BelongsTo(filter) => {
                let keys = items(&value)
                    .map_or_else(|| vec![value.clone()], |items| items.into_iter().cloned().collect())
                    .into_iter()
                    .filter(is_scalar)
                    .map(|item| self.bind(&item))
                    .collect::<Result<Vec<_>, _>>()?;
                if keys.is_empty() {
                    return Ok(query);
                }
                Ok(filter(query, keys))
            }
            Kind::Group(boolean, members) => {
                // Each member filters a copy of the query, whose keys the group matches, as
                // PHP's nested `where (... or ...)`.
                let Some((key_name, select)) = key else {
                    return Ok(query);
                };
                let key = qualify(key_name, table);
                let mut conditions = Vec::new();
                for member in members {
                    let subquery = member.apply(query.clone(), &value, table, Some((key_name, select)), config)?;
                    conditions.push(col(&key).is_in(select(subquery, &key)));
                }
                Ok(query.filter(match boolean {
                    Boolean::And => laravel::db::all(conditions),
                    Boolean::Or => laravel::db::any(conditions),
                }))
            }
        }
    }

    fn exact_filter(&self, query: Builder<M>, value: &Value, column: &str) -> Result<Builder<M>, InvalidQuery> {
        if let Some(items) = items(value) {
            let values = items
                .into_iter()
                .filter(|item| is_scalar(item) || item.is_null())
                .map(|item| self.bind(item))
                .collect::<Result<Vec<_>, _>>()?;
            return Ok(query.filter(col(column).is_in(values)));
        }

        Ok(query.filter(col(column).eq(self.bind(value)?)))
    }

    fn operator_condition(
        &self,
        value: &Value,
        column: &str,
        operator: FilterOperator,
        boolean: Boolean,
    ) -> Result<Condition, InvalidQuery> {
        if let Some(items) = items(value) {
            let conditions = items
                .into_iter()
                .map(|item| self.operator_condition(item, column, operator, boolean))
                .collect::<Result<Vec<_>, _>>()?;
            return Ok(match boolean {
                Boolean::And => laravel::db::all(conditions),
                Boolean::Or => laravel::db::any(conditions),
            });
        }

        let mut operator = operator;
        let mut value = value.clone();

        if operator.is_dynamic() {
            match &value {
                Value::Null => operator = FilterOperator::Equal,
                Value::String(text) => {
                    operator = dynamic_operator(text);
                    let rest = text.strip_prefix(operator.value()).unwrap_or(text).to_owned();
                    value = if rest.is_empty() {
                        Value::Null
                    } else {
                        Value::String(rest)
                    };
                }
                _ => operator = FilterOperator::Equal,
            }
        }

        Ok(operator.compare(col(column), self.bind(&value)?))
    }

    /// The value as a bound SQL value.
    fn bind(&self, value: &Value) -> Result<Expr, InvalidQuery> {
        Ok(match value {
            Value::Null => expr(None::<String>),
            Value::Bool(boolean) => expr(*boolean),
            Value::String(text) => match &self.cast {
                Some(cast) => cast(text).ok_or_else(|| InvalidFilterValue { value: text.clone() })?,
                None => expr(text.clone()),
            },
            Value::Number(number) => match number.as_i64() {
                Some(integer) => expr(integer),
                None => expr(number.as_f64().unwrap_or_default()),
            },
            other => expr(other.to_string()),
        })
    }

    fn split(&self, value: &Value, config: &QueryBuilderConfig) -> Value {
        if self.delimiter.is_none() && !config.filter_value_splitting_enabled {
            return value.clone();
        }

        let delimiter = self.delimiter.as_deref().unwrap_or(config.delimiter.as_str());
        if delimiter.is_empty() {
            return value.clone();
        }

        split_value(value, delimiter)
    }

    fn is_ignored(&self, value: &Value) -> bool {
        if let Value::Bool(boolean) = value {
            let text = if *boolean { "true" } else { "false" };
            return self
                .ignored
                .iter()
                .any(|ignored| ignored == value || ignored.as_str() == Some(text));
        }

        self.ignored.iter().any(|ignored| loose_eq(ignored, value))
    }

    fn contains_only_ignored(&self, value: &Value) -> bool {
        match items(value) {
            Some(items) => items.into_iter().all(|item| self.contains_only_ignored(item)),
            None => self.is_ignored(value),
        }
    }

    fn resolve(&self, value: &Value) -> Value {
        match value {
            Value::Array(list) => {
                let remaining: Vec<Value> = list.iter().filter_map(|item| self.resolve_item(item)).collect();
                if remaining.is_empty() {
                    Value::Null
                } else {
                    Value::Array(remaining)
                }
            }
            Value::Object(map) => {
                let remaining: Map<String, Value> = map
                    .iter()
                    .filter_map(|(key, item)| self.resolve_item(item).map(|item| (key.clone(), item)))
                    .collect();
                if remaining.is_empty() {
                    Value::Null
                } else {
                    Value::Object(remaining)
                }
            }
            other if self.is_ignored(other) => Value::Null,
            other => other.clone(),
        }
    }

    fn resolve_item(&self, item: &Value) -> Option<Value> {
        if items(item).is_some() {
            let resolved = self.resolve(item);
            return (!resolved.is_null()).then_some(resolved);
        }

        (!self.is_ignored(item)).then(|| item.clone())
    }
}

/// The items of an array value, or `None` for a scalar or `null`.
fn items(value: &Value) -> Option<Vec<&Value>> {
    match value {
        Value::Array(list) => Some(list.iter().collect()),
        Value::Object(map) => Some(map.values().collect()),
        _ => None,
    }
}

fn split_value(value: &Value, delimiter: &str) -> Value {
    match value {
        Value::Array(list) => Value::Array(list.iter().map(|item| split_value(item, delimiter)).collect()),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(key, item)| (key.clone(), split_value(item, delimiter)))
                .collect(),
        ),
        Value::String(text) if text.contains(delimiter) => Value::Array(
            text.split(delimiter)
                .map(|part| Value::String(part.to_owned()))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// PHP's `qualifyColumn`: prefixes the table unless the name already has one.
pub(crate) fn qualify(column: &str, table: Option<&str>) -> String {
    match table {
        Some(table) if !column.contains('.') => format!("{table}.{column}"),
        _ => column.to_owned(),
    }
}

/// The last operator whose text starts `value`, as PHP's `getDynamicFilterOperator` picks it.
fn dynamic_operator(value: &str) -> FilterOperator {
    let mut operator = FilterOperator::Equal;
    for case in FilterOperator::CASES {
        if !case.is_dynamic() && value.starts_with(case.value()) {
            operator = case;
        }
    }
    operator
}

#[derive(Clone, Copy)]
enum Like {
    Contains,
    StartsWith,
    EndsWith,
}

fn like_condition(column: &str, text: &str, like: Like) -> Condition {
    match like {
        Like::Contains => col(column).contains(text),
        Like::StartsWith => col(column).starts_with(text),
        Like::EndsWith => col(column).ends_with(text),
    }
}

/// PHP's `FiltersPartial`, `FiltersBeginsWith`, and `FiltersEndsWith`.
fn like_filter<M>(query: Builder<M>, value: &Value, column: &str, like: Like) -> Builder<M> {
    if let Some(items) = items(value) {
        let texts: Vec<String> = items
            .into_iter()
            .filter(|item| is_scalar(item) && !loose_eq(item, &Value::String(String::new())))
            .filter_map(scalar_string)
            .collect();

        if texts.is_empty() {
            return query;
        }

        return query.filter(laravel::db::any(
            texts.iter().map(|text| like_condition(column, text, like)),
        ));
    }

    let text = scalar_string(value).unwrap_or_default();
    query.filter(like_condition(column, &text, like))
}

/// PHP 8's loose `==` between the scalars and arrays of request values.
pub(crate) fn loose_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(x), other) | (other, Value::Bool(x)) => *x == to_bool(other),
        (Value::Null, other) | (other, Value::Null) => {
            !to_bool(other) && !matches!(other, Value::String(text) if text == "0")
        }
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Number(number), Value::String(text)) | (Value::String(text), Value::Number(number)) => {
            match numeric(text) {
                Some(parsed) => number.as_f64() == Some(parsed),
                None => number.to_string() == *text,
            }
        }
        (Value::String(x), Value::String(y)) => match (numeric(x), numeric(y)) {
            (Some(x), Some(y)) => x == y,
            _ => x == y,
        },
        (x, y) => x == y,
    }
}

fn numeric(text: &str) -> Option<f64> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    trimmed.parse::<f64>().ok().filter(|number| number.is_finite())
}

fn to_bool(value: &Value) -> bool {
    !crate::request::empty(value)
}
