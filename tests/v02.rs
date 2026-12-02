//! The 0.2 additions: `trashed`, `belongs_to`, filter groups, and the fields of included
//! relations. Ported from the PHP package's `FilterTest`, `FiltersGroupTest` and `FieldsTest`
//! where they map.

mod common;

use common::{RelatedModel, TestModel, insert_related, names, query, seed};
use laravel::db::{self, col, values};
use laravel::testing::prelude::*;
use laravel_query_builder::{AllowedFilter, AllowedInclude, QueryBuilder, QueryBuilderConfig, QueryBuilderRequest};
use serde_json::json;

async fn trash(name: &str) -> laravel::Result<()> {
    db::table("test_models")
        .filter(col("name").eq(name.to_owned()))
        .update(values! { deleted_at: "2026-01-01 00:00:00" })
        .await?;
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_filter_trashed_rows(_app: Application) -> laravel::Result<()> {
    seed().await?;
    trash("name 1").await?;

    let without = query(json!({ "filter": { "trashed": "" } })).allowed_filters([AllowedFilter::trashed("trashed")])?;
    // As PHP's `applyTo`, an empty string isn't null, so it filters as `withoutTrashed`.
    assert_eq!(without.get().await?.len(), 4);

    let without =
        query(json!({ "filter": { "trashed": "without" } })).allowed_filters([AllowedFilter::trashed("trashed")])?;
    assert_eq!(without.get().await?.len(), 4);

    let with =
        query(json!({ "filter": { "trashed": "with" } })).allowed_filters([AllowedFilter::trashed("trashed")])?;
    assert_eq!(with.get().await?.len(), 5);

    let only =
        query(json!({ "filter": { "trashed": "only" } })).allowed_filters([AllowedFilter::trashed("trashed")])?;
    assert_eq!(names(&only.get().await?), ["name 1"]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_filter_by_a_belongs_to_relation(_app: Application) -> laravel::Result<()> {
    seed().await?;
    insert_related(1, "a").await?;
    insert_related(2, "b").await?;
    insert_related(3, "c").await?;

    let related = QueryBuilder::with_request(
        RelatedModel::query(),
        QueryBuilderRequest::new(common::input(json!({ "filter": { "testModel": "1,3" } }))),
    )
    .allowed_filters([AllowedFilter::belongs_to("testModel", RelatedModel::test_model)])?
    .get()
    .await?;

    let mut found: Vec<String> = related.iter().map(|model| model.name.clone()).collect();
    found.sort();
    assert_eq!(found, ["a", "c"]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_group_filters_with_or_and_and(_app: Application) -> laravel::Result<()> {
    seed().await?;

    let any = query(json!({ "filter": { "search": "Full Name 2" } }))
        .allowed_filters([AllowedFilter::group_or(
            "search",
            [AllowedFilter::exact("name"), AllowedFilter::exact("full_name")],
        )])?
        .get()
        .await?;
    assert_eq!(names(&any), ["name 2"]);

    let all = query(json!({ "filter": { "search": "name 3" } }))
        .allowed_filters([AllowedFilter::group_and(
            "search",
            [AllowedFilter::partial("name"), AllowedFilter::partial("full_name")],
        )])?
        .get()
        .await?;
    // `like` ignores case, so `Full Name 3` contains `name 3` too.
    assert_eq!(names(&all), ["name 3"]);

    let none = query(json!({ "filter": { "search": "Full" } }))
        .allowed_filters([AllowedFilter::group_and(
            "search",
            [AllowedFilter::partial("name"), AllowedFilter::partial("full_name")],
        )])?
        .get()
        .await?;
    assert!(none.is_empty());
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_select_the_fields_of_an_included_relation(_app: Application) -> laravel::Result<()> {
    seed().await?;
    insert_related(1, "related").await?;

    let query = query(json!({
        "include": "relatedModels",
        "fields": { "test_models": "id,name", "related_models": "name" },
    }))
    .allowed_fields(["id", "name", "related_models.name"])?
    .allowed_includes([AllowedInclude::relationship("relatedModels", TestModel::related_models)])?;
    let models = query.get().await?;
    let json = query.sparse(&models)?;

    assert_eq!(
        json[0],
        json!({ "id": 1, "name": "name 1", "related_models": [{ "name": "related" }] })
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn related_fields_may_use_the_table_name_strategy(_app: Application) -> laravel::Result<()> {
    seed().await?;
    insert_related(1, "related").await?;

    let config = QueryBuilderConfig {
        convert_relation_names_to_snake_case_plural: false,
        convert_relation_table_name_strategy: Some("camelCase".to_owned()),
        ..QueryBuilderConfig::default()
    };
    let request = QueryBuilderRequest::new(common::input(json!({
        "include": "relatedModels",
        "fields": { "relatedModels": "name,full_name" },
    })))
    .with_config(config);
    let query = QueryBuilder::with_request(TestModel::query(), request)
        .allowed_fields(["relatedModels.name", "relatedModels.full_name"])?
        .allowed_includes([
            AllowedInclude::relationship("relatedModels", TestModel::related_models).table("related_models")
        ])?;
    let models = query.get().await?;
    let json = query.sparse(&models)?;

    assert_eq!(
        json[0]["related_models"],
        json!([{ "name": "related", "full_name": null }])
    );
    assert!(json[0].get("salary").is_some(), "the model's own fields are all kept");
    Ok(())
}
