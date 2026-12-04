#![allow(dead_code)]

use laravel::db::{self, values};
use laravel::foundation::ApplicationBuilder;
use laravel::http::Request;
use laravel::model::{BelongsTo, HasMany, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel_query_builder::{
    AllowedFilter, AllowedInclude, AllowedSort, QueryBuilder, QueryBuilderRequest, QueryBuilderServiceProvider,
};
use serde_json::{Map, Value};

#[model]
pub struct TestModel {
    pub id: i64,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
    pub name: Option<String>,
    pub full_name: Option<String>,
    pub salary: Option<f64>,
    pub is_visible: bool,
    pub deleted_at: Option<Timestamp>,
    #[has_many]
    pub related_models: HasMany<RelatedModel>,
}

#[model]
pub struct RelatedModel {
    pub id: i64,
    pub test_model_id: i64,
    pub name: String,
    pub full_name: Option<String>,
    #[belongs_to]
    pub test_model: BelongsTo<TestModel>,
}

/// GET /test-models, like the PHP package's endpoint test.
async fn index(request: Request) -> laravel::Result<Json<Value>> {
    let query = QueryBuilder::for_query(TestModel::query(), &request)?
        .allowed_filters([AllowedFilter::partial("name"), AllowedFilter::exact("id")])?
        .allowed_sorts([AllowedSort::field("name"), AllowedSort::field("id")])?
        .allowed_fields(["id", "name"])?
        .allowed_includes(AllowedInclude::relationship_with_count_and_exists(
            "relatedModels",
            TestModel::related_models,
        ))?;

    let models = query.get().await?;

    Ok(Json(query.sparse(&models)?))
}

laravel::db::migrations!(fn migrations = "tests/database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("DATABASE_URL", "sqlite::memory:")])
        .with_providers(|providers| {
            providers.add(QueryBuilderServiceProvider);
        })
        .with_routing(|routing, _| {
            routing.api(|route| {
                route.get("/test-models", index);
            });
        })
        .with_migrations(migrations())
        .refresh_database()
}

pub fn create() -> Application {
    configure().create()
}

/// Five test models, named `name 1` to `name 5`, with salaries 1000 to 5000.
pub async fn seed() -> laravel::Result<()> {
    for index in 1..=5_i64 {
        db::table("test_models")
            .insert(values! {
                name: format!("name {index}"),
                full_name: format!("Full Name {index}"),
                salary: (index * 1000) as f64,
                is_visible: index % 2 == 1,
            })
            .await?;
    }

    Ok(())
}

pub async fn insert_model(name: Option<&str>, salary: Option<f64>) -> laravel::Result<()> {
    db::table("test_models")
        .insert(values! { name: name.map(str::to_owned), salary: salary, is_visible: true })
        .await?;
    Ok(())
}

pub async fn insert_related(test_model_id: i64, name: &str) -> laravel::Result<()> {
    db::table("related_models")
        .insert(values! { test_model_id: test_model_id, name: name })
        .await?;
    Ok(())
}

/// The input of a request, from JSON.
pub fn input(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        _ => panic!("the input must be an object"),
    }
}

/// `QueryBuilder::for(TestModel::class, new Request($input))`.
pub fn query(value: Value) -> QueryBuilder<TestModel> {
    QueryBuilder::with_request(TestModel::query(), QueryBuilderRequest::new(input(value)))
}

/// `createQueryFromFilterRequest($filters)`.
pub fn filter_query(filters: Value) -> QueryBuilder<TestModel> {
    query(serde_json::json!({ "filter": filters }))
}

pub fn names(models: &[TestModel]) -> Vec<String> {
    models
        .iter()
        .map(|model| model.name.clone().unwrap_or_default())
        .collect()
}

pub fn ids(models: &[TestModel]) -> Vec<i64> {
    models.iter().map(|model| model.id).collect()
}
