//! A port of the PHP package's `tests/SortTest.php` and `tests/SortsCallbackTest.php`.

mod common;

use common::{TestModel, names, query, seed};
use laravel::db::{Builder, col};
use laravel::testing::prelude::*;
use laravel_query_builder::{
    AllowedFilter, AllowedSort, InvalidQuery, InvalidSortQuery, QueryBuilderConfig, QueryBuilderRequest, Sort,
    SortDirection,
};
use serde_json::{Value, json};

fn sort_query(sort: &str) -> laravel_query_builder::QueryBuilder<TestModel> {
    query(json!({ "sort": sort }))
}

fn sql(query: &laravel_query_builder::QueryBuilder<TestModel>) -> String {
    query.to_sql().unwrap().text().to_owned()
}

#[laravel::test(app = common::create)]
async fn it_can_sort_a_query_ascending_and_descending(_app: Application) -> laravel::Result<()> {
    seed().await?;

    let ascending = sort_query("name").allowed_sorts(["name"])?;
    assert_eq!(sql(&ascending), "select * from `test_models` order by `name` asc");
    assert_eq!(
        names(&ascending.get().await?),
        ["name 1", "name 2", "name 3", "name 4", "name 5"]
    );

    let descending = sort_query("-name").allowed_sorts(["name"])?;
    assert_eq!(sql(&descending), "select * from `test_models` order by `name` desc");
    assert_eq!(
        names(&descending.get().await?),
        ["name 5", "name 4", "name 3", "name 2", "name 1"]
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_sort_a_query_by_alias(_app: Application) -> laravel::Result<()> {
    let query = sort_query("name-alias").allowed_sorts([AllowedSort::field("name-alias").internal_name("name")])?;
    assert_eq!(sql(&query), "select * from `test_models` order by `name` asc");

    let query = sort_query("-exposed_property_name")
        .allowed_sorts([AllowedSort::field("exposed_property_name").internal_name("name")])?;
    assert_eq!(sql(&query), "select * from `test_models` order by `name` desc");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_allow_a_descending_sort_by_still_sort_ascending(_app: Application) -> laravel::Result<()> {
    let query = sort_query("name").allowed_sorts(["-name"])?;

    assert_eq!(sql(&query), "select * from `test_models` order by `name` asc");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_will_throw_an_exception_if_a_sort_property_is_not_allowed(_app: Application) -> laravel::Result<()> {
    let error = sort_query("-name").allowed_sorts(["id", "created_at"]).unwrap_err();

    assert_eq!(
        error,
        InvalidQuery::Sort(InvalidSortQuery {
            unknown_sorts: vec!["name".to_owned()],
            allowed_sorts: vec!["id".to_owned(), "created_at".to_owned()],
        })
    );
    assert_eq!(
        error.to_string(),
        "Requested sort(s) `name` is not allowed. Allowed sort(s) are `id, created_at`."
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_does_not_throw_invalid_sort_query_exception_when_disabled_in_config(
    _app: Application,
) -> laravel::Result<()> {
    let config = QueryBuilderConfig {
        disable_invalid_sort_query_exception: true,
        ..QueryBuilderConfig::default()
    };
    let request = QueryBuilderRequest::new(common::input(json!({ "sort": "name" }))).with_config(config);

    let query = laravel_query_builder::QueryBuilder::with_request(TestModel::query(), request).allowed_sorts(["id"])?;

    assert_eq!(sql(&query), "select * from `test_models`");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_wont_sort_if_no_sort_query_parameter_is_given(_app: Application) -> laravel::Result<()> {
    let query = query(json!({})).allowed_sorts(["name"])?;

    assert_eq!(sql(&query), "select * from `test_models`");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_uses_default_sort_parameter_when_no_sort_was_requested(_app: Application) -> laravel::Result<()> {
    let query = query(json!({})).allowed_sorts(["name"])?.default_sort(["name"]);
    assert_eq!(sql(&query), "select * from `test_models` order by `name` asc");

    let query = common::query(json!({}))
        .allowed_sorts(["name"])?
        .default_sort(["-name"]);
    assert_eq!(sql(&query), "select * from `test_models` order by `name` desc");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_doesnt_use_the_default_sort_parameter_when_a_sort_was_requested(_app: Application) -> laravel::Result<()> {
    let query = sort_query("id").allowed_sorts(["id"])?.default_sort(["name"]);

    assert_eq!(sql(&query), "select * from `test_models` order by `id` asc");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_allows_multiple_default_sort_parameters(_app: Application) -> laravel::Result<()> {
    let query = query(json!({}))
        .allowed_sorts(["name", "id"])?
        .default_sorts([AllowedSort::field("name"), AllowedSort::field("-id")]);

    assert_eq!(
        sql(&query),
        "select * from `test_models` order by `name` asc, `id` desc"
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_sort_by_multiple_columns(_app: Application) -> laravel::Result<()> {
    let query = sort_query("name,-id").allowed_sorts(["name", "id"])?;

    assert_eq!(
        sql(&query),
        "select * from `test_models` order by `name` asc, `id` desc"
    );
    Ok(())
}

struct SortsByName;

impl Sort<TestModel> for SortsByName {
    fn apply(&self, query: Builder<TestModel>, descending: bool, _property: &str) -> Builder<TestModel> {
        query.order_by(if descending {
            col("name").desc()
        } else {
            col("name").asc()
        })
    }
}

#[laravel::test(app = common::create)]
async fn it_can_sort_by_a_custom_sort_class(_app: Application) -> laravel::Result<()> {
    let query = sort_query("custom_name").allowed_sorts([AllowedSort::custom("custom_name", SortsByName)])?;

    assert_eq!(sql(&query), "select * from `test_models` order by `name` asc");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_sort_by_a_callback(_app: Application) -> laravel::Result<()> {
    let query = sort_query("-callback").allowed_sorts([AllowedSort::callback(
        "callback",
        |query: Builder<TestModel>, descending, property: &str| {
            assert_eq!(property, "callback");
            query.order_by(if descending {
                col("name").desc()
            } else {
                col("name").asc()
            })
        },
    )])?;

    assert_eq!(sql(&query), "select * from `test_models` order by `name` desc");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_sets_the_internal_name_to_the_name_by_default(_app: Application) -> laravel::Result<()> {
    let sort = AllowedSort::<TestModel>::custom("property_name", SortsByName);
    assert_eq!(sort.get_internal_name(), sort.name());

    let sort = AllowedSort::<TestModel>::field("-property_name");
    assert_eq!(sort.name(), "property_name");
    assert_eq!(sort.get_default_direction(), SortDirection::Descending);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn given_a_default_sort_a_sort_alias_will_still_be_resolved(_app: Application) -> laravel::Result<()> {
    let query = sort_query("-joined")
        .default_sort(["name"])
        .allowed_sorts([AllowedSort::field("joined").internal_name("created_at")])?;

    assert_eq!(sql(&query), "select * from `test_models` order by `created_at` desc");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn raw_sorts_do_not_get_purged_when_specifying_allowed_sorts(_app: Application) -> laravel::Result<()> {
    let query = sort_query("-name")
        .scope(|query| query.order_by(laravel::db::random()))
        .allowed_sorts(["name"])?;

    assert!(sql(&query).ends_with(", `name` desc"), "{}", sql(&query));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn the_default_direction_of_an_allowed_sort_can_be_set(_app: Application) -> laravel::Result<()> {
    let query = query(json!({}))
        .default_sort([AllowedSort::custom("custom_name", SortsByName).default_direction(SortDirection::Descending)]);

    assert_eq!(sql(&query), "select * from `test_models` order by `name` desc");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_sort_and_filter_at_the_same_time(_app: Application) -> laravel::Result<()> {
    let query = common::query(json!({ "filter": { "name": "foo" }, "sort": "-custom" }))
        .allowed_filters([AllowedFilter::scope(
            "name",
            |query: Builder<TestModel>, values: Vec<Value>| {
                let name = values.first().and_then(Value::as_str).unwrap_or_default().to_owned();
                query.filter(col("name").eq(name))
            },
        )])?
        .allowed_sorts([AllowedSort::custom("custom", SortsByName)])?
        .default_sort(["foo"]);

    assert_eq!(
        sql(&query),
        "select * from `test_models` where `name` = ? order by `name` desc"
    );
    Ok(())
}
