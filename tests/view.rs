//! The `sortablelink()` and `sortableurl()` template functions, the `Request` scope and the middleware that feeds them.
#![cfg(feature = "minijinja")]

use laravel::config::database::ConnectionConfig;
use laravel::foundation::ApplicationBuilder;
use laravel::http::Request;
use laravel::model::{create, model};
use laravel::testing::prelude::*;
use laravel::view::{View, view};
use laravel_column_sortable::integration::relations;
use laravel_column_sortable::{
    ColumnSortableServiceProvider, DefaultSort, Direction, Sortable, SortableQuery, SortableRequest, SortableSpec,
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

async fn index(request: Request) -> laravel::Result<View> {
    let users = User::query()
        .sortable(&request)
        .map_err(|error| laravel::Error::new(400, error))?
        .get()
        .await?;
    let names: Vec<String> = users.into_iter().map(|user| user.name).collect();

    Ok(view("sort::users", serde_json::json!({ "names": names })))
}

async fn with_default(request: Request) -> laravel::Result<View> {
    let users = User::query()
        .sortable_default(&request, DefaultSort::new("name", Direction::Desc))
        .map_err(|error| laravel::Error::new(400, error))?
        .get()
        .await?;
    let names: Vec<String> = users.into_iter().map(|user| user.name).collect();

    Ok(view("sort::users", serde_json::json!({ "names": names })))
}

async fn paged(request: Request) -> laravel::Result<laravel::http::Json<serde_json::Value>> {
    let page = User::query()
        .sortable(&request)
        .map_err(|error| laravel::Error::new(400, error))?
        .paginate(1)
        .await?
        .appends(request.query_appends());

    Ok(laravel::http::Json(
        serde_json::to_value(&page).map_err(|error| laravel::Error::new(500, error))?,
    ))
}

async fn custom() -> View {
    view("sort::custom", serde_json::json!({ "raw_title": "<i>raw</i>" }))
}

async fn broken() -> View {
    view("sort::broken", ())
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
        .with_views(|views, _| {
            views.namespace("sort", concat!(env!("CARGO_MANIFEST_DIR"), "/tests/views"));
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/users", index);
                route.get("/default", with_default);
                route.get("/paged", paged);
                route.get("/custom", custom);
                route.get("/broken", broken);
            });
        })
}

async fn seed() -> laravel::Result<()> {
    let connection = laravel::db::default_connection()?;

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

    let bob = create!(User { name: "Bob" }).await?;
    let alice = create!(User { name: "Alice" }).await?;
    create!(UserDetail {
        user_id: bob.id,
        phone_number: "1"
    })
    .await?;
    create!(UserDetail {
        user_id: alice.id,
        phone_number: "2"
    })
    .await?;

    Ok(())
}

fn position(html: &str, needle: &str) -> usize {
    html.find(needle).unwrap_or_else(|| panic!("`{needle}` not in {html}"))
}

#[tokio::test]
async fn a_sorted_page_orders_the_rows_and_toggles_the_links() -> laravel::Result<()> {
    let app = configure().create();

    app.scope(async || {
        seed().await?;

        let page = app.get("/users?sort=name&direction=asc&tab=staff&page=4").await;
        page.assert_ok();
        let html = page.text();

        assert!(position(&html, "Alice") < position(&html, "Bob"), "{html}");
        // The sorted column's link points to the other direction, keeps tab and drops the page.
        assert!(
            html.contains(r#"<a href="http://localhost/users?tab=staff&amp;sort=name&amp;direction=desc">Name</a> <i class="fa fa-sort-alpha-asc"></i>"#),
            "{html}"
        );
        // A column that is not sorted shows the plain icon and the default direction.
        assert!(
            html.contains(r#"<a href="http://localhost/users?tab=staff&amp;sort=detail.phone_number&amp;direction=asc">Phone</a> <i class="fa fa-sort"></i>"#),
            "{html}"
        );

        let descending = app.get("/users?sort=name&direction=desc").await.text();
        assert!(position(&descending, "Bob") < position(&descending, "Alice"), "{descending}");

        // sortableurl() is plain text that the template engine escapes.
        assert!(
            html.contains(r#"<a id="url" href="http://localhost/users?tab=staff&amp;sort=name&amp;direction=desc">"#),
            "{html}"
        );

        Ok(())
    })
    .await
}

#[tokio::test]
async fn relation_sorting_works_through_the_request() -> laravel::Result<()> {
    let app = configure().create();

    app.scope(async || {
        seed().await?;

        let html = app.get("/users?sort=detail.phone_number&direction=desc").await.text();

        assert!(position(&html, "Alice") < position(&html, "Bob"), "{html}");
        assert!(html.contains("sort=detail.phone_number&amp;direction=asc"), "{html}");
        assert!(html.contains("fa fa-sort-numeric-desc"), "{html}");

        Ok(())
    })
    .await
}

#[tokio::test]
async fn a_bad_sort_is_a_400_not_a_crash() -> laravel::Result<()> {
    let app = configure().create();

    app.scope(async || {
        seed().await?;

        app.get("/users?sort=nope.name&direction=asc").await.assert_status(400);
        app.get("/users?sort=detail..phone_number&direction=asc")
            .await
            .assert_status(400);
        app.get("/users?sort=secret&direction=asc").await.assert_ok();

        Ok(())
    })
    .await
}

#[tokio::test]
async fn the_default_sort_shows_in_the_links_of_the_first_visit() -> laravel::Result<()> {
    let app = configure().create();

    app.scope(async || {
        seed().await?;

        let html = app.get("/default").await.text();

        assert!(position(&html, "Bob") < position(&html, "Alice"), "{html}");
        // The default is merged into the request, so the name link shows `desc` and points to `asc`.
        assert!(html.contains("fa fa-sort-alpha-desc"), "{html}");
        assert!(html.contains("sort=name&amp;direction=asc"), "{html}");

        Ok(())
    })
    .await
}

#[laravel::test(app = create)]
async fn arguments_attributes_and_html_titles(app: Application) {
    let html = app.get("/custom?tab=users&page=2").await.text();

    // Keyword arguments, a custom title (escaped), the class and rel attributes, an href with a fragment last, list
    // values as indexed keys, and null values left out. The request's own `tab` wins by default.
    assert!(html.contains(r#"class="btn""#), "{html}");
    assert!(html.contains(r#"rel="nofollow""#), "{html}");
    assert!(html.contains("Who &lt;b&gt;"), "{html}");
    assert!(
        html.contains(
            r#"href="http://localhost/people?tab=users&amp;tags%5B0%5D=a&amp;tags%5B1%5D=b&amp;sort=name&amp;direction=asc#list""#
        ),
        "{html}"
    );
    // A fixed direction.
    assert!(html.contains("Positional</a>"), "{html}");
    assert!(html.contains("sort=name&amp;direction=desc"), "{html}");
    // A safe title is written as it is.
    assert!(html.contains("<i>raw</i></a>"), "{html}");
    // sortableurl with an href that has a query string.
    assert!(
        html.contains("http://localhost/elsewhere?x=1&amp;tab=users&amp;sort=name&amp;direction=asc"),
        "{html}"
    );
}

#[laravel::test(app = create)]
async fn a_malformed_column_fails_the_render(app: Application) {
    app.get("/broken").await.assert_status(500);
}

fn create() -> Application {
    configure().create()
}

#[tokio::test]
async fn sorting_joins_paginate_and_the_page_links_keep_the_sort() -> laravel::Result<()> {
    let app = configure().create();

    app.scope(async || {
        seed().await?;

        let page = app.get("/paged?sort=detail.phone_number&direction=desc&page=1").await;
        page.assert_ok();
        let json: serde_json::Value = serde_json::from_str(&page.text()).expect("json");

        assert_eq!(json["total"], 2);
        assert_eq!(json["data"][0]["name"], "Alice");
        let next = json["next_page_url"].as_str().expect("next page").to_owned();
        assert!(next.contains("page=2"), "{next}");
        assert!(
            next.contains("sort=detail.phone_number") || next.contains("sort=detail%2Ephone_number"),
            "{next}"
        );

        let second = app
            .get("/paged?sort=detail.phone_number&direction=desc&page=2")
            .await
            .text();
        assert!(second.contains("Bob"), "{second}");

        Ok(())
    })
    .await
}
