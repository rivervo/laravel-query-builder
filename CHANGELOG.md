# Changelog

All notable changes to this package are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## Unreleased

## 0.7.0 — 2026-12-30

- Requires laravel-rust 0.7 (no code changes). Applications on laravel-rust 0.5 stay on the previous release. This release covers both laravel-rust 0.6 and 0.7.
- With `convert_relation_names_to_snake_case_plural`, the related key of sparse fieldsets uses laravel-rust 0.6's new English plural rules, which follow PHP Laravel's `Str::plural` more closely (for example `medium` -> `media`, `feedback` -> `feedback`).
- Cargo.lock updated to the latest compatible dependencies.

## 0.6.0 — 2026-12-24

- Requires laravel-rust 0.5 (no code changes). Applications on laravel-rust 0.4 stay on the previous release.

## 0.5.0 — 2026-12-17

- Requires laravel-rust 0.4 (no code changes). Applications on laravel-rust 0.3 stay on the previous release. Thanks @MElkmeshi, #1.
- Cargo.lock updated to the latest compatible dependencies.

## 0.4.0 — 2026-12-09

- Requires laravel-rust 0.3 (unified database API without sqlx; CSRF token mismatches answer `403`). Applications on laravel-rust 0.2 stay on the previous release.

## 0.3.0 — 2026-12-04

- Requires laravel-rust 0.2. Its `laravel::db::migrations!` macro is now declared at module level (`laravel::db::migrations!(fn migrations = "...");`), so applications on laravel-rust 0.1 stay on the previous release.

## 0.2.1 — 2026-12-02

- Fixed: `QueryBuilder::for_query`, `QueryBuilder::for_table` and `QueryBuilderRequest::from_request` ignored the query string, so on a real `GET /posts?filter[name]=x&sort=-id` nothing was filtered, sorted or included, and parameters that aren't allowed weren't rejected with a `400`. They now read the query string with the body input on top, as PHP's `$request->input()` does.

## 0.2.0 — 2026-12-02

- `AllowedFilter::belongs_to`, `AllowedFilter::trashed`, and filter groups (`group_or`, `group_and`).
- The fields of included relations (`fields[related_models]=...`), with the `convert_relation_names_to_snake_case_plural` and `convert_relation_table_name_strategy` settings and `AllowedInclude::table`.

## 0.1.0 — 2026-12-02

First release.
