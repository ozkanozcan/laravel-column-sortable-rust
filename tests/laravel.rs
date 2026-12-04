//! The `Sortable` scope against the framework's in-memory SQLite: ordering, relation joins, defaults, aliases and
//! hooks.
#![cfg(feature = "laravel")]
#![allow(clippy::field_reassign_with_default)]

use laravel::config::database::ConnectionConfig;
use laravel::db::Builder;
use laravel::foundation::ApplicationBuilder;
use laravel::model::{create, model};
use laravel::testing::prelude::*;
use laravel_column_sortable::integration::{order, relations};
use laravel_column_sortable::{
    ColumnSortableServiceProvider, DefaultSort, Direction, Error, JoinType, RelationSpec, RequestState, SortHook,
    Sortable, SortableOptions, SortableQuery, SortableSpec,
};

#[model]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    #[default]
    pub secret: String,
    pub manager_id: Option<i64>,
}

#[model]
pub struct UserDetail {
    pub id: i64,
    pub user_id: i64,
    pub address: String,
    pub phone_number: String,
}

impl Sortable for User {
    fn sortable() -> SortableSpec {
        SortableSpec::new("users")
            .sortable(["id", "name", "email", "manager_id"])
            .sortable_as(["name_length"])
            .relation(relations::has_one::<User, UserDetail>("detail", "user_id").sortable(["address", "phone_number"]))
            .relation(RelationSpec::belongs_to("manager", "users", "manager_id", "id").sortable(["name"]))
            .relation(RelationSpec::unsupported("posts", "has_many"))
    }

    fn sortable_hooks() -> Vec<SortHook<Self>> {
        vec![SortHook::new("email_domain", |query: Builder<User>, direction| {
            query.order_by(order("users.email", direction))
        })]
    }
}

fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(ColumnSortableServiceProvider);
        })
        .with_config(|config, _| {
            let mut connection = ConnectionConfig::new("sqlite::memory:");
            connection.max_connections = 1;
            config.database.default = "app".into();
            config.database.add_connection("app", connection);
        })
}

async fn seed() -> laravel::Result<()> {
    let connection = laravel::db::default_connection()?;

    connection
        .schema()
        .create("users", |table| {
            table.id();
            table.string("name");
            table.string("email");
            table.string("secret").default("");
            table.big_integer("manager_id").nullable();
        })
        .await?;
    connection
        .schema()
        .create("user_details", |table| {
            table.id();
            table.big_integer("user_id");
            table.string("address");
            table.string("phone_number");
        })
        .await?;

    let carol = create!(User {
        name: "Carol",
        email: "carol@x.test",
        manager_id: None
    })
    .await?;
    let alice = create!(User {
        name: "Alice",
        email: "alice@x.test",
        manager_id: Some(carol.id)
    })
    .await?;
    let bob = create!(User {
        name: "Bob",
        email: "bob@x.test",
        manager_id: Some(alice.id)
    })
    .await?;

    create!(UserDetail {
        user_id: alice.id,
        address: "Zeta street",
        phone_number: "300"
    })
    .await?;
    create!(UserDetail {
        user_id: bob.id,
        address: "Alpha street",
        phone_number: "100"
    })
    .await?;
    // Carol has no detail row: the left join keeps her and sorts her as NULL.

    Ok(())
}

async fn names(query: Builder<User>) -> laravel::Result<Vec<String>> {
    Ok(query.get().await?.into_iter().map(|user| user.name).collect())
}

fn sorted(sort: &str, direction: &str) -> RequestState {
    RequestState::new("/users", &format!("sort={sort}&direction={direction}"))
}

fn options() -> SortableOptions {
    SortableOptions::default()
}

#[tokio::test]
async fn a_column_is_ordered_in_both_directions() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            seed().await?;

            let ascending = User::query()
                .sortable_with(&mut sorted("name", "asc"), None, &options())
                .expect("plan");
            let descending = User::query()
                .sortable_with(&mut sorted("name", "desc"), None, &options())
                .expect("plan");

            assert_eq!(names(ascending).await?, ["Alice", "Bob", "Carol"]);
            assert_eq!(names(descending).await?, ["Carol", "Bob", "Alice"]);

            Ok(())
        })
        .await
}

#[tokio::test]
async fn a_column_outside_the_allowlist_is_ignored() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            seed().await?;

            let query = User::query()
                .sortable_with(&mut sorted("secret", "desc"), None, &options())
                .expect("plan");

            // Insertion order: nothing was ordered.
            assert_eq!(names(query).await?, ["Carol", "Alice", "Bob"]);

            Ok(())
        })
        .await
}

#[tokio::test]
async fn a_has_one_column_joins_and_keeps_the_users_without_a_row() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            seed().await?;

            let ascending = User::query()
                .sortable_with(&mut sorted("detail.phone_number", "asc"), None, &options())
                .expect("plan");
            let descending = User::query()
                .sortable_with(&mut sorted("detail.address", "desc"), None, &options())
                .expect("plan");

            // NULL sorts first in ascending order on SQLite.
            assert_eq!(names(ascending).await?, ["Carol", "Bob", "Alice"]);
            assert_eq!(names(descending).await?, ["Alice", "Bob", "Carol"]);

            Ok(())
        })
        .await
}

#[tokio::test]
async fn a_self_referencing_relation_joins_an_alias() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            seed().await?;

            let by_manager = User::query()
                .sortable_with(&mut sorted("manager.name", "asc"), None, &options())
                .expect("plan");

            // Carol has no manager (NULL first), Bob's manager is Alice, Alice's is Carol.
            assert_eq!(names(by_manager).await?, ["Carol", "Bob", "Alice"]);

            Ok(())
        })
        .await
}

#[tokio::test]
async fn inner_join_drops_the_users_without_a_row() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            seed().await?;

            let mut inner = options();
            inner.join_type = JoinType::Inner;
            let query = User::query()
                .sortable_with(&mut sorted("detail.phone_number", "asc"), None, &inner)
                .expect("plan");

            assert_eq!(names(query).await?, ["Bob", "Alice"]);

            Ok(())
        })
        .await
}

#[tokio::test]
async fn relation_errors_carry_the_php_codes() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            seed().await?;

            let errors = [
                ("detail..phone_number", Some(0)),
                ("nope.column", Some(1)),
                ("posts.title", Some(2)),
                ("truncate.x", Some(1)),
            ];

            for (sort, code) in errors {
                let error = User::query()
                    .sortable_with(&mut sorted(sort, "asc"), None, &options())
                    .expect_err("an error");

                assert_eq!(error.code(), code, "{sort}: {error}");
            }

            Ok(())
        })
        .await
}

#[tokio::test]
async fn the_default_sort_applies_and_is_visible_to_the_links() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            seed().await?;

            let mut request = RequestState::new("/users", "");
            let query = User::query()
                .sortable_with(
                    &mut request,
                    Some(&DefaultSort::new("name", Direction::Desc)),
                    &options(),
                )
                .expect("plan");

            assert_eq!(names(query).await?, ["Carol", "Bob", "Alice"]);
            assert_eq!((request.sort(), request.direction()), (Some("name"), Some("desc")));

            let mut unmodified = RequestState::new("/users", "");
            let mut no_modification = options();
            no_modification.allow_request_modification = false;
            let _ = User::query()
                .sortable_with(&mut unmodified, Some(&DefaultSort::column("name")), &no_modification)
                .expect("plan");

            assert_eq!(unmodified.sort(), None);

            Ok(())
        })
        .await
}

#[tokio::test]
async fn a_hook_takes_over_the_ordering() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            seed().await?;

            // The hook is marked by the model's hooks, which `sortable_with` adds to the spec.
            let query = User::query()
                .sortable_with(&mut sorted("email_domain", "desc"), None, &options())
                .expect("plan");

            assert_eq!(names(query).await?, ["Carol", "Bob", "Alice"]);

            Ok(())
        })
        .await
}

#[tokio::test]
async fn an_alias_is_ordered_without_a_table_prefix() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            seed().await?;

            let plan = User::sortable()
                .plan(
                    &laravel_column_sortable::SortInput::new("name_length", "desc"),
                    &options(),
                )
                .expect("plan");

            assert_eq!(
                plan.order.map(|order| order.qualified()),
                Some("name_length".to_owned())
            );

            Ok(())
        })
        .await
}

#[test]
fn malformed_sort_is_an_error_without_a_database() {
    let error = SortableSpec::new("users")
        .sortable(["id"])
        .plan(&laravel_column_sortable::SortInput::new("a.b.c", "asc"), &options())
        .expect_err("malformed");

    assert_eq!(error, Error::MalformedSort("a.b.c".to_owned()));
}

#[tokio::test]
async fn the_config_section_reads_the_environment() -> laravel::Result<()> {
    let app = configure()
        .with_envs([
            ("COLUMNSORTABLE_ASC_SUFFIX", "-up"),
            ("COLUMNSORTABLE_DESC_SUFFIX", "-down"),
            ("COLUMNSORTABLE_FORMATTING_FUNCTION", "strtoupper"),
            ("COLUMNSORTABLE_ALPHA_ROWS", "title, summary"),
            ("COLUMNSORTABLE_ANCHOR_CLASS", "sortable"),
            ("COLUMNSORTABLE_DEFAULT_DIRECTION", "desc"),
            ("COLUMNSORTABLE_JOIN_TYPE", "inner"),
            ("COLUMNSORTABLE_ENABLE_ICONS", "false"),
        ])
        .create();

    app.scope(async || {
        let options = laravel_column_sortable::ColumnSortableConfig::current();

        assert_eq!(
            (options.asc_suffix.as_str(), options.desc_suffix.as_str()),
            ("-up", "-down")
        );
        assert_eq!(options.formatting_function, laravel_column_sortable::TitleFormat::Upper);
        assert_eq!(options.columns[0].rows, ["title", "summary"]);
        assert_eq!(options.anchor_class.as_deref(), Some("sortable"));
        assert_eq!(options.default_direction, Direction::Desc);
        assert_eq!(options.join_type, JoinType::Inner);
        assert!(!options.enable_icons);

        Ok::<(), laravel::Error>(())
    })
    .await?;

    // The defaults are the PHP package's.
    configure()
        .create()
        .scope(async || {
            assert_eq!(
                laravel_column_sortable::ColumnSortableConfig::current(),
                SortableOptions::default()
            );

            Ok::<(), laravel::Error>(())
        })
        .await
}

#[tokio::test]
async fn a_model_sorts_by_every_column_unless_it_narrows_the_spec() -> laravel::Result<()> {
    #[model]
    pub struct Tag {
        pub id: i64,
        pub label: String,
    }

    impl Sortable for Tag {}

    configure()
        .create()
        .scope(async || {
            laravel::db::default_connection()?
                .schema()
                .create("tags", |table| {
                    table.id();
                    table.string("label");
                })
                .await?;
            create!(Tag { label: "b" }).await?;
            create!(Tag { label: "a" }).await?;

            let mut request = sorted("label", "asc");
            let tags = Tag::query()
                .sortable_with(&mut request, None, &options())
                .expect("plan")
                .get()
                .await?;

            assert_eq!(tags.into_iter().map(|tag| tag.label).collect::<Vec<_>>(), ["a", "b"]);
            assert!(Tag::sortable().allows("id") && !Tag::sortable().allows("nope"));

            Ok(())
        })
        .await
}
