# Query Builder for Laravel Rust

`laravel-query-builder` is a port of [spatie/laravel-query-builder](https://github.com/spatie/laravel-query-builder) to [Laravel Rust](https://crates.io/crates/laravel-rust). It builds database queries from a request's query string: filter, sort, include relationships, and select fields, following the [JSON API](https://jsonapi.org/) conventions as closely as possible, and only for what you allow.

> [!NOTE]
> This is a community port maintained by [Rivervo](https://github.com/rivervo). It is not an official Spatie package. It follows spatie/laravel-query-builder **7.3.9**: the same query string format, the same settings, and the same error messages, with Rust naming. All credit for the design goes to [Spatie](https://spatie.be) and the package's contributors.

- [Installation](#installation)
- [Basic usage](#basic-usage)
- [Filtering](#filtering)
- [Sorting](#sorting)
- [Including relationships](#including-relationships)
- [Selecting fields](#selecting-fields)
- [Pagination](#pagination)
- [Configuration](#configuration)
- [Errors](#errors)
- [Testing](#testing)
- [Differences from PHP](#differences-from-php)
- [License](#license)

## Installation

Add the crate to your application:

```shell
cargo add laravel-query-builder
```

Register the service provider in `src/app.rs`. It adds the `query-builder` configuration section with the PHP package's defaults:

```rust
use laravel_query_builder::QueryBuilderServiceProvider;

Application::configure()
    .with_providers(|providers| {
        providers.add(QueryBuilderServiceProvider);
    })
```

The package has no tables and reads no environment variables, so there's nothing to migrate or set.

## Basic usage

Start from a model query and the request, then list what the request may use:

```rust
use laravel_query_builder::{AllowedFilter, AllowedInclude, QueryBuilder};

// GET /users?filter[name]=john&sort=-created_at&include=posts
pub async fn index(request: Request) -> laravel::Result<Json<Vec<User>>> {
    let users = QueryBuilder::for_query(User::query(), &request)?
        .allowed_filters([AllowedFilter::partial("name"), AllowedFilter::exact("id")])?
        .allowed_sorts(["name", "created_at"])?
        .allowed_includes([AllowedInclude::relationship("posts", User::posts)])?
        .get()
        .await?;

    Ok(Json(users))
}
```

`QueryBuilder::for_query` is PHP's `QueryBuilder::for(User::query())`. Each `allowed_*` method applies the request's parameters right away and fails with an `InvalidQuery`, a `400 Bad Request`, when the request names something you didn't allow, so `?` returns the error to the client as in PHP.

Column names only ever come from your lists, never from the request, so a query string can't reach a column you didn't allow.

The builder dereferences to the framework's query builder, so `get`, `first`, `count`, `paginate` and the other ways to run a query work on it directly. Use `into_builder()` to continue with the plain builder, and `scope(|query| ...)` to add your own clauses.

To query a table without a model, use `QueryBuilder::for_table("users", &request)`.

## Filtering

```text
GET /users?filter[name]=john&filter[email]=gmail
```

```rust
QueryBuilder::for_query(User::query(), &request)?
    .allowed_filters(["name", "email"])?
```

A plain name is a partial filter: `LIKE %john%`. Several values separated by commas (`filter[name]=seb,freek`) match any of them. The filter types are the PHP package's:

| Rust | PHP | Matches |
|---|---|---|
| `AllowedFilter::partial("name")` | `AllowedFilter::partial` | `LIKE %value%` |
| `AllowedFilter::exact("id")` | `AllowedFilter::exact` | `= value`, `IN (...)` for several values |
| `AllowedFilter::begins_with("name")` | `AllowedFilter::beginsWithStrict` | `LIKE value%` |
| `AllowedFilter::ends_with("name")` | `AllowedFilter::endsWithStrict` | `LIKE %value` |
| `AllowedFilter::operator("salary", FilterOperator::GreaterThan, Boolean::And)` | `AllowedFilter::operator` | `>`, `<`, `>=`, `<=`, `<>`, or `FilterOperator::Dynamic` to read the operator from the value, such as `filter[salary]=>3000` |
| `AllowedFilter::scope("starts_between", \|query, values\| ...)` | `AllowedFilter::scope` | your scope, with the values |
| `AllowedFilter::callback("has_posts", \|query, value, name\| ...)` | `AllowedFilter::callback` | your closure |
| `AllowedFilter::custom("name", MyFilter)` | `AllowedFilter::custom` | your `Filter` implementation |
| `AllowedFilter::belongs_to("author", Post::author)` | `AllowedFilter::belongsTo` | rows whose relation points at one of the keys, `filter[author]=1,2` |
| `AllowedFilter::trashed("trashed")` | `AllowedFilter::trashed` | `with`, `only`, or (any other value) without soft deleted rows |
| `AllowedFilter::group_or("search", [...])`, `group_and` | `AllowedFilter::groupOr`, `groupAnd` | any, or every, member filter matches the value |

A scope filter gets the query and the values and returns the query:

```rust
AllowedFilter::scope("starts_between", |query: Builder<Event>, values| {
    let from = values.first().and_then(Value::as_str).unwrap_or_default().to_owned();
    let to = values.get(1).and_then(Value::as_str).unwrap_or_default().to_owned();
    query.filter(Event::starts_between(from, to))
})
```

Every filter takes the PHP options:

```rust
AllowedFilter::exact("name")
    .internal_name("full_name")   // the request says `name`, the query uses `full_name`
    .delimiter("|")               // split values on `|` instead of `,`
    .ignore([""])                 // ignore these values
    .default("john")              // used when the request doesn't send the filter
    .nullable(true)               // `filter[name]=` matches NULL
```

A group applies its member filters to the same value, so one search box can look in several columns:

```rust
AllowedFilter::group_or("search", [AllowedFilter::partial("name"), AllowedFilter::partial("email")])
```

`trashed` reads the `deleted_at` column (set another with `internal_name`), because Laravel Rust has no soft-delete scope: rows aren't hidden until the filter is applied.

`true` and `false` values are converted to booleans, as in PHP. Set `filter_value_splitting_enabled` to `false` in the configuration to never split values.

## Sorting

```text
GET /users?sort=-name,created_at
```

```rust
QueryBuilder::for_query(User::query(), &request)?
    .allowed_sorts(["name", "created_at"])?
    .default_sort(["-created_at"])
```

A leading `-` sorts in descending order. `default_sort` applies when the request sends no `sort`. Aliases and custom sorts work as in PHP:

```rust
.allowed_sorts([
    AllowedSort::field("street").internal_name("actual_column_street"),
    AllowedSort::callback("surname", |query: Builder<User>, descending, _property: &str| {
        query.order_by(if descending { col("last_name").desc() } else { col("last_name").asc() })
    }),
    AllowedSort::custom("relevance", RelevanceSort),
])?
```

## Including relationships

```text
GET /users?include=posts,postsCount
```

```rust
QueryBuilder::for_query(User::query(), &request)?
    .allowed_includes([
        AllowedInclude::relationship("posts", User::posts),
        AllowedInclude::count("postsCount", User::posts),
        AllowedInclude::exists("postsExists", User::posts),
    ])?
```

Includes load relationships eagerly. Aggregates follow PHP's names and suffixes, set by `suffixes` in the configuration: `AllowedInclude::count`, `exists`, `min`, `max`, `sum` and `avg`. For the last four, pass the column as well: `AllowedInclude::max("postsMaxViews", User::posts, Post::views)`. `AllowedInclude::relationship_with_count_and_exists("posts", User::posts)` allows `posts`, `postsCount` and `postsExists` at once, like PHP's plain string include. `AllowedInclude::callback` and `AllowedInclude::custom` take your own code.

## Selecting fields

```text
GET /users?fields[users]=id,name
GET /users?fields=id,name
```

```rust
let query = QueryBuilder::for_query(User::query(), &request)?
    .allowed_fields(["id", "name", "email"])?;
let users = query.get().await?;

Ok(Json(query.sparse(&users)?))
```

A field without a table belongs to the queried table. A request for a field you didn't allow fails with `InvalidFieldQuery`.

A table query (`for_table`) selects only the requested columns. A model query always loads whole models, because a Rust model needs all of its fields. So `allowed_fields` only checks the request, and `sparse` keeps just the requested fields in the JSON you return. See [Differences from PHP](#differences-from-php).

Included relations keep their own fields too, named as PHP names them: `include=relatedModels&fields[related_models]=id,name` (the relation in snake case and plural). Allow them qualified, as `related_models.name`. With `convert_relation_table_name_strategy`, give the include its table and the request may use the table's name instead:

```rust
AllowedInclude::relationship("author", Post::author).table("users")
```

## Pagination

Paginate the query as usual, and call `with_query_string` so the filters and sorts stay in the pagination links, as PHP's `->appends(request()->query())` does:

```rust
let users = QueryBuilder::for_query(User::query(), &request)?
    .allowed_filters(["name"])?
    .paginate(15)
    .await?
    .with_query_string();
```

## Configuration

The settings are those of `config/query-builder.php`. Change them in your application's `with_config` callback:

```rust
use laravel_query_builder::QueryBuilderConfig;

Application::configure()
    .with_config(|config, _| {
        let query_builder = config.section_mut::<QueryBuilderConfig>();
        query_builder.parameters.filter = "filters".to_owned();
        query_builder.disable_invalid_filter_query_exception = true;
    })
```

| Setting | Default | Meaning |
|---|---|---|
| `parameters` | `include`, `filter`, `sort`, `fields`, `append` | the query string parameter names |
| `delimiter` | `,` | splits array values |
| `filter_value_splitting_enabled` | `true` | whether filter values are split |
| `suffixes` | `Count`, `Exists`, `Min`, `Max`, `Sum`, `Avg` | the suffixes of aggregate includes |
| `disable_invalid_filter_query_exception` | `false` | ignore unknown filters instead of failing |
| `disable_invalid_sort_query_exception` | `false` | ignore unknown sorts instead of failing |
| `disable_invalid_include_query_exception` | `false` | ignore unknown includes instead of failing |
| `convert_relation_names_to_snake_case_plural` | `true` | `include=relatedModel` reads `fields[related_models]` |
| `convert_relation_table_name_strategy` | `None` | also read `fields[<table>]`: `snake_case`, `camelCase` or `none` |
| `convert_field_names_to_snake_case` | `false` | `fields=firstName` selects `first_name` |

## Errors

A request that names something you didn't allow fails with an `InvalidQuery`, which renders as `400 Bad Request` with the PHP package's message:

| Error | Message |
|---|---|
| `InvalidFilterQuery` | `Requested filter(s) `foo` are not allowed. Allowed filter(s) are `name, email`.` |
| `InvalidSortQuery` | `Requested sort(s) `foo` is not allowed. Allowed sort(s) are `name`.` |
| `InvalidIncludeQuery` | `Requested include(s) `foo` are not allowed. Allowed include(s) are `posts`.` |
| `InvalidFieldQuery` | `Requested field(s) `foo` are not allowed. Allowed field(s) are `id, name`.` |

## Testing

`QueryBuilder::with_request(query, QueryBuilderRequest::new(input))` builds a query from a JSON map instead of a request, which is handy in unit tests.

This package's own tests port the PHP test suite where it maps and run against SQLite:

```shell
cargo test --all-features
```

## Differences from PHP

- **`QueryBuilder::for` is `for_query`**, because `for` is a Rust keyword. `for_table` replaces passing a table name string.
- **The `allowed_*` methods return a `Result`**, so an invalid query surfaces where you call them, with `?`, instead of as an exception thrown from inside the builder.
- **Sparse fieldsets on models:** a model query loads whole models and `sparse` trims the serialized output, as described in [Selecting fields](#selecting-fields). A table query selects the columns, as PHP does.
- **Includes take the relationship accessor** (`User::posts`) next to the name, since Rust can't look a relationship up from a string.
- **Scope filters take a closure** instead of naming a model scope method by string.
- **`belongs_to` takes the relation accessor** and filters one level; for a nested relation such as `post.author`, use a callback filter with `has_where`.
- **The fields of included relations are kept by `sparse`** in the JSON, as model queries load whole models; PHP selects only those columns.
- **Appends:** spatie/laravel-query-builder 7.3.9 has no `allowedAppends` any more; the `append` parameter is still parsed and available from `QueryBuilderRequest::appends()`, as in PHP.

## License

Query Builder for Laravel Rust is open-sourced software licensed under the [MIT license](LICENSE.md). spatie/laravel-query-builder is © Spatie.
