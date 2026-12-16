use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema().create("mobile_passes", |table| {
        table.uuid("id").primary();
        table.string("pass_serial").unique();
        table.string("type");
        table.string("platform");
        table.string("builder_name");
        table.json("content");
        table.json("images");
        table.json("locales").nullable();
        table.string("download_name").nullable();
        table.big_integer("model_id").nullable();
        table.string("model_type").nullable();
        table.timestamp("expired_at").nullable();
        table.timestamps();
        table.index(["model_type", "model_id"]);
    }).await
}
