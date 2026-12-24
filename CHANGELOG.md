# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project follows
[Semantic Versioning](https://semver.org/) (0.x releases may change the API between minor versions).

## [0.1.4] - 2026-12-25

### Changed

- Accept Laravel Rust 0.5 as well as 0.1 to 0.4 (`laravel-rust = ">=0.1, <0.6"`). No code changes; the package builds
  and its tests pass on 0.5.

## [0.1.3] - 2026-12-18

### Changed

- The `laravel` feature now accepts Laravel Rust 0.4 as well as 0.1 to 0.3 (`laravel-rust = ">=0.1, <0.5"`). No
  code changes; the package builds and its tests pass on 0.4.

## [0.1.2] - 2026-12-09

### Changed

- The `laravel` feature now accepts Laravel Rust 0.3 as well as 0.1 and 0.2 (`laravel-rust = ">=0.1, <0.4"`). No
  code changes; the package builds and its tests pass on 0.3.

## [0.1.1] - 2026-12-05

### Changed

- The `laravel` feature now accepts Laravel Rust 0.2 as well as 0.1 (`laravel-rust = ">=0.1, <0.3"`). No code
  changes; the package builds and its tests pass on both lines.

## [0.1.0] - 2026-12-04

### Added

- Framework-free core: `SortableSpec` (the `$sortable`, `$sortableAs`, `$sortableRelations` and `{column}Sortable`
  hooks of the PHP package as data), `RelationSpec` for has-one, belongs-to and morph-one relations, `SortPlan`
  (join, `order by`, hook), `DefaultSort`, `RequestState`, `SortableLink` (anchor markup and `url()`), `QueryParams`
  (PHP-style query strings), `SortableOptions` with every key of `config/columnsortable.php`, and the error codes 0, 1
  and 2 of `ColumnSortableException`.
- Laravel Rust integration (`laravel` feature): the `columnsortable` config section (`COLUMNSORTABLE_*` variables),
  `ColumnSortableServiceProvider`, the `Sortable` model trait and `SortableQuery` (`.sortable(&request)`,
  `.sortable_default(..)`), `SortHook`, relation helpers from model types, `SortableRequest`
  (`sort_state()`, `query_appends()` for the paginator).
- `minijinja` feature: the `sortablelink()` and `sortableurl()` view functions and the `web` middleware that feeds them
  the current request.
- Database backend features `sqlite` (default), `postgres` and `mysql`.
- NOTICE with the `kyslik/column-sortable` copyright and license text.
