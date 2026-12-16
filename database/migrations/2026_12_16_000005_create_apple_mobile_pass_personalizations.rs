use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema().create("apple_mobile_pass_personalizations", |table| {
        table.uuid("id").primary();
        table.foreign_uuid("mobile_pass_id").unique().references("mobile_passes").cascade_on_delete();
        table.string("description");
        table.json("required_fields");
        table.text("terms_and_conditions").nullable();
        table.string("personalization_token").nullable();
        table.json("submitted_info").nullable();
        table.timestamp("personalized_at").nullable();
        table.timestamps();
    }).await
}
