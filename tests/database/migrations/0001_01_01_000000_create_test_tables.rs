use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("test_models", |table| {
            table.id();
            table.timestamps();
            table.string("name").nullable();
            table.string("full_name").nullable();
            table.double("salary").nullable();
            table.boolean("is_visible").default(true);
            table.soft_deletes();
        })
        .await?;

    tx.schema()
        .create("related_models", |table| {
            table.id();
            table.integer("test_model_id");
            table.string("name");
            table.string("full_name").nullable();
        })
        .await
}
