use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema().create("apple_mobile_pass_devices", |table| {
        table.string("id").primary();
        table.string("push_token");
        table.timestamps();
    }).await
}
