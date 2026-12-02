//! `QueryBuilder`: `Spatie\QueryBuilder\QueryBuilder` and its concerns in the PHP package.

use std::fmt;
use std::ops::Deref;

use laravel::db::Builder;
use laravel::http::Request;
use laravel::model::Model;
use laravel::str::Str;
use serde::Serialize;
use serde_json::Value;

use crate::error::{InvalidFieldQuery, InvalidFilterQuery, InvalidIncludeQuery, InvalidQuery, InvalidSortQuery};
use crate::filter::{AllowedFilter, KeySelect, qualify};
use crate::include::AllowedInclude;
use crate::request::QueryBuilderRequest;
use crate::sort::AllowedSort;

type Select<M> = fn(Builder<M>, Vec<String>) -> Builder<M>;

/// Builds a database query from the `filter`, `sort`, `include`, and `fields` parameters of a
/// request, allowing only what you list:
///
/// ```ignore
/// use laravel_query_builder::{AllowedFilter, QueryBuilder};
///
/// pub async fn index(request: Request) -> laravel::Result<Json<Vec<User>>> {
///     // GET /users?filter[name]=john&sort=-created_at&include=posts
///     let users = QueryBuilder::for_query(User::query(), &request)?
///         .allowed_filters([AllowedFilter::partial("name"), AllowedFilter::exact("id")])?
///         .allowed_sorts(["name", "created_at"])?
///         .allowed_includes([AllowedInclude::relationship("posts", User::posts)])?
///         .get()
///         .await?;
///
///     Ok(Json(users))
/// }
/// ```
///
/// Each `allowed_*` method applies the request's parameters right away and fails with an
/// [`InvalidQuery`], a `400 Bad Request`, when the request names something it doesn't allow.
/// Column names come only from your lists, never from the request. The builder dereferences to
/// the underlying [`Builder`], so `get`, `first`, `count`, `paginate`, and the other ways to run
/// a query work on it directly.
pub struct QueryBuilder<M = ()> {
    subject: Builder<M>,
    request: QueryBuilderRequest,
    table: Option<String>,
    key: Option<(String, KeySelect<M>)>,
    select: Option<Select<M>>,
    allowed_fields: Option<Vec<String>>,
    selected_fields: Option<Vec<String>>,
    allowed_filters: Vec<AllowedFilter<M>>,
    allowed_sorts: Vec<AllowedSort<M>>,
    allowed_includes: Vec<AllowedInclude<M>>,
}

impl<M> fmt::Debug for QueryBuilder<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QueryBuilder")
            .field("subject", &self.subject)
            .field("request", &self.request)
            .field("table", &self.table)
            .finish_non_exhaustive()
    }
}

impl<M> Deref for QueryBuilder<M> {
    type Target = Builder<M>;

    fn deref(&self) -> &Builder<M> {
        &self.subject
    }
}

impl<M: Model> QueryBuilder<M> {
    /// Starts from a model query, such as `User::query()` or `user.posts()`, and reads the
    /// parameters of `request`: PHP's `QueryBuilder::for(User::query(), $request)`.
    ///
    /// # Errors
    ///
    /// Fails like [`Request::parse`] when the request's input can't be read.
    pub fn for_query(query: Builder<M>, request: &Request) -> laravel::Result<Self> {
        Ok(Self::with_request(query, QueryBuilderRequest::from_request(request)?))
    }

    /// Starts from a model query with a [`QueryBuilderRequest`] you built.
    pub fn with_request(query: Builder<M>, request: QueryBuilderRequest) -> Self {
        let mut builder = Self::new(query, request, Some(M::META.table.to_owned()), None);
        builder.key = Some((M::META.key.name().to_owned(), |query: Builder<M>, key: &str| {
            query.select_column(key)
        }));
        builder
    }

    /// Allows these includes and loads the ones the request asks for, as
    /// `?include=posts,permissions`.
    ///
    /// # Errors
    ///
    /// Fails with [`InvalidIncludeQuery`] when the request asks for an include that isn't
    /// allowed, unless `disable_invalid_include_query_exception` is set.
    pub fn allowed_includes(
        mut self,
        includes: impl IntoIterator<Item = AllowedInclude<M>>,
    ) -> Result<Self, InvalidQuery> {
        let mut allowed: Vec<AllowedInclude<M>> = Vec::new();
        for include in includes {
            if !include.name().is_empty() && !allowed.iter().any(|existing| existing.name() == include.name()) {
                allowed.push(include);
            }
        }
        self.allowed_includes = allowed;

        let requested = self.request.includes();
        let disabled = self.request.config().disable_invalid_include_query_exception;

        if !disabled {
            let allowed_names: Vec<String> = self.allowed_includes.iter().map(|i| i.name().to_owned()).collect();
            let unknown: Vec<String> = requested
                .iter()
                .filter(|name| !allowed_names.contains(name))
                .cloned()
                .collect();

            if !unknown.is_empty() {
                return Err(InvalidIncludeQuery {
                    unknown_includes: unknown,
                    allowed_includes: allowed_names,
                }
                .into());
            }
        }

        for name in requested {
            let include = self
                .allowed_includes
                .iter()
                .find(|include| include.is_for_include(&name))
                .cloned();
            if let Some(include) = include {
                self.subject = include.apply(self.subject);
            }
        }

        Ok(self)
    }
}

impl QueryBuilder<()> {
    /// Starts from `db::table(table)` and reads the parameters of `request`. Unlike model
    /// queries, table queries select only the [requested fields](Self::allowed_fields).
    ///
    /// # Errors
    ///
    /// Fails like [`Request::parse`] when the request's input can't be read.
    pub fn for_table(table: &str, request: &Request) -> laravel::Result<Self> {
        Ok(Self::table_with_request(
            table,
            QueryBuilderRequest::from_request(request)?,
        ))
    }

    /// Starts from `db::table(table)` with a [`QueryBuilderRequest`] you built.
    pub fn table_with_request(table: &str, request: QueryBuilderRequest) -> Self {
        let mut builder = Self::new(
            laravel::db::table(table),
            request,
            Some(table.to_owned()),
            Some(|query: Builder, fields: Vec<String>| query.select(fields)),
        );
        builder.key = Some(("id".to_owned(), |query: Builder, key: &str| query.select([key])));
        builder
    }
}

impl<M: 'static> QueryBuilder<M> {
    fn new(
        subject: Builder<M>,
        request: QueryBuilderRequest,
        table: Option<String>,
        select: Option<Select<M>>,
    ) -> Self {
        Self {
            subject,
            request,
            table,
            key: None,
            select,
            allowed_fields: None,
            selected_fields: None,
            allowed_filters: Vec::new(),
            allowed_sorts: Vec::new(),
            allowed_includes: Vec::new(),
        }
    }

    /// Allows these filters and applies the ones the request names, as
    /// `?filter[name]=john&filter[email]=gmail`, followed by the defaults of the filters it
    /// doesn't name. A plain name allows a [partial](AllowedFilter::partial) filter.
    ///
    /// # Errors
    ///
    /// Fails with [`InvalidFilterQuery`] when the request names a filter that isn't allowed,
    /// unless `disable_invalid_filter_query_exception` is set, and with an
    /// [`InvalidFilterValue`](crate::InvalidFilterValue) when a value can't be
    /// [cast](AllowedFilter::cast).
    pub fn allowed_filters<F: Into<AllowedFilter<M>>>(
        mut self,
        filters: impl IntoIterator<Item = F>,
    ) -> Result<Self, InvalidQuery> {
        self.allowed_filters = filters.into_iter().map(Into::into).collect();

        let requested = self.request.filters();

        if !self.request.config().disable_invalid_filter_query_exception {
            let allowed_names: Vec<String> = self.allowed_filters.iter().map(|f| f.name().to_owned()).collect();
            let unknown: Vec<String> = requested
                .keys()
                .filter(|name| !allowed_names.contains(name))
                .cloned()
                .collect();

            if !unknown.is_empty() {
                return Err(InvalidFilterQuery {
                    unknown_filters: unknown,
                    allowed_filters: allowed_names,
                }
                .into());
            }
        }

        let config = self.request.config().clone();
        for filter in &self.allowed_filters {
            if let Some(value) = requested.get(filter.name()) {
                self.subject = filter.apply(
                    self.subject,
                    value,
                    self.table.as_deref(),
                    self.key.as_ref().map(|(key, select)| (key.as_str(), *select)),
                    &config,
                )?;
            } else if let Some(default) = filter.get_default() {
                self.subject = filter.apply(
                    self.subject,
                    default,
                    self.table.as_deref(),
                    self.key.as_ref().map(|(key, select)| (key.as_str(), *select)),
                    &config,
                )?;
            }
        }

        Ok(self)
    }

    /// Allows these sorts and applies the ones the request names, as `?sort=-name,id`. A plain
    /// name allows a [field](AllowedSort::field) sort.
    ///
    /// # Errors
    ///
    /// Fails with [`InvalidSortQuery`] when the request names a sort that isn't allowed, unless
    /// `disable_invalid_sort_query_exception` is set.
    pub fn allowed_sorts<S: Into<AllowedSort<M>>>(
        mut self,
        sorts: impl IntoIterator<Item = S>,
    ) -> Result<Self, InvalidQuery> {
        self.allowed_sorts = sorts.into_iter().map(Into::into).collect();

        let requested = self.request.sorts();

        if !self.request.config().disable_invalid_sort_query_exception {
            let allowed_names: Vec<String> = self.allowed_sorts.iter().map(|s| s.name().to_owned()).collect();
            let unknown: Vec<String> = requested
                .iter()
                .map(|sort| sort.trim_start_matches('-').to_owned())
                .filter(|name| !allowed_names.contains(name))
                .collect();

            if !unknown.is_empty() {
                return Err(InvalidSortQuery {
                    unknown_sorts: unknown,
                    allowed_sorts: allowed_names,
                }
                .into());
            }
        }

        for property in requested {
            let descending = property.starts_with('-');
            let key = property.trim_start_matches('-');
            let sort = self.allowed_sorts.iter().find(|sort| sort.is_sort(key)).cloned();
            if let Some(sort) = sort {
                self.subject = sort.apply(self.subject, Some(descending));
            }
        }

        Ok(self)
    }

    /// Sorts by these when the request has no sort. A plain name is a
    /// [field](AllowedSort::field) sort, descending with a leading `-`.
    #[must_use]
    pub fn default_sort<S: Into<AllowedSort<M>>>(self, sorts: impl IntoIterator<Item = S>) -> Self {
        self.default_sorts(sorts)
    }

    /// The same as [`default_sort`](Self::default_sort).
    #[must_use]
    pub fn default_sorts<S: Into<AllowedSort<M>>>(mut self, sorts: impl IntoIterator<Item = S>) -> Self {
        if !self.request.sorts().is_empty() {
            return self;
        }

        for sort in sorts {
            self.subject = sort.into().apply(self.subject, None);
        }

        self
    }

    /// Allows these fields, as `?fields[users]=id,name` or `?fields=id,name`. A name without a
    /// table belongs to the queried table.
    ///
    /// A table query (see [`for_table`](QueryBuilder::for_table)) selects the requested fields.
    /// A model query always loads whole models, so it only checks the fields: pass the models
    /// to [`sparse`](Self::sparse) to keep the requested fields in the response.
    ///
    /// # Errors
    ///
    /// Fails with [`InvalidFieldQuery`] when the request asks for a field that isn't allowed.
    pub fn allowed_fields<S: Into<String>>(
        mut self,
        fields: impl IntoIterator<Item = S>,
    ) -> Result<Self, InvalidQuery> {
        let table = self.table.clone();
        let allowed: Vec<String> = fields
            .into_iter()
            .map(|field| qualify(&field.into(), table.as_deref()))
            .collect();

        let requested = self.request.fields();

        let mut requested_fields: Vec<String> = Vec::new();
        for (model, fields) in &requested {
            let model_table = if model == "_" {
                table.as_deref()
            } else {
                Some(model.as_str())
            };
            for field in fields {
                let field = qualify(field, model_table);
                if !requested_fields.contains(&field) {
                    requested_fields.push(field);
                }
            }
        }

        let unknown: Vec<String> = requested_fields
            .into_iter()
            .filter(|field| !allowed.contains(field))
            .collect();

        if !unknown.is_empty() {
            return Err(InvalidFieldQuery {
                unknown_fields: unknown,
                allowed_fields: allowed,
            }
            .into());
        }

        self.allowed_fields = Some(allowed);

        let snake = self.request.config().convert_field_names_to_snake_case;
        let lookup = |key: &str| {
            requested
                .iter()
                .find(|(model, _)| model == key)
                .map(|(_, fields)| fields.clone())
        };
        let model_fields = table
            .as_deref()
            .and_then(lookup)
            .or_else(|| lookup("_"))
            .unwrap_or_default();
        let model_fields: Vec<String> = model_fields
            .into_iter()
            .map(|field| if snake { field.snake() } else { field })
            .collect();

        if model_fields.is_empty() {
            return Ok(self);
        }

        if let Some(select) = self.select {
            let prepended = model_fields
                .iter()
                .map(|field| qualify(field, table.as_deref()))
                .collect();
            self.subject = select(self.subject, prepended);
        }
        self.selected_fields = Some(model_fields);

        Ok(self)
    }

    /// Adds clauses of your own to the query, as calling a builder method on PHP's query builder
    /// does: `.scope(|query| query.filter(User::active.eq(true)))`.
    #[must_use]
    pub fn scope(mut self, clauses: impl FnOnce(Builder<M>) -> Builder<M>) -> Self {
        self.subject = clauses(self.subject);
        self
    }

    /// The query: PHP's `getSubject`.
    pub fn builder(&self) -> &Builder<M> {
        &self.subject
    }

    /// The query, to run or change further.
    pub fn into_builder(self) -> Builder<M> {
        self.subject
    }

    /// The parsed request.
    pub fn request(&self) -> &QueryBuilderRequest {
        &self.request
    }

    /// The allowed fields with their table, once [`allowed_fields`](Self::allowed_fields) ran.
    pub fn get_allowed_fields(&self) -> Option<&[String]> {
        self.allowed_fields.as_deref()
    }

    /// The fields of the queried table that the request asked for and
    /// [`allowed_fields`](Self::allowed_fields) allowed, without their table, or `None` when it
    /// asked for every field.
    pub fn requested_fields(&self) -> Option<&[String]> {
        self.selected_fields.as_deref()
    }

    /// Serializes `value`, a model, a list of models, or anything serializable, keeping only the
    /// [requested fields](Self::requested_fields) of each object. Without requested fields, it
    /// keeps every field.
    ///
    /// # Errors
    ///
    /// Fails when `value` can't be serialized.
    pub fn sparse<T: Serialize + ?Sized>(&self, value: &T) -> Result<Value, serde_json::Error> {
        let mut value = serde_json::to_value(value)?;
        let related = self.related_fields();
        if self.selected_fields.is_some() || related.iter().any(|(_, fields)| fields.is_some()) {
            sparse_value(&mut value, self.selected_fields.as_deref(), &related);
        }
        Ok(value)
    }

    /// The included relations, by their key in the serialized model, with the fields the request
    /// asks for them: `AddsFieldsToQuery::getRequestedFieldsForRelatedTable`.
    fn related_fields(&self) -> Vec<(String, Option<Vec<String>>)> {
        let config = self.request.config();
        let requested = self.request.fields();
        let mut related = Vec::new();
        for include in self.request.includes() {
            let name = include.split('.').next().unwrap_or_default().to_owned();
            let Some(allowed) = self
                .allowed_includes
                .iter()
                .find(|allowed| allowed.is_for_include(&name))
            else {
                continue;
            };
            let mut keys = vec![if config.convert_relation_names_to_snake_case_plural {
                name.snake().plural()
            } else {
                name.clone()
            }];
            if let Some(table) = allowed.related_table() {
                match config.convert_relation_table_name_strategy.as_deref() {
                    Some("snake_case") => keys.push(table.snake()),
                    Some("camelCase") => keys.push(table.camel()),
                    Some("none") => keys.push(table.to_owned()),
                    _ => {}
                }
            }
            let fields = requested
                .iter()
                .find(|(table, _)| keys.contains(table))
                .map(|(_, fields)| {
                    fields
                        .iter()
                        .map(|field| {
                            if config.convert_field_names_to_snake_case {
                                field.snake()
                            } else {
                                field.clone()
                            }
                        })
                        .collect()
                });
            let key = name.snake();
            if !related.iter().any(|(existing, _)| existing == &key) {
                related.push((key, fields));
            }
        }
        related
    }
}

/// Keeps the requested fields of each model, and of its included relations.
fn sparse_value(value: &mut Value, fields: Option<&[String]>, related: &[(String, Option<Vec<String>>)]) {
    match value {
        Value::Array(items) => items.iter_mut().for_each(|item| sparse_value(item, fields, related)),
        Value::Object(map) => {
            if let Some(fields) = fields {
                map.retain(|key, _| {
                    fields.iter().any(|field| field == key) || related.iter().any(|(name, _)| name == key)
                });
            }
            for (name, fields) in related {
                if let (Some(fields), Some(nested)) = (fields, map.get_mut(name)) {
                    keep_fields(nested, fields);
                }
            }
        }
        _ => {}
    }
}

fn keep_fields(value: &mut Value, fields: &[String]) {
    match value {
        Value::Array(items) => items.iter_mut().for_each(|item| keep_fields(item, fields)),
        Value::Object(map) => map.retain(|key, _| fields.iter().any(|field| field == key)),
        _ => {}
    }
}
