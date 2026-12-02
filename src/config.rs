//! The query builder's configuration section: `config/query-builder.php` in the PHP package.

use laravel::config::Section;

/// The query string parameter names: `query-builder.parameters`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryParameters {
    /// `include`, as in `?include=posts`.
    pub include: String,
    /// `filter`, as in `?filter[name]=john`.
    pub filter: String,
    /// `sort`, as in `?sort=-name`.
    pub sort: String,
    /// `fields`, as in `?fields[users]=id,name`.
    pub fields: String,
    /// `append`, as in `?append=full_name`.
    pub append: String,
}

impl Default for QueryParameters {
    fn default() -> Self {
        Self {
            include: "include".to_owned(),
            filter: "filter".to_owned(),
            sort: "sort".to_owned(),
            fields: "fields".to_owned(),
            append: "append".to_owned(),
        }
    }
}

/// The suffixes that name aggregate includes, such as `postsCount`: `query-builder.suffixes`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncludeSuffixes {
    /// `Count`.
    pub count: String,
    /// `Exists`.
    pub exists: String,
    /// `Min`.
    pub min: String,
    /// `Max`.
    pub max: String,
    /// `Sum`.
    pub sum: String,
    /// `Avg`.
    pub avg: String,
}

impl Default for IncludeSuffixes {
    fn default() -> Self {
        Self {
            count: "Count".to_owned(),
            exists: "Exists".to_owned(),
            min: "Min".to_owned(),
            max: "Max".to_owned(),
            sum: "Sum".to_owned(),
            avg: "Avg".to_owned(),
        }
    }
}

/// The query builder's settings, read like `config/query-builder.php`. The PHP package reads no
/// environment variables, so neither does this section. Change a field in your application's
/// `with_config` callback:
///
/// ```ignore
/// use laravel_query_builder::QueryBuilderConfig;
///
/// Application::configure()
///     .with_config(|config, _| {
///         let query_builder = config.section_mut::<QueryBuilderConfig>();
///         query_builder.parameters.filter = "filters".to_owned();
///         query_builder.disable_invalid_filter_query_exception = true;
///     })
/// ```
#[derive(Debug, Clone, Section)]
pub struct QueryBuilderConfig {
    /// The query string parameter names. `query-builder.parameters`.
    #[section(default = QueryParameters::default())]
    pub parameters: QueryParameters,

    /// The delimiter used to split array values in query parameters, such as
    /// `?filter[name]=John,Jane`. `query-builder.delimiter`.
    #[section(default = ",")]
    pub delimiter: String,

    /// Whether filter values are split by the delimiter.
    /// `query-builder.filter_value_splitting_enabled`.
    #[section(default = true)]
    pub filter_value_splitting_enabled: bool,

    /// The suffixes of aggregate includes. `query-builder.suffixes`.
    #[section(default = IncludeSuffixes::default())]
    pub suffixes: IncludeSuffixes,

    /// Ignore filters that `allowed_filters` doesn't list instead of failing with
    /// `InvalidFilterQuery`. `query-builder.disable_invalid_filter_query_exception`.
    #[section(default = false)]
    pub disable_invalid_filter_query_exception: bool,

    /// Ignore sorts that `allowed_sorts` doesn't list instead of failing with `InvalidSortQuery`.
    /// `query-builder.disable_invalid_sort_query_exception`.
    #[section(default = false)]
    pub disable_invalid_sort_query_exception: bool,

    /// Ignore includes that `allowed_includes` doesn't list instead of failing with
    /// `InvalidIncludeQuery`. `query-builder.disable_invalid_include_query_exception`.
    #[section(default = false)]
    pub disable_invalid_include_query_exception: bool,

    /// Find the fields of an included relation under its name in snake case and plural, so
    /// `include=relatedModel` reads `fields[related_models]`.
    /// `query-builder.convert_relation_names_to_snake_case_plural`.
    #[section(default = true)]
    pub convert_relation_names_to_snake_case_plural: bool,
    /// Also find them under the related table's name, given with
    /// [`AllowedInclude::table`](crate::AllowedInclude::table), as `snake_case`, `camelCase`, or
    /// `none` (as it is). `query-builder.convert_relation_table_name_strategy`.
    pub convert_relation_table_name_strategy: Option<String>,
    /// Convert requested field names to snake case, so `fields=firstName` selects `first_name`.
    /// `query-builder.convert_field_names_to_snake_case`.
    #[section(default = false)]
    pub convert_field_names_to_snake_case: bool,
}

/// The section of the application handling the current request, job, or command, or the
/// defaults when the provider isn't registered or no application is running.
pub(crate) fn current() -> QueryBuilderConfig {
    if laravel::context::Context::current().is_none() {
        return QueryBuilderConfig::default();
    }

    laravel::config()
        .get::<QueryBuilderConfig>()
        .cloned()
        .unwrap_or_default()
}
