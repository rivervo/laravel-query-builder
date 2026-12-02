//! A port of the PHP package's `tests/FieldsTest.php`.

mod common;

use common::{TestModel, query, seed};
use laravel::testing::prelude::*;
use laravel_query_builder::{InvalidFieldQuery, InvalidQuery, QueryBuilder, QueryBuilderConfig, QueryBuilderRequest};
use serde_json::{Value, json};

fn table_query(input: Value) -> QueryBuilder {
    QueryBuilder::table_with_request("test_models", QueryBuilderRequest::new(common::input(input)))
}

fn sql(query: &QueryBuilder) -> String {
    query.to_sql().unwrap().text().to_owned()
}

#[laravel::test(app = common::create)]
async fn it_fetches_all_columns_if_no_field_was_requested(_app: Application) -> laravel::Result<()> {
    let query = table_query(json!({})).allowed_fields(["id", "name"])?;

    assert_eq!(sql(&query), "select * from `test_models`");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_fetch_specific_columns(_app: Application) -> laravel::Result<()> {
    let expected = "select `test_models`.`name`, `test_models`.`id` from `test_models`";

    let query = table_query(json!({ "fields": { "test_models": "name,id" } })).allowed_fields(["name", "id"])?;
    assert_eq!(sql(&query), expected);

    let query = table_query(json!({ "fields": { "test_models": ["name", "id"] } })).allowed_fields(["name", "id"])?;
    assert_eq!(sql(&query), expected);

    let query = table_query(json!({ "fields": "name,id" })).allowed_fields(["name", "id"])?;
    assert_eq!(sql(&query), expected);

    let query = table_query(json!({ "fields": "test_models.name,test_models.id" })).allowed_fields(["name", "id"])?;
    assert_eq!(sql(&query), expected);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_fetch_sketchy_columns_if_they_are_allowed_fields(_app: Application) -> laravel::Result<()> {
    let query =
        table_query(json!({ "fields": { "test_models": "name->first,id" } })).allowed_fields(["name->first", "id"])?;

    assert!(sql(&query).starts_with("select "), "{}", sql(&query));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_guards_against_not_allowed_fields(_app: Application) -> laravel::Result<()> {
    let error = table_query(json!({ "fields": { "test_models": "random-column" } }))
        .allowed_fields(["name"])
        .unwrap_err();

    assert_eq!(
        error,
        InvalidQuery::Field(InvalidFieldQuery {
            unknown_fields: vec!["test_models.random-column".to_owned()],
            allowed_fields: vec!["test_models.name".to_owned()],
        })
    );
    assert_eq!(
        error.to_string(),
        "Requested field(s) `test_models.random-column` are not allowed. Allowed field(s) are `test_models.name`."
    );

    let error = table_query(json!({ "fields": "random-column" }))
        .allowed_fields(["name"])
        .unwrap_err();
    assert!(matches!(error, InvalidQuery::Field(_)));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_guards_against_not_allowed_fields_from_an_included_resource(_app: Application) -> laravel::Result<()> {
    let error = table_query(json!({ "fields": { "related_models": "random_column" } }))
        .allowed_fields(["related_models.name"])
        .unwrap_err();

    assert_eq!(
        error.to_string(),
        "Requested field(s) `related_models.random_column` are not allowed. Allowed field(s) are `related_models.name`."
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_converts_field_names_to_snake_case_when_configured(_app: Application) -> laravel::Result<()> {
    let config = QueryBuilderConfig {
        convert_field_names_to_snake_case: true,
        ..QueryBuilderConfig::default()
    };
    let request = QueryBuilderRequest::new(common::input(json!({ "fields": "fullName" }))).with_config(config);

    let query = QueryBuilder::table_with_request("test_models", request).allowed_fields(["fullName"])?;

    assert_eq!(sql(&query), "select `test_models`.`full_name` from `test_models`");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn a_model_query_checks_the_fields_and_keeps_them_in_the_response(_app: Application) -> laravel::Result<()> {
    seed().await?;

    let query = query(json!({ "fields": { "test_models": "id,name" } })).allowed_fields(["id", "name"])?;

    assert_eq!(
        query.requested_fields(),
        Some(["id".to_owned(), "name".to_owned()].as_slice())
    );
    assert_eq!(query.to_sql()?.text(), "select * from `test_models`");

    let models: Vec<TestModel> = query.get().await?;
    let json = query.sparse(&models)?;

    assert_eq!(json[0], json!({ "id": 1, "name": "name 1" }));
    assert_eq!(json.as_array().unwrap().len(), 5);

    let error = common::query(json!({ "fields": "salary" }))
        .allowed_fields(["id"])
        .unwrap_err();
    assert!(matches!(error, InvalidQuery::Field(_)));
    Ok(())
}
