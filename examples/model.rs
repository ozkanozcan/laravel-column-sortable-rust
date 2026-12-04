//! A sortable model with a relation, run against an in-memory SQLite database.
//!
//! ```shell
//! cargo run --example model
//! ```
//!
//! In a real application you register `ColumnSortableServiceProvider` in `src/app.rs`, call
//! `User::query().sortable(&request)?` in a handler and write `{{ sortablelink("name") }}` in the template.

use laravel::Application;
use laravel::config::database::ConnectionConfig;
use laravel::db;
use laravel::model::{create, model};
use laravel_column_sortable::integration::relations;
use laravel_column_sortable::{
    ColumnSortableServiceProvider, DefaultSort, Direction, RequestState, Sortable, SortableLink, SortableOptions,
    SortableQuery, SortableSpec,
};

#[model]
pub struct User {
    pub id: i64,
    pub name: String,
}

#[model]
pub struct UserDetail {
    pub id: i64,
    pub user_id: i64,
    pub phone_number: String,
}

impl Sortable for User {
    fn sortable() -> SortableSpec {
        SortableSpec::new("users")
            .sortable(["id", "name"])
            .relation(relations::has_one::<User, UserDetail>("detail", "user_id").sortable(["phone_number"]))
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> laravel::Result<()> {
    let app = Application::configure()
        .with_providers(|providers| {
            providers.add(ColumnSortableServiceProvider);
        })
        .with_config(|config, _| {
            let mut connection = ConnectionConfig::new("sqlite::memory:");
            connection.max_connections = 1;
            config.database.default = "app".into();
            config.database.add_connection("app", connection);
        })
        .create();

    app.scope(async || {
        let connection = db::default_connection()?;
        connection
            .schema()
            .create("users", |table| {
                table.id();
                table.string("name");
            })
            .await?;
        connection
            .schema()
            .create("user_details", |table| {
                table.id();
                table.big_integer("user_id");
                table.string("phone_number");
            })
            .await?;

        for (name, phone) in [("Bob", "200"), ("Alice", "300"), ("Carol", "100")] {
            let user = create!(User { name }).await?;
            create!(UserDetail {
                user_id: user.id,
                phone_number: phone
            })
            .await?;
        }

        // What `?sort=detail.phone_number&direction=desc` does, and what the first visit does.
        let options = SortableOptions::default();
        let mut request = RequestState::new("/users", "sort=detail.phone_number&direction=desc");
        let users = User::query().sortable_with(&mut request, None, &options)?.get().await?;
        println!(
            "by phone desc: {:?}",
            users.iter().map(|user| &user.name).collect::<Vec<_>>()
        );

        let mut first_visit = RequestState::new("/users", "");
        let default = DefaultSort::new("name", Direction::Asc);
        let users = User::query()
            .sortable_with(&mut first_visit, Some(&default), &options)?
            .get()
            .await?;
        println!(
            "default by name: {:?}",
            users.iter().map(|user| &user.name).collect::<Vec<_>>()
        );

        println!("{}", SortableLink::new("name").render(&mut first_visit, &options)?);

        Ok(())
    })
    .await
}
