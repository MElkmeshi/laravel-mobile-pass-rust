use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema().create("apple_mobile_pass_registrations", |table| {
        table.uuid("id").primary();
        table.string("device_id");
        table.foreign("device_id").references("apple_mobile_pass_devices", "id");
        table.string("pass_type_id");
        table.foreign_uuid("mobile_pass_id").references("mobile_passes").cascade_on_delete();
        table.timestamps();
        table.unique(["device_id", "mobile_pass_id"]);
        table.index(["device_id", "pass_type_id"]);
    }).await
}
