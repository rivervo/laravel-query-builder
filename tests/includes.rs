//! A port of the PHP package's `tests/IncludeTest.php`.

mod common;

use common::{RelatedModel, TestModel, insert_related, query, seed};
use laravel::db::Builder;
use laravel::testing::prelude::*;
use laravel_query_builder::{
    AllowedInclude, Include, InvalidIncludeQuery, InvalidQuery, QueryBuilder, QueryBuilderConfig, QueryBuilderRequest,
};
use serde_json::{Value, json};

async fn seed_related() -> laravel::Result<()> {
    seed().await?;
    for id in 1..=5_i64 {
        insert_related(id, &format!("related {id}a")).await?;
        insert_related(id, &format!("related {id}b")).await?;
    }
    Ok(())
}

fn include_query(include: &str) -> QueryBuilder<TestModel> {
    query(json!({ "include": include }))
}

fn json_of(models: &[TestModel]) -> Value {
    serde_json::to_value(models).unwrap()
}

#[laravel::test(app = common::create)]
async fn it_does_not_require_includes(_app: Application) -> laravel::Result<()> {
    seed_related().await?;

    let models = query(json!({}))
        .allowed_includes([AllowedInclude::relationship("relatedModels", TestModel::related_models)])?
        .get()
        .await?;

    assert_eq!(models.len(), 5);
    assert!(!models[0].related_models.is_loaded());
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_handle_empty_includes(_app: Application) -> laravel::Result<()> {
    seed_related().await?;

    let models = include_query("")
        .allowed_includes([AllowedInclude::relationship("relatedModels", TestModel::related_models)])?
        .get()
        .await?;

    assert_eq!(models.len(), 5);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_include_model_relations(_app: Application) -> laravel::Result<()> {
    seed_related().await?;

    let models = include_query("relatedModels")
        .allowed_includes([AllowedInclude::relationship("relatedModels", TestModel::related_models)])?
        .get()
        .await?;

    assert!(models.iter().all(|model| model.related_models.len() == 2));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_include_model_relations_by_alias(_app: Application) -> laravel::Result<()> {
    seed_related().await?;

    let models = include_query("include-alias")
        .allowed_includes([AllowedInclude::relationship("include-alias", TestModel::related_models)])?
        .get()
        .await?;

    assert!(models.iter().all(|model| model.related_models.is_loaded()));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_include_an_includes_callback(_app: Application) -> laravel::Result<()> {
    seed_related().await?;

    let models = include_query("relatedModels")
        .allowed_includes([AllowedInclude::callback(
            "relatedModels",
            |query: Builder<TestModel>| {
                query.with(TestModel::related_models.query(|related| related.filter(RelatedModel::name.ends_with("a"))))
            },
        )])?
        .get()
        .await?;

    assert!(models.iter().all(|model| model.related_models.len() == 1));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_include_an_includes_count_and_exists(_app: Application) -> laravel::Result<()> {
    seed_related().await?;

    let models = include_query("relatedModelsCount,relatedModelsExists")
        .allowed_includes([
            AllowedInclude::count("relatedModelsCount", TestModel::related_models),
            AllowedInclude::exists("relatedModelsExists", TestModel::related_models),
        ])?
        .get()
        .await?;

    let json = json_of(&models);
    assert_eq!(json[0]["related_models_count"], json!(2));
    assert_eq!(json[0]["related_models_exists"], json!(true));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn allowing_an_include_also_allows_the_include_count_and_exists(_app: Application) -> laravel::Result<()> {
    seed_related().await?;

    let allowed = || AllowedInclude::relationship_with_count_and_exists("relatedModels", TestModel::related_models);

    let counted = include_query("relatedModelsCount")
        .allowed_includes(allowed())?
        .get()
        .await?;
    assert_eq!(json_of(&counted)[0]["related_models_count"], json!(2));

    let exists = include_query("relatedModelsExists")
        .allowed_includes(allowed())?
        .get()
        .await?;
    assert_eq!(json_of(&exists)[0]["related_models_exists"], json!(true));

    let loaded = include_query("relatedModels")
        .allowed_includes(allowed())?
        .get()
        .await?;
    assert!(loaded[0].related_models.is_loaded());
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_include_aggregates(_app: Application) -> laravel::Result<()> {
    seed_related().await?;

    let models = include_query("relatedModelsMaxId,relatedModelsMinId,relatedModelsSumId,relatedModelsAvgId")
        .allowed_includes([
            AllowedInclude::max("relatedModelsMaxId", TestModel::related_models, RelatedModel::id),
            AllowedInclude::min("relatedModelsMinId", TestModel::related_models, RelatedModel::id),
            AllowedInclude::sum("relatedModelsSumId", TestModel::related_models, RelatedModel::id),
            AllowedInclude::avg("relatedModelsAvgId", TestModel::related_models, RelatedModel::id),
        ])?
        .get()
        .await?;

    let first = &models[0];
    assert_eq!(first.related_models.max(RelatedModel::id), Some(2));
    assert_eq!(first.related_models.min(RelatedModel::id), Some(1));
    assert_eq!(first.related_models.sum(RelatedModel::id), 3);
    assert_eq!(first.related_models.avg(RelatedModel::id), Some(1.5));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_guards_against_invalid_includes(_app: Application) -> laravel::Result<()> {
    let error = include_query("random-model")
        .allowed_includes([AllowedInclude::relationship("relatedModels", TestModel::related_models)])
        .unwrap_err();

    assert_eq!(
        error,
        InvalidQuery::Include(InvalidIncludeQuery {
            unknown_includes: vec!["random-model".to_owned()],
            allowed_includes: vec!["relatedModels".to_owned()],
        })
    );
    assert_eq!(
        error.to_string(),
        "Requested include(s) `random-model` are not allowed. Allowed include(s) are `relatedModels`."
    );

    let error = include_query("random-model").allowed_includes([]).unwrap_err();
    assert_eq!(
        error.to_string(),
        "Requested include(s) `random-model` are not allowed. There are no allowed includes."
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_does_not_throw_invalid_include_query_exception_when_disabled_in_config(
    _app: Application,
) -> laravel::Result<()> {
    seed_related().await?;

    let config = QueryBuilderConfig {
        disable_invalid_include_query_exception: true,
        ..QueryBuilderConfig::default()
    };
    let request =
        QueryBuilderRequest::new(common::input(json!({ "include": "random-model,relatedModels" }))).with_config(config);

    let models = QueryBuilder::with_request(TestModel::query(), request)
        .allowed_includes([AllowedInclude::relationship("relatedModels", TestModel::related_models)])?
        .get()
        .await?;

    assert!(models[0].related_models.is_loaded());
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_include_multiple_model_relations(_app: Application) -> laravel::Result<()> {
    seed_related().await?;

    let models = include_query("relatedModels,relatedModelsCount")
        .allowed_includes(AllowedInclude::relationship_with_count_and_exists(
            "relatedModels",
            TestModel::related_models,
        ))?
        .get()
        .await?;

    assert!(models[0].related_models.is_loaded());
    assert_eq!(json_of(&models)[0]["related_models_count"], json!(2));
    Ok(())
}

struct CustomInclude;

impl Include<TestModel> for CustomInclude {
    fn apply(&self, query: Builder<TestModel>, include: &str) -> Builder<TestModel> {
        assert_eq!(include, "relatedModelsCount");
        query.with_count(TestModel::related_models)
    }
}

#[laravel::test(app = common::create)]
async fn it_can_include_a_custom_include_class(_app: Application) -> laravel::Result<()> {
    seed_related().await?;

    let models = include_query("relatedModelsCount")
        .allowed_includes([AllowedInclude::custom("relatedModelsCount", CustomInclude)])?
        .get()
        .await?;

    assert_eq!(json_of(&models)[0]["related_models_count"], json!(2));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_keeps_the_first_of_duplicate_allowed_includes(_app: Application) -> laravel::Result<()> {
    let query = include_query("relatedModels").allowed_includes([
        AllowedInclude::relationship("relatedModels", TestModel::related_models),
        AllowedInclude::count("relatedModels", TestModel::related_models),
    ])?;

    assert_eq!(query.to_sql()?.text(), "select * from `test_models`");
    Ok(())
}
