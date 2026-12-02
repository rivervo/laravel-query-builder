//! Real routed requests: the parameters come from the URL's query string, as PHP's
//! `$request->input()` reads them, and a parameter that isn't allowed is a `400`.

mod common;

use common::{insert_related, seed};
use laravel::testing::prelude::*;
use serde_json::Value;

fn ids(body: &Value) -> Vec<i64> {
    body.as_array()
        .expect("a list of models")
        .iter()
        .map(|model| model["id"].as_i64().expect("an id"))
        .collect()
}

#[laravel::test(app = common::create)]
async fn it_filters_by_the_query_string(app: Application) -> laravel::Result<()> {
    seed().await?;

    let body = app.get("/api/test-models?filter[id]=2").await.assert_ok().json();
    assert_eq!(ids(&body), [2]);

    let body = app
        .get("/api/test-models?filter%5Bname%5D=name%203")
        .await
        .assert_ok()
        .json();
    assert_eq!(ids(&body), [3]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_sorts_by_the_query_string(app: Application) -> laravel::Result<()> {
    seed().await?;

    let body = app.get("/api/test-models?sort=-id").await.assert_ok().json();
    assert_eq!(ids(&body), [5, 4, 3, 2, 1]);

    let body = app
        .get("/api/test-models?filter[name]=name&sort=-name&fields=id")
        .await
        .assert_ok()
        .json();
    assert_eq!(ids(&body), [5, 4, 3, 2, 1]);
    assert_eq!(body[0], serde_json::json!({ "id": 5 }));
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_includes_by_the_query_string(app: Application) -> laravel::Result<()> {
    seed().await?;
    insert_related(1, "a").await?;
    insert_related(1, "b").await?;

    let body = app
        .get("/api/test-models?filter[id]=1&include=relatedModelsCount")
        .await
        .assert_ok()
        .json();
    assert_eq!(body[0]["related_models_count"], 2);

    let body = app.get("/api/test-models?filter[id]=1").await.assert_ok().json();
    assert!(body[0].get("related_models_count").is_none());
    Ok(())
}

#[laravel::test(app = common::create)]
async fn parameters_that_are_not_allowed_are_bad_requests(app: Application) -> laravel::Result<()> {
    seed().await?;

    app.get("/api/test-models?filter[secret]=1").await.assert_status(400);
    app.get("/api/test-models?sort=salary").await.assert_status(400);
    app.get("/api/test-models?include=secrets").await.assert_status(400);
    app.get("/api/test-models?fields=salary").await.assert_status(400);
    app.get("/api/test-models").await.assert_ok();
    Ok(())
}
