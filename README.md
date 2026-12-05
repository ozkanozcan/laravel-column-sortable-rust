# laravel-column-sortable

> Part of **OzSuite**, open-source packages for Laravel Rust by Özkan Özcan. A community package, not an official Laravel package. See [all OzSuite packages](https://github.com/ozkanozcan/laravel-rust-packages).

Laravel Rust counterpart of [kyslik/column-sortable](https://github.com/Kyslik/column-sortable) (created by Martin
Kiesel, MIT licensed): sort model queries by a request's `sort` and `direction` with an allowlist of columns, sort by
`hasOne`, `belongsTo` and `morphOne` relation columns, set default sorts, and render sortable table header links with
icons that keep the rest of the query string. The core works without the framework.

> **Beta notice.** Laravel Rust (`laravel-rust` 0.1.x and 0.2.x) is in beta and its API may change before 1.0. All framework
> code in this crate lives in the `integration` module behind the `laravel` feature, so a framework change only
> touches that layer. The core does not depend on the framework.

## Installation

```shell
cargo add laravel-column-sortable
```

Use only the core, without Laravel Rust:

```shell
cargo add laravel-column-sortable --no-default-features
```

Register the provider in `src/app.rs` (Laravel Rust has no package auto-discovery):

```rust
Application::configure().with_providers(|providers| {
    providers.add(laravel_column_sortable::ColumnSortableServiceProvider);
})
```

It registers the `columnsortable` config section, the `sortablelink()` / `sortableurl()` view functions and a small
`web` middleware that gives them the current request. The query scope works without the provider, with defaults.

## Make a model sortable

The PHP trait `Sortable` with `$sortable`, `$sortableAs` and `$sortableRelations` becomes one trait with one spec:

```rust
use laravel_column_sortable::integration::relations;
use laravel_column_sortable::{Sortable, SortableSpec};

#[model]
pub struct User { pub id: i64, pub name: String, pub email: String, pub password: String }

#[model]
pub struct UserDetail { pub id: i64, pub user_id: i64, pub address: String, pub phone_number: String }

impl Sortable for User {
    fn sortable() -> SortableSpec {
        SortableSpec::new("users")
            // $sortable: requests may sort by these columns only.
            .sortable(["id", "name", "email"])
            // $sortableAs: aliases (`select name as nick_name`, `with_count`), ordered as they are.
            .sortable_as(["posts_count"])
            // $sortableRelations: the relations `?sort=detail.phone_number` may join.
            .relation(relations::has_one::<User, UserDetail>("detail", "user_id").sortable(["address", "phone_number"]))
    }
}
```

`impl Sortable for User {}` alone makes every column of the model sortable. The PHP package asks the schema in that
case (an extra query); this crate asks the model, so there is no database hit.

Laravel Rust's relation fields do not expose their keys, so relations are declared in the spec. The
`relations::has_one`, `belongs_to` and `morph_one` helpers read tables and keys from the model types; the plain
constructors (`RelationSpec::has_one("detail", "user_details", "user_id", "id")`) take strings. A relation that cannot
be joined (`has_many`, `morph_many`, `morph_to`) is declared with `RelationSpec::unsupported("posts", "has_many")`, so
sorting by it is code 2 instead of code 1.

## Sort in a handler

```rust
use laravel_column_sortable::{DefaultSort, Direction, SortableQuery, SortableRequest};

async fn index(request: Request) -> laravel::Result<View> {
    let users = User::query()
        .sortable_default(&request, DefaultSort::new("name", Direction::Asc)) // or .sortable(&request)
        .map_err(|error| laravel::Error::new(400, error))?
        .paginate(10)
        .await?
        .appends(request.query_appends()); // withQueryString(): page links keep sort and filters

    Ok(view("users.index", json!({ "users": users })))
}
```

`sortable()` orders by `?sort=name&direction=desc`. A column outside the allowlist is ignored. A direction that is not
`asc` or `desc` becomes `default_direction`. The default sort applies only when the request has no usable `sort` and
`direction`, and (with `allow_request_modification`) is merged into the request so the links of the same page show the
column as sorted.

Errors come from user input, so catch them. `Error::code()` gives the PHP exception codes: `0` malformed parameter
(`sort=detail..phone_number`), `1` relation not declared (`sort=nope.name`), `2` relation that cannot be joined.

### Relation sorting

`?sort=detail.phone_number` adds `left join user_details on users.id = user_details.user_id` (`inner` with
`COLUMNSORTABLE_JOIN_TYPE=inner`) and orders by `user_details.phone_number`. A relation to the model's own table joins an
alias, `sortable_<table>`, so filters on the listed table still apply. A morph-one join also matches the type column.
The relation name comes from the request, so only declared relations are accepted: nothing is guessed or called.
A related column that is not in the relation's `.sortable([..])` list is ignored, and then no join is added.

### Hooks

The PHP `{column}Sortable` method becomes a `SortHook`: custom joins and ordering for one sort parameter. It takes
precedence over the plain column and an alias.

```rust
use laravel_column_sortable::integration::order;
use laravel_column_sortable::SortHook;

fn sortable_hooks() -> Vec<SortHook<Self>> {
    vec![SortHook::new("address", |query, direction| {
        query
            .left_join("user_details", col("users.id").eq(col("user_details.user_id")))
            .order_by(order("user_details.address", direction))
    })]
}
```

Hooks live on the model that is queried. Name a relation column with its full parameter (`"detail.address"`).

## Links in templates

With the `minijinja` feature (on by default) the provider adds two functions to the framework's MiniJinja views, the
counterparts of `@sortablelink` and `@sortableurl`:

```html
<th>{{ sortablelink("name") }}</th>
<th>{{ sortablelink("name", "Username", {"filter": "active"}, {"rel": "nofollow", "class": "btn"}) }}</th>
<th>{{ sortablelink("detail.phone_number", title="Phone", attributes={"href": "/people#list"}) }}</th>
<option value="{{ sortableurl('name', {'direction': 'desc'}) }}">Name Z-A</option>
```

Arguments are `column`, `title`, `query` (default query parameters) and `attributes`; pass them by name too. The link:

- toggles `asc` and `desc` on every click; `{"direction": "asc"}` in the query fixes it (the icon still shows the
  current sort);
- keeps the current query string without `sort`, `direction` and `page`; the current value wins over the link's own
  unless `COLUMNSORTABLE_OVERRIDE_QUERY_STRING=true`, which also lets `none` drop a key;
- uses `href` from the attributes as the target, appends the query string with `?` or `&` and keeps a `#fragment` last;
- formats the title (`ucfirst`), escapes it, and writes a title that is safe markup (`|safe`) as it is;
- adds the icon: `fa fa-sort` when unsorted, `fa fa-sort-alpha-asc` and so on for a sorted column by type (`alpha`,
  `amount`, `numeric`), before or inside the anchor (`clickable_icon`).

The markup and the config keys match the PHP package. Differences: the `href` and attribute values are HTML-escaped, so
`&` in the URL is `&amp;`, and attribute names with unusual characters are dropped. Links are absolute with `APP_URL`
(or the request origin), like Laravel's `url()`. In plain Rust:

```rust
let mut request = RequestState::new("/users", "sort=name&direction=asc&tab=staff");
let html = SortableLink::new("name").title("User name").render(&mut request, &SortableOptions::default())?;
// <a href="/users?tab=staff&amp;sort=name&amp;direction=desc">User name</a> <i class="fa fa-sort-alpha-asc"></i>
```

## Configuration

Every key of `config/columnsortable.php` is an environment variable; override single fields in `with_config` with
`config.section_mut::<ColumnSortableConfig>()`.

| Variable | Default | Meaning |
| --- | --- | --- |
| `COLUMNSORTABLE_ALPHA_ROWS` / `_CLASS` | `description,email,name,slug` / `fa fa-sort-alpha` | Column type `alpha` |
| `COLUMNSORTABLE_AMOUNT_ROWS` / `_CLASS` | `amount,price` / `fa fa-sort-amount` | Column type `amount` |
| `COLUMNSORTABLE_NUMERIC_ROWS` / `_CLASS` | `created_at,updated_at,level,id,phone_number` / `fa fa-sort-numeric` | Column type `numeric` |
| `COLUMNSORTABLE_ENABLE_ICONS` | `true` | Render icons |
| `COLUMNSORTABLE_DEFAULT_ICON_SET` | `fa fa-sort` | Sorted column of no type |
| `COLUMNSORTABLE_SORTABLE_ICON` | `fa fa-sort` | Column that is not sorted |
| `COLUMNSORTABLE_CLICKABLE_ICON` | `false` | Icon inside the anchor |
| `COLUMNSORTABLE_ICON_TEXT_SEPARATOR` | space | Between link and icon |
| `COLUMNSORTABLE_ASC_SUFFIX` / `_DESC_SUFFIX` | `-asc` / `-desc` | Font Awesome 5: `-up` / `-down` |
| `COLUMNSORTABLE_ANCHOR_CLASS` | unset | Class of every anchor |
| `COLUMNSORTABLE_ACTIVE_ANCHOR_CLASS` | unset | Class of the sorted column's anchor |
| `COLUMNSORTABLE_DIRECTION_ANCHOR_CLASS_PREFIX` | unset | Prefix of a direction class (`sort` gives `sort-asc`) |
| `COLUMNSORTABLE_URI_RELATION_COLUMN_SEPARATOR` | `.` | `relation.column` separator |
| `COLUMNSORTABLE_FORMATTING_FUNCTION` | `ucfirst` | `ucfirst`, `lcfirst`, `ucwords`, `strtolower`, `strtoupper`, `none` |
| `COLUMNSORTABLE_FORMAT_CUSTOM_TITLES` | `true` | Format custom titles too |
| `COLUMNSORTABLE_INJECT_TITLE_AS` | unset | Add the title to the query string under this key |
| `COLUMNSORTABLE_ALLOW_REQUEST_MODIFICATION` | `true` | Default sort visible to the links |
| `COLUMNSORTABLE_DEFAULT_DIRECTION` | `asc` | Default sort and invalid directions |
| `COLUMNSORTABLE_DEFAULT_DIRECTION_UNSORTED` | `asc` | First click on a column |
| `COLUMNSORTABLE_DEFAULT_FIRST_COLUMN` | `false` | Sort by the first sortable column by default |
| `COLUMNSORTABLE_JOIN_TYPE` | `left` | `left` or `inner` |
| `COLUMNSORTABLE_OVERRIDE_QUERY_STRING` | `false` | The link's parameters win over the current query string |

More column types are added in code with `ColumnSortableConfig::extra_columns`.

## Coverage of kyslik/column-sortable

| PHP feature | Status |
| --- | --- |
| `Sortable` trait, `sortable()` scope, `?sort` and `?direction` | Done: `Sortable` and `SortableQuery` |
| `$sortable` allowlist (schema look-up when unset) | Done: spec list or predicate; the model's columns when unset |
| `$sortableAs` aliases, `withCount()` columns | Done: `sortable_as` |
| hasOne, belongsTo, morphOne relation sorting, `join_type`, self-join alias | Done, relations declared in the spec |
| `$sortableRelations` and relation detection by reflection | Done as the spec's relation list; reflection is not applicable in Rust |
| hasMany, morphMany, morphTo rejected | Done (code 2) |
| `ColumnSortableException` codes 0, 1, 2 | Done: `Error::code()` |
| `{column}Sortable` hook | Done for the queried model (`SortHook`); hooks of the related model are not applicable |
| Default sort (string, list, map), `default_direction`, `default_first_column`, `allow_request_modification` | Done |
| `@sortablelink`: title, query, attributes, `href`, classes, icons, fixed direction, formatting, `inject_title_as`, `override_query_string` | Done: `sortablelink()` and `SortableLink` |
| `@sortableurl` and `SortableLink::url` | Done |
| Config file (21 keys) | Done as `COLUMNSORTABLE_*` variables, 3 column types in the environment, more in code |
| `formatting_function` as any PHP function | Partly: six named formats or any `fn(&str) -> String` |
| `request()->allFilled()` macro | Not applicable: `QueryParams::filled` |
| Package auto-discovery, `vendor:publish` | Not applicable: register the provider, configure with the environment |
| Blade directives, directive argument parsing | Not applicable: MiniJinja functions |
| `withQueryString()` on the paginator | Done: `request.query_appends()` |
| Hooks and relations discovered from model methods | Not done: declared in the spec (framework limit) |

Estimated coverage: about 85% of the package, including its Laravel integration.

## Feature flags

| Feature | Default | Meaning |
| --- | --- | --- |
| `laravel` | yes | The integration module (needs a database backend feature) |
| `sqlite` | yes | SQLite backend of `laravel-rust` |
| `postgres`, `mysql` | no | Other backends: `default-features = false, features = ["laravel", "postgres"]` |
| `minijinja` | yes | The `sortablelink()` and `sortableurl()` view functions and their `web` middleware |

## Testing

```shell
cargo test                       # core, integration (in-memory SQLite) and the view tests
cargo test --no-default-features # the framework-free core
```

## OzSuite packages

OzSuite is a family of open-source packages for Laravel Rust, maintained by Özkan Özcan. The full, up-to-date list lives at [ozkanozcan/laravel-rust-packages](https://github.com/ozkanozcan/laravel-rust-packages).

## Support and custom work

This package is built and maintained by [Özkan Özcan](https://ozkanozcan.com). See it running in the
[live demo](https://rustdemo.ozkanozcan.com).

Need a fix sooner, a custom feature, a port of another Laravel package, or a project moved to Laravel Rust?
[Hire me](https://ozkanozcan.com/laravel-rust/?utm_source=github&utm_medium=readme&utm_campaign=laravel-column-sortable-rust): I reply within one working day.

## License

MIT. See [LICENSE](LICENSE). The package mirrors `kyslik/column-sortable` (MIT, Copyright (c) 2017 Martin Kiesel); its
notice is in [NOTICE](NOTICE).
