//! The migration that gives each bookmark the place where it opens (D-226), on both
//! engines: a bookmark of a database at the previous migration keeps opening in a new
//! browser tab.
//!
//! The `PostgreSQL` half of each test runs only when a test server is configured.

#![allow(
    clippy::expect_used,
    reason = "helper functions of a test file may panic; the lint settings only exempt test functions"
)]

use organizr_db::Database;
use organizr_domain::{BookmarkChanges, BookmarkTarget};
use organizr_testkit::engines::fresh_postgres;
use sea_orm::ConnectionTrait;

/// The number of migrations before the one that adds the column `target`.
const PREVIOUS_VERSION: u32 = 14;

/// Runs `test` on a `SQLite` file and, when configured, on a `PostgreSQL` database, each at
/// the previous migration.
async fn at_previous_version<F>(test: F)
where
    F: AsyncFn(&Database),
{
    let folder = tempfile::tempdir().expect("a temporary folder can be made");
    let file = folder.path().join("organizr.db");
    let url = format!("sqlite:{}", file.display().to_string().replace('\\', "/"));
    let sqlite = Database::connect(&url)
        .await
        .expect("the SQLite file opens");
    sqlite
        .migrate_steps(PREVIOUS_VERSION)
        .await
        .expect("the previous migrations apply on SQLite");
    test(&sqlite).await;
    sqlite.close().await.expect("the SQLite file closes");

    if let Some(postgres) = fresh_postgres().await {
        postgres
            .database
            .migrate_steps(PREVIOUS_VERSION)
            .await
            .expect("the previous migrations apply on PostgreSQL");
        test(&postgres.database).await;
        postgres.remove().await;
    }
}

/// A bookmark as the previous version stored it, without the column `target`.
async fn store_old_bookmark(database: &Database) {
    database
        .connection()
        .execute_unprepared(
            "INSERT INTO bookmark_tabs (id, position, category_number, name, name_key, url, \
             enabled, least_access_level, image, background_color, text_color) \
             VALUES (7, 1, 1, 'Wiki', 'wiki', 'https://wiki.example.com', TRUE, 4, '', \
             '#fff', '#000')",
        )
        .await
        .expect("a bookmark is stored without a target");
}

#[tokio::test]
async fn a_stored_bookmark_keeps_opening_in_a_new_tab() {
    at_previous_version(async |database| {
        store_old_bookmark(database).await;

        database.migrate().await.expect("the migration applies");

        let bookmarks = database.bookmarks();
        let wiki = bookmarks
            .find(7)
            .await
            .expect("the bookmark reads")
            .expect("the bookmark is there");
        assert_eq!(wiki.target, BookmarkTarget::NewTab);
        assert_eq!(wiki.url, "https://wiki.example.com");

        let changed = bookmarks
            .update(
                7,
                BookmarkChanges {
                    target: Some(BookmarkTarget::Organizr),
                    ..BookmarkChanges::default()
                },
            )
            .await
            .expect("the bookmark is changed")
            .expect("the bookmark is there");
        assert_eq!(changed.target, BookmarkTarget::Organizr);
    })
    .await;
}

#[tokio::test]
async fn the_migration_is_undone_without_losing_the_bookmark() {
    at_previous_version(async |database| {
        store_old_bookmark(database).await;
        // Only this migration, so the step back undoes it and no later one.
        database
            .migrate_steps(1)
            .await
            .expect("the migration applies");

        database
            .migrate_down_steps(1)
            .await
            .expect("the migration is undone");

        database
            .migrate()
            .await
            .expect("the migration applies again");
        let wiki = database
            .bookmarks()
            .find(7)
            .await
            .expect("the bookmark reads")
            .expect("the bookmark is there");
        assert_eq!(wiki.target, BookmarkTarget::NewTab);
        assert!(
            !database
                .has_pending_migrations()
                .await
                .expect("pending are read")
        );
    })
    .await;
}
