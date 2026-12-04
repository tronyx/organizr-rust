//! Gives each bookmark the place where it opens its address (D-226): `target` of
//! `bookmark_tabs`. Every bookmark that exists keeps opening in a new browser tab, as in
//! PHP Organizr, so the column starts as `new-tab`.

use sea_orm_migration::prelude::*;
use sea_orm_migration::schema::string;

const TABS: &str = "bookmark_tabs";
const TARGET: &str = "target";

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(TABS)
                    .add_column(string(TARGET).default("new-tab"))
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(Table::alter().table(TABS).drop_column(TARGET).to_owned())
            .await
    }
}
