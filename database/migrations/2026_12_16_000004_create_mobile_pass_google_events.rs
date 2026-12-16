use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema().create("mobile_pass_google_events", |table| {
        table.uuid("id").primary();
        table.foreign_uuid("mobile_pass_id").references("mobile_passes").cascade_on_delete();
        table.string("event_type");
        table.timestamp("received_at");
        table.json("raw_payload").nullable();
        table.timestamps();
        table.index(["mobile_pass_id", "event_type"]);
        table.index("received_at");
    }).await
}
