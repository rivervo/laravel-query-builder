//! A port of the PHP package's `tests/FilterTest.php` and `tests/FiltersCallbackTest.php`.

mod common;

use common::{TestModel, filter_query, ids, insert_model, names, seed};
use laravel::db::Builder;
use laravel::testing::prelude::*;
use laravel_query_builder::{
    AllowedFilter, Boolean, Filter, FilterOperator, InvalidFilterQuery, InvalidFilterValue, InvalidQuery,
    QueryBuilderConfig,
};
use serde_json::{Value, json};

#[laravel::test(app = common::create)]
async fn it_can_filter_models_by_partial_property_by_default(_app: Application) -> laravel::Result<()> {
    seed().await?;

    let models = filter_query(json!({ "name": "name 3" }))
        .allowed_filters(["name"])?
        .get()
        .await?;

    assert_eq!(names(&models), ["name 3"]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_use_a_custom_filter_query_string_parameter(_app: Application) -> laravel::Result<()> {
    seed().await?;

    let mut config = QueryBuilderConfig::default();
    config.parameters.filter = "custom_filter".to_owned();

    let request = laravel_query_builder::QueryBuilderRequest::new(common::input(json!({
        "custom_filter": { "name": "name 2" },
    })))
    .with_config(config);

    let models = laravel_query_builder::QueryBuilder::with_request(TestModel::query(), request)
        .allowed_filters(["name"])?
        .get()
        .await?;

    assert_eq!(names(&models), ["name 2"]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_filter_models_by_an_array_as_filter_value(_app: Application) -> laravel::Result<()> {
    seed().await?;

    let models = filter_query(json!({ "name": ["name 1", "name 2"] }))
        .allowed_filters(["name"])?
        .get()
        .await?;

    assert_eq!(models.len(), 2);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_filter_partially_and_case_insensitive(_app: Application) -> laravel::Result<()> {
    seed().await?;

    let models = filter_query(json!({ "name": "NAME 4" }))
        .allowed_filters(["name"])?
        .get()
        .await?;

    assert_eq!(names(&models), ["name 4"]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_filter_results_based_on_the_partial_existence_of_a_property_in_an_array(
    _app: Application,
) -> laravel::Result<()> {
    seed().await?;
    insert_model(Some("abcdef"), None).await?;
    insert_model(Some("uvwxyz"), None).await?;

    let models = filter_query(json!({ "name": "abc,xyz" }))
        .allowed_filters([AllowedFilter::partial("name")])?
        .get()
        .await?;

    assert_eq!(names(&models), ["abcdef", "uvwxyz"]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_filter_models_and_return_an_empty_collection(_app: Application) -> laravel::Result<()> {
    seed().await?;

    let models = filter_query(json!({ "name": "None existing first name" }))
        .allowed_filters(["name"])?
        .get()
        .await?;

    assert!(models.is_empty());
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_escapes_like_wildcards_in_partial_filters(_app: Application) -> laravel::Result<()> {
    seed().await?;
    insert_model(Some("100% sure"), None).await?;

    let models = filter_query(json!({ "name": "0%" }))
        .allowed_filters(["name"])?
        .get()
        .await?;

    assert_eq!(names(&models), ["100% sure"]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_ignores_empty_values_in_an_array_partial_filter(_app: Application) -> laravel::Result<()> {
    seed().await?;

    let models = filter_query(json!({ "name": "name 2," }))
        .allowed_filters([AllowedFilter::partial("name")])?
        .get()
        .await?;

    assert_eq!(names(&models), ["name 2"]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_ignores_an_empty_array_partial_filter(_app: Application) -> laravel::Result<()> {
    seed().await?;

    let models = filter_query(json!({ "name": "," }))
        .allowed_filters([AllowedFilter::partial("name")])?
        .get()
        .await?;

    assert_eq!(models.len(), 5);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn falsy_values_are_not_ignored_when_applying_a_partial_filter(_app: Application) -> laravel::Result<()> {
    seed().await?;
    insert_model(Some("0"), None).await?;

    let models = filter_query(json!({ "name": "0" }))
        .allowed_filters([AllowedFilter::partial("name")])?
        .get()
        .await?;

    assert_eq!(names(&models), ["0"]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_filter_partial_using_begins_with_and_ends_with(_app: Application) -> laravel::Result<()> {
    seed().await?;
    insert_model(Some("Abc"), None).await?;

    let begins = filter_query(json!({ "name": "ab" }))
        .allowed_filters([AllowedFilter::begins_with("name")])?
        .get()
        .await?;
    assert_eq!(names(&begins), ["Abc"]);

    let not_begins = filter_query(json!({ "name": "bc" }))
        .allowed_filters([AllowedFilter::begins_with("name")])?
        .get()
        .await?;
    assert!(not_begins.is_empty());

    let ends = filter_query(json!({ "name": "bc" }))
        .allowed_filters([AllowedFilter::ends_with("name")])?
        .get()
        .await?;
    assert_eq!(names(&ends), ["Abc"]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_filter_and_match_results_by_exact_property(_app: Application) -> laravel::Result<()> {
    seed().await?;

    let models = filter_query(json!({ "id": "2" }))
        .allowed_filters([AllowedFilter::exact("id")])?
        .get()
        .await?;

    assert_eq!(ids(&models), [2]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_filter_and_reject_results_by_exact_property(_app: Application) -> laravel::Result<()> {
    seed().await?;

    let models = filter_query(json!({ "name": " name 1" }))
        .allowed_filters([AllowedFilter::exact("name")])?
        .get()
        .await?;

    assert!(models.is_empty());
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_filter_by_several_exact_values(_app: Application) -> laravel::Result<()> {
    seed().await?;

    let models = filter_query(json!({ "id": "1,3" }))
        .allowed_filters([AllowedFilter::exact("id").cast::<i64>()])?
        .get()
        .await?;

    assert_eq!(ids(&models), [1, 3]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_answers_an_uncastable_value_with_an_invalid_filter_value(_app: Application) -> laravel::Result<()> {
    let error = filter_query(json!({ "id": "abc" }))
        .allowed_filters([AllowedFilter::exact("id").cast::<i64>()])
        .unwrap_err();

    assert!(matches!(&error, InvalidQuery::FilterValue(InvalidFilterValue { value }) if value == "abc"));
    assert_eq!(error.to_string(), "Filter value `abc` is invalid.");
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_filter_results_by_scope(_app: Application) -> laravel::Result<()> {
    seed().await?;

    let models = filter_query(json!({ "named": "name 2" }))
        .allowed_filters([AllowedFilter::scope("named", |query: Builder<TestModel>, values| {
            let name = values.first().and_then(Value::as_str).unwrap_or_default().to_owned();
            query.filter(TestModel::name.eq(name))
        })])?
        .get()
        .await?;

    assert_eq!(names(&models), ["name 2"]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_filter_results_by_scope_with_multiple_parameters(_app: Application) -> laravel::Result<()> {
    seed().await?;

    let models = filter_query(json!({ "salary_between": "2000,4000" }))
        .allowed_filters([AllowedFilter::scope(
            "salary_between",
            |query: Builder<TestModel>, values| {
                let bound = |index: usize| {
                    values
                        .get(index)
                        .and_then(Value::as_str)
                        .and_then(|text| text.parse::<f64>().ok())
                        .unwrap_or_default()
                };
                query.filter(TestModel::salary.between(bound(0), bound(1)))
            },
        )])?
        .get()
        .await?;

    assert_eq!(names(&models), ["name 2", "name 3", "name 4"]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_filter_by_a_callback(_app: Application) -> laravel::Result<()> {
    seed().await?;

    let models = filter_query(json!({ "callback": "name 3" }))
        .allowed_filters([AllowedFilter::callback(
            "callback",
            |query: Builder<TestModel>, value: &Value, property: &str| {
                assert_eq!(property, "callback");
                query.filter(TestModel::name.eq(value.as_str().unwrap_or_default().to_owned()))
            },
        )])?
        .get()
        .await?;

    assert_eq!(names(&models), ["name 3"]);
    Ok(())
}

struct NameFilter;

impl Filter<TestModel> for NameFilter {
    fn apply(
        &self,
        query: Builder<TestModel>,
        value: &Value,
        property: &str,
    ) -> Result<Builder<TestModel>, InvalidQuery> {
        assert_eq!(property, "custom_name");
        Ok(query.filter(TestModel::name.eq(value.as_str().unwrap_or_default().to_owned())))
    }
}

#[laravel::test(app = common::create)]
async fn it_can_filter_results_by_a_custom_filter_class(_app: Application) -> laravel::Result<()> {
    seed().await?;

    let models = filter_query(json!({ "custom_name": "name 5" }))
        .allowed_filters([AllowedFilter::custom("custom_name", NameFilter)])?
        .get()
        .await?;

    assert_eq!(names(&models), ["name 5"]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_filter_by_multiple_filters(_app: Application) -> laravel::Result<()> {
    seed().await?;

    let models = filter_query(json!({ "name": "name 1,name 2", "id": "2" }))
        .allowed_filters([AllowedFilter::partial("name"), AllowedFilter::exact("id")])?
        .get()
        .await?;

    assert_eq!(names(&models), ["name 2"]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_guards_against_invalid_filters(_app: Application) -> laravel::Result<()> {
    let error = filter_query(json!({ "name": "John" }))
        .allowed_filters(["id", "full_name"])
        .unwrap_err();

    assert_eq!(
        error,
        InvalidQuery::Filter(InvalidFilterQuery {
            unknown_filters: vec!["name".to_owned()],
            allowed_filters: vec!["id".to_owned(), "full_name".to_owned()],
        })
    );
    assert_eq!(
        error.to_string(),
        "Requested filter(s) `name` are not allowed. Allowed filter(s) are `id, full_name`."
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_does_not_throw_invalid_filter_exception_when_disabled_in_config(_app: Application) -> laravel::Result<()> {
    seed().await?;

    let config = QueryBuilderConfig {
        disable_invalid_filter_query_exception: true,
        ..QueryBuilderConfig::default()
    };
    let request = laravel_query_builder::QueryBuilderRequest::new(common::input(json!({
        "filter": { "name": "John" },
    })))
    .with_config(config);

    let models = laravel_query_builder::QueryBuilder::with_request(TestModel::query(), request)
        .allowed_filters(["id"])?
        .get()
        .await?;

    assert_eq!(models.len(), 5);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_should_not_apply_a_filter_if_the_supplied_value_is_ignored(_app: Application) -> laravel::Result<()> {
    seed().await?;

    let models = filter_query(json!({ "name": "-1" }))
        .allowed_filters([AllowedFilter::exact("name").ignore(["-1"])])?
        .get()
        .await?;

    assert_eq!(models.len(), 5);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_should_apply_the_filter_on_the_subset_of_allowed_values(_app: Application) -> laravel::Result<()> {
    seed().await?;

    let models = filter_query(json!({ "name": "name 1,name 2" }))
        .allowed_filters([AllowedFilter::exact("name").ignore(["name 2"])])?
        .get()
        .await?;

    assert_eq!(names(&models), ["name 1"]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_ignores_true_and_false_given_as_strings(_app: Application) -> laravel::Result<()> {
    seed().await?;

    for value in ["true", "false"] {
        let models = filter_query(json!({ "name": value }))
            .allowed_filters([AllowedFilter::exact("name").ignore(["true", "false"])])?
            .get()
            .await?;

        assert_eq!(models.len(), 5);
    }
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_matches_ignored_values_loosely_but_keeps_booleans(_app: Application) -> laravel::Result<()> {
    let received = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));

    let cases: Vec<(Value, Vec<Value>, Vec<Value>)> = vec![
        (json!(false), vec![json!(null), json!("")], vec![json!(false)]),
        (json!(true), vec![json!("any")], vec![json!(true)]),
        (json!(false), vec![json!(0), json!("0")], vec![json!(false)]),
        (json!(false), vec![json!(false)], vec![]),
        (json!(true), vec![json!("true")], vec![]),
        (json!(false), vec![json!(true), json!("true")], vec![json!(false)]),
        (
            json!([false, null, true, "any"]),
            vec![json!(null), json!("any")],
            vec![json!([false, true])],
        ),
    ];

    for (value, ignored, expected) in cases {
        received.lock().unwrap().clear();
        let sink = std::sync::Arc::clone(&received);

        let filter = AllowedFilter::callback(
            "conditions",
            move |query: Builder<TestModel>, value: &Value, _: &str| {
                sink.lock().unwrap().push(value.clone());
                query
            },
        )
        .ignore(ignored)
        .nullable(true)
        .default(value);

        filter_query(json!({})).allowed_filters([filter])?;

        assert_eq!(*received.lock().unwrap(), expected);
    }
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_resolves_queries_using_the_internal_name(_app: Application) -> laravel::Result<()> {
    seed().await?;

    let models = filter_query(json!({ "nickname": "name 4" }))
        .allowed_filters([AllowedFilter::exact("nickname").internal_name("name")])?
        .get()
        .await?;

    assert_eq!(names(&models), ["name 4"]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_filter_using_boolean_flags(_app: Application) -> laravel::Result<()> {
    seed().await?;

    let visible = filter_query(json!({ "is_visible": "true" }))
        .allowed_filters([AllowedFilter::exact("is_visible")])?
        .get()
        .await?;
    let hidden = filter_query(json!({ "is_visible": "false" }))
        .allowed_filters([AllowedFilter::exact("is_visible")])?
        .get()
        .await?;

    assert_eq!(visible.len(), 3);
    assert_eq!(hidden.len(), 2);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_should_apply_a_default_filter_value_if_nothing_in_request(_app: Application) -> laravel::Result<()> {
    seed().await?;

    let models = filter_query(json!({}))
        .allowed_filters([AllowedFilter::partial("name").default("name 5")])?
        .get()
        .await?;

    assert_eq!(names(&models), ["name 5"]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_does_not_apply_default_filter_when_filter_exists_and_default_is_set(
    _app: Application,
) -> laravel::Result<()> {
    seed().await?;

    let models = filter_query(json!({ "name": "name 1" }))
        .allowed_filters([AllowedFilter::partial("name").default("name 5")])?
        .get()
        .await?;

    assert_eq!(names(&models), ["name 1"]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_should_apply_a_null_default_filter_value_if_nothing_in_request(_app: Application) -> laravel::Result<()> {
    seed().await?;
    insert_model(None, None).await?;

    let models = filter_query(json!({}))
        .allowed_filters([AllowedFilter::exact("name").default(Value::Null)])?
        .get()
        .await?;

    assert_eq!(ids(&models), [6]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_should_apply_a_nullable_filter_when_filter_exists_and_is_null(_app: Application) -> laravel::Result<()> {
    seed().await?;
    insert_model(None, None).await?;

    let models = filter_query(json!({ "name": null }))
        .allowed_filters([AllowedFilter::exact("name").nullable(true)])?
        .get()
        .await?;
    assert_eq!(ids(&models), [6]);

    let skipped = filter_query(json!({ "name": null }))
        .allowed_filters([AllowedFilter::exact("name")])?
        .get()
        .await?;
    assert_eq!(skipped.len(), 6);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_should_not_filter_at_all_if_a_default_value_is_set_and_unset_afterwards(
    _app: Application,
) -> laravel::Result<()> {
    seed().await?;

    let models = filter_query(json!({}))
        .allowed_filters([AllowedFilter::partial("name").default("name 5").unset_default()])?
        .get()
        .await?;

    assert_eq!(models.len(), 5);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_set_a_per_filter_delimiter(_app: Application) -> laravel::Result<()> {
    seed().await?;
    insert_model(Some("a,b"), None).await?;

    let models = filter_query(json!({ "name": "name 1|name 2" }))
        .allowed_filters([AllowedFilter::exact("name").delimiter("|")])?
        .get()
        .await?;
    assert_eq!(names(&models), ["name 1", "name 2"]);

    let models = filter_query(json!({ "name": "a,b" }))
        .allowed_filters([AllowedFilter::exact("name").delimiter("")])?
        .get()
        .await?;
    assert_eq!(names(&models), ["a,b"]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_disable_filter_delimiter_splitting_globally(_app: Application) -> laravel::Result<()> {
    seed().await?;
    insert_model(Some("a,b"), None).await?;

    let config = QueryBuilderConfig {
        filter_value_splitting_enabled: false,
        ..QueryBuilderConfig::default()
    };
    let request = laravel_query_builder::QueryBuilderRequest::new(common::input(json!({
        "filter": { "name": "a,b" },
    })))
    .with_config(config);

    let models = laravel_query_builder::QueryBuilder::with_request(TestModel::query(), request)
        .allowed_filters([AllowedFilter::exact("name")])?
        .get()
        .await?;

    assert_eq!(names(&models), ["a,b"]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_filter_with_operator_filters(_app: Application) -> laravel::Result<()> {
    insert_model(Some("John Doe"), Some(5000.0)).await?;
    insert_model(Some("Max Doe"), Some(2000.0)).await?;

    let count = |filters: Value, filter: AllowedFilter<TestModel>| async move {
        filter_query(filters)
            .allowed_filters([filter])
            .unwrap()
            .count()
            .await
            .unwrap()
    };

    let op = |name: &str, operator| AllowedFilter::operator(name, operator, Boolean::And);

    assert_eq!(
        count(json!({ "name": "John Doe" }), op("name", FilterOperator::Equal)).await,
        1
    );
    assert_eq!(
        count(json!({ "name": "John Doe" }), op("name", FilterOperator::NotEqual)).await,
        1
    );
    assert_eq!(
        count(json!({ "salary": "3000" }), op("salary", FilterOperator::GreaterThan)).await,
        1
    );
    assert_eq!(
        count(json!({ "salary": "7000" }), op("salary", FilterOperator::LessThan)).await,
        2
    );
    assert_eq!(
        count(
            json!({ "salary": "5000" }),
            op("salary", FilterOperator::GreaterThanOrEqual)
        )
        .await,
        1
    );
    assert_eq!(
        count(
            json!({ "salary": "2000" }),
            op("salary", FilterOperator::LessThanOrEqual)
        )
        .await,
        1
    );
    assert_eq!(
        count(
            json!({ "name": "John Doe,Max Doe" }),
            AllowedFilter::operator("name", FilterOperator::Equal, Boolean::Or)
        )
        .await,
        2
    );
    assert_eq!(
        count(json!({ "name": "John Doe,Max Doe" }), op("name", FilterOperator::Equal)).await,
        0
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_filter_salary_with_dynamic_operator_filters(_app: Application) -> laravel::Result<()> {
    for salary in [1000.0, 2000.0, 3000.0, 4000.0, 5000.0] {
        insert_model(Some("x"), Some(salary)).await?;
    }

    let count = |value: &str| {
        let value = value.to_owned();
        async move {
            filter_query(json!({ "salary": value }))
                .allowed_filters([AllowedFilter::operator("salary", FilterOperator::Dynamic, Boolean::And)])
                .unwrap()
                .count()
                .await
                .unwrap()
        }
    };

    assert_eq!(count(">2000").await, 3);
    assert_eq!(count(">=2000").await, 4);
    assert_eq!(count("<2000").await, 1);
    assert_eq!(count("<=2000").await, 2);
    assert_eq!(count("<>2000").await, 4);
    assert_eq!(count("=2000").await, 1);
    assert_eq!(count("2000").await, 1);
    assert_eq!(count(">1000,<4000").await, 2);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_filter_with_dynamic_operator_filter_when_value_contains_an_equals_sign(
    _app: Application,
) -> laravel::Result<()> {
    for (filter_value, name) in [
        ("key=value", "key=value"),
        ("=key=value", "key=value"),
        ("a2V5==", "a2V5=="),
    ] {
        laravel::db::table("test_models").delete().await?;
        insert_model(Some(name), None).await?;
        insert_model(Some(&name[1..]), None).await?;

        let models = filter_query(json!({ "name": filter_value }))
            .allowed_filters([AllowedFilter::operator("name", FilterOperator::Dynamic, Boolean::And)])?
            .get()
            .await?;

        assert_eq!(names(&models), [name]);
    }
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_can_filter_with_nullable_operator_filters_and_null_values(_app: Application) -> laravel::Result<()> {
    insert_model(None, Some(1000.0)).await?;
    insert_model(Some("John"), Some(2000.0)).await?;

    let equal_null = filter_query(json!({ "name": null }))
        .allowed_filters([AllowedFilter::operator("name", FilterOperator::Equal, Boolean::And).nullable(true)])?
        .get()
        .await?;
    assert_eq!(ids(&equal_null), [1]);

    // An empty value after the operator compares with null.
    let not_null = filter_query(json!({ "name": "<>" }))
        .allowed_filters([AllowedFilter::operator("name", FilterOperator::Dynamic, Boolean::And).nullable(true)])?
        .get()
        .await?;
    assert_eq!(names(&not_null), ["John"]);
    Ok(())
}

#[laravel::test(app = common::create)]
async fn it_qualifies_filter_columns_with_the_table(_app: Application) -> laravel::Result<()> {
    let sql = filter_query(json!({ "name": "x" }))
        .allowed_filters([AllowedFilter::exact("name")])?
        .to_sql()?;

    assert_eq!(sql.text(), "select * from `test_models` where `test_models`.`name` = ?");
    Ok(())
}
