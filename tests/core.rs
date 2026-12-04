//! The framework-free core: sort plans, defaults, query strings and sortable links. The expected strings are the
#![allow(clippy::field_reassign_with_default)]
//! shared test vectors of the Go port.

use laravel_column_sortable::{
    DefaultSort, Direction, Error, JoinOn, JoinType, QueryParams, RelationSpec, RequestState, SortInput, SortableLink,
    SortableOptions, SortableSpec, TitleFormat,
};

fn users() -> SortableSpec {
    SortableSpec::new("users")
        .sortable(["id", "name", "email"])
        .sortable_as(["nick_name", "posts_count"])
        .relation(
            RelationSpec::has_one("detail", "user_details", "user_id", "id").sortable(["address", "phone_number"]),
        )
        .relation(RelationSpec::belongs_to("boss", "users", "boss_id", "id").sortable(["name"]))
        .relation(
            RelationSpec::morph_one("image", "images", "imageable_id", "id", "imageable_type", "user")
                .sortable(["src"]),
        )
        .relation(RelationSpec::unsupported("posts", "has_many"))
        .hook("address")
}

fn plan(
    spec: &SortableSpec,
    sort: &str,
    direction: &str,
) -> laravel_column_sortable::Result<laravel_column_sortable::SortPlan> {
    spec.plan(&SortInput::new(sort, direction), &SortableOptions::default())
}

fn order(spec: &SortableSpec, sort: &str, direction: &str) -> Option<String> {
    plan(spec, sort, direction)
        .expect("plan")
        .order
        .map(|term| format!("{} {}", term.qualified(), term.direction))
}

#[test]
fn a_column_is_qualified_with_the_table_and_an_alias_is_not() {
    assert_eq!(order(&users(), "name", "asc").as_deref(), Some("users.name asc"));
    assert_eq!(order(&users(), "name", "DESC").as_deref(), Some("users.name desc"));
    assert_eq!(order(&users(), "nick_name", "desc").as_deref(), Some("nick_name desc"));
    assert_eq!(
        order(&users(), "posts_count", "asc").as_deref(),
        Some("posts_count asc")
    );
}

#[test]
fn an_invalid_direction_becomes_the_default_direction() {
    assert_eq!(order(&users(), "name", "sideways").as_deref(), Some("users.name asc"));

    let mut options = SortableOptions::default();
    options.default_direction = Direction::Desc;

    let plan = users().plan(&SortInput::new("name", ""), &options).expect("plan");

    assert_eq!(plan.order.map(|term| term.direction), Some(Direction::Desc));
}

#[test]
fn a_column_outside_the_allowlist_plans_nothing() {
    assert!(plan(&users(), "password", "asc").expect("plan").is_empty());
    assert!(plan(&users(), "", "asc").expect("plan").is_empty());
    assert!(
        plan(&users(), "detail.secret", "asc").expect("plan").is_empty(),
        "no join for a column that is not sorted"
    );
    assert!(
        users()
            .plan(&SortInput::default(), &SortableOptions::default())
            .expect("plan")
            .is_empty()
    );
    // Nothing is sortable until it is listed.
    assert!(
        plan(&SortableSpec::new("users"), "name", "asc")
            .expect("plan")
            .is_empty()
    );
}

#[test]
fn a_predicate_can_decide_instead_of_a_list() {
    let spec = SortableSpec::new("users").sortable_with(|column| column.starts_with("col_"));

    assert_eq!(order(&spec, "col_a", "asc").as_deref(), Some("users.col_a asc"));
    assert_eq!(order(&spec, "other", "asc"), None);
}

#[test]
fn a_has_one_relation_joins_the_related_table() {
    let plan = plan(&users(), "detail.phone_number", "desc").expect("plan");
    let join = plan.join.expect("join");

    assert_eq!(join.join_type, JoinType::Left);
    assert_eq!((join.table.as_str(), join.alias.as_deref()), ("user_details", None));
    assert_eq!(join.name(), "user_details");
    assert_eq!(
        join.on,
        [JoinOn::Columns {
            left: laravel_column_sortable::ColumnRef {
                table: "users".into(),
                column: "id".into()
            },
            right: laravel_column_sortable::ColumnRef {
                table: "user_details".into(),
                column: "user_id".into()
            },
        }]
    );
    assert_eq!(
        plan.order.map(|term| term.qualified()),
        Some("user_details.phone_number".to_owned())
    );
}

#[test]
fn a_morph_one_relation_also_matches_the_type_column() {
    let plan = plan(&users(), "image.src", "asc").expect("plan");
    let join = plan.join.expect("join");

    assert_eq!(join.on.len(), 2);
    assert_eq!(
        join.on[1],
        JoinOn::Equals {
            column: laravel_column_sortable::ColumnRef {
                table: "images".into(),
                column: "imageable_type".into()
            },
            value: "user".into(),
        }
    );
}

#[test]
fn a_self_referencing_relation_joins_an_alias_and_orders_by_it() {
    let plan = plan(&users(), "boss.name", "asc").expect("plan");
    let join = plan.join.expect("join");

    assert_eq!(
        (join.table.as_str(), join.alias.as_deref()),
        ("users", Some("sortable_users"))
    );
    assert_eq!(join.name(), "sortable_users");
    assert_eq!(
        plan.order.map(|term| term.qualified()),
        Some("sortable_users.name".to_owned())
    );
}

#[test]
fn the_join_type_follows_the_options() {
    let mut options = SortableOptions::default();
    options.join_type = JoinType::Inner;

    let plan = users()
        .plan(&SortInput::new("detail.address", "asc"), &options)
        .expect("plan");

    assert_eq!(plan.join.map(|join| join.join_type), Some(JoinType::Inner));
}

#[test]
fn relation_errors_have_the_php_codes() {
    let cases = [
        (
            "detail..phone_number",
            Error::MalformedSort("detail..phone_number".into()),
            0,
        ),
        ("a.b.c", Error::MalformedSort("a.b.c".into()), 0),
        ("nope.name", Error::UnknownRelation("nope".into()), 1),
        (".name", Error::UnknownRelation(String::new()), 1),
        ("1x.name", Error::UnknownRelation("1x".into()), 1),
        ("det ail.name", Error::UnknownRelation("det ail".into()), 1),
        (
            "posts.title",
            Error::NotJoinable {
                relation: "posts".into(),
                kind: "has_many".into(),
            },
            2,
        ),
    ];

    for (sort, expected, code) in cases {
        let error = plan(&users(), sort, "asc").expect_err(sort);

        assert_eq!(error, expected, "{sort}");
        assert_eq!(error.code(), Some(code), "{sort}");
    }
}

#[test]
fn a_custom_separator_splits_relation_and_column() {
    let mut options = SortableOptions::default();
    options.uri_relation_column_separator = "__".into();

    let plan = users()
        .plan(&SortInput::new("detail__address", "asc"), &options)
        .expect("plan");

    assert!(plan.hook.is_some() || plan.order.is_some());
    // A dot is an ordinary character now, so the column is not allowed.
    assert!(
        users()
            .plan(&SortInput::new("detail.address", "asc"), &options)
            .expect("plan")
            .is_empty()
    );
}

#[test]
fn a_hook_takes_over_and_keeps_the_join_of_a_relation_column() {
    let hooked = plan(&users(), "address", "desc").expect("plan");

    assert_eq!(hooked.hook.as_deref(), Some("address"));
    assert_eq!(hooked.direction, Direction::Desc);
    assert!(hooked.order.is_none() && hooked.join.is_none());

    let spec = users().hook("detail.address");
    let relational = plan(&spec, "detail.address", "asc").expect("plan");

    assert_eq!(relational.hook.as_deref(), Some("detail.address"));
    assert!(relational.join.is_some());
}

#[test]
fn defaults_apply_only_without_a_usable_sort_and_direction() {
    let options = SortableOptions::default();

    let mut request = RequestState::new("/users", "");
    let plan = users()
        .resolve(&mut request, Some(&DefaultSort::column("name")), &options)
        .expect("plan");
    assert_eq!(plan.order.map(|term| term.qualified()), Some("users.name".to_owned()));
    assert_eq!((request.sort(), request.direction()), (Some("name"), Some("asc")));

    let mut request = RequestState::new("/users", "sort=email&direction=");
    let plan = users()
        .resolve(&mut request, Some(&DefaultSort::new("id", Direction::Desc)), &options)
        .expect("plan");
    assert_eq!(
        plan.order
            .map(|term| format!("{} {}", term.qualified(), term.direction)),
        Some("users.id desc".to_owned())
    );

    let mut request = RequestState::new("/users", "sort=email&direction=desc");
    let plan = users()
        .resolve(&mut request, Some(&DefaultSort::column("id")), &options)
        .expect("plan");
    assert_eq!(plan.order.map(|term| term.qualified()), Some("users.email".to_owned()));
    assert_eq!(request.sort(), Some("email"));

    let mut request = RequestState::new("/users", "");
    assert!(users().resolve(&mut request, None, &options).expect("plan").is_empty());
}

#[test]
fn the_first_sortable_column_can_be_the_default() {
    let mut options = SortableOptions::default();
    options.default_first_column = true;
    options.default_direction = Direction::Desc;

    let mut request = RequestState::new("/users", "");
    let plan = users().resolve(&mut request, None, &options).expect("plan");

    assert_eq!(
        plan.order
            .map(|term| format!("{} {}", term.qualified(), term.direction)),
        Some("users.id desc".to_owned())
    );
}

#[test]
fn request_modification_can_be_turned_off() {
    let mut options = SortableOptions::default();
    options.allow_request_modification = false;

    let mut request = RequestState::new("/users", "");
    users()
        .resolve(&mut request, Some(&DefaultSort::column("name")), &options)
        .expect("plan");

    assert_eq!(request.sort(), None);
}

#[test]
fn query_strings_parse_and_build_like_php() {
    let params = QueryParams::parse("a=1&b[c]=2&b[d][]=x&b[d][]=y&e=&f=%C3%A7+z&g[]=1&g[]=2&=skipped");

    assert_eq!(params.get_str("a"), Some("1"));
    assert_eq!(params.get_str("e"), Some(""));
    assert_eq!(params.get_str("f"), Some("ç z"));
    assert_eq!(
        params.build(),
        "a=1&b%5Bc%5D=2&b%5Bd%5D%5B0%5D=x&b%5Bd%5D%5B1%5D=y&e=&f=%C3%A7+z&g%5B0%5D=1&g%5B1%5D=2"
    );

    let built = QueryParams::new()
        .with("q", "a b&c")
        .with("n", 5)
        .with("t", true)
        .with("gone", None::<String>);
    assert_eq!(built.build(), "q=a+b%26c&n=5&t=1");
    // An unclosed bracket is an ordinary key.
    assert_eq!(QueryParams::parse("a[b=1").build(), "a%5Bb=1");
    // Invalid escapes stay as they are.
    assert_eq!(QueryParams::parse("a=%zz%").get_str("a"), Some("%zz%"));
}

#[test]
fn a_query_string_cannot_make_the_parser_grow_without_limit() {
    let many: String = (0..5000).map(|index| format!("k{index}=1&")).collect();
    assert_eq!(QueryParams::parse(&many).len(), 1000);

    let deep = format!("a{}=1", "[x]".repeat(500));
    assert!(QueryParams::parse(&deep).build().len() < 10_000);
}

fn link(column: &str, query: &str) -> String {
    let mut request = RequestState::new("/users", query);

    SortableLink::new(column)
        .render(&mut request, &SortableOptions::default())
        .expect("link")
}

#[test]
fn an_unsorted_column_links_ascending_with_the_plain_icon() {
    assert_eq!(
        link("name", ""),
        r#"<a href="/users?sort=name&amp;direction=asc">Name</a> <i class="fa fa-sort"></i>"#
    );
}

#[test]
fn a_sorted_column_toggles_and_shows_its_type_icon() {
    assert_eq!(
        link("name", "sort=name&direction=asc"),
        r#"<a href="/users?sort=name&amp;direction=desc">Name</a> <i class="fa fa-sort-alpha-asc"></i>"#
    );
    assert_eq!(
        link("name", "sort=name&direction=desc"),
        r#"<a href="/users?sort=name&amp;direction=asc">Name</a> <i class="fa fa-sort-alpha-desc"></i>"#
    );
    assert_eq!(
        link("price", "sort=price&direction=asc"),
        r#"<a href="/users?sort=price&amp;direction=desc">Price</a> <i class="fa fa-sort-amount-asc"></i>"#
    );
    assert_eq!(
        link("id", "sort=id&direction=desc"),
        r#"<a href="/users?sort=id&amp;direction=asc">Id</a> <i class="fa fa-sort-numeric-desc"></i>"#
    );
    // Not in any type: the default icon set.
    assert_eq!(
        link("stock", "sort=stock&direction=asc"),
        r#"<a href="/users?sort=stock&amp;direction=desc">Stock</a> <i class="fa fa-sort-asc"></i>"#
    );
    // Direction values other than asc and desc mean "not sorted".
    assert_eq!(
        link("name", "sort=name&direction=ASC"),
        r#"<a href="/users?sort=name&amp;direction=asc">Name</a> <i class="fa fa-sort"></i>"#
    );
}

#[test]
fn the_other_parameters_persist_and_sort_direction_page_are_dropped() {
    assert_eq!(
        link(
            "name",
            "tab=users&page=3&sort=email&direction=asc&filter[role]=admin&empty=&tags[]=a"
        ),
        "<a href=\"/users?tab=users&amp;filter%5Brole%5D=admin&amp;tags%5B0%5D=a&amp;sort=name&amp;direction=asc\">Name</a> <i class=\"fa fa-sort\"></i>"
    );
}

#[test]
fn a_relation_column_uses_the_column_for_title_and_icon_and_the_parameter_for_the_url() {
    assert_eq!(
        link("detail.phone_number", "sort=detail.phone_number&direction=asc"),
        r#"<a href="/users?sort=detail.phone_number&amp;direction=desc">Phone_number</a> <i class="fa fa-sort-numeric-asc"></i>"#
    );
    assert_eq!(
        SortableLink::new("a.b.c").render(&mut RequestState::default(), &SortableOptions::default()),
        Err(Error::MalformedSort("a.b.c".into()))
    );
}

#[test]
fn a_fixed_direction_never_toggles_but_the_icon_shows_the_current_sort() {
    let mut request = RequestState::new("/users", "sort=tag&direction=asc");
    let options = SortableOptions::default();

    assert_eq!(
        SortableLink::new("tag")
            .query_param("direction", "asc")
            .render(&mut request, &options)
            .expect("link"),
        r#"<a href="/users?sort=tag&amp;direction=asc">Tag</a> <i class="fa fa-sort-asc"></i>"#
    );
    assert_eq!(
        SortableLink::new("tag")
            .query_param("direction", "desc")
            .render(&mut request, &options)
            .expect("link"),
        r#"<a href="/users?sort=tag&amp;direction=desc">Tag</a> <i class="fa fa-sort-asc"></i>"#
    );
    // Any other value is ignored and the link toggles.
    assert_eq!(
        SortableLink::new("tag")
            .query_param("direction", "up")
            .render(&mut request, &options)
            .expect("link"),
        r#"<a href="/users?sort=tag&amp;direction=desc">Tag</a> <i class="fa fa-sort-asc"></i>"#
    );
}

#[test]
fn the_current_query_string_wins_unless_override_is_on() {
    let mut request = RequestState::new("/users", "tab=users&keep=1");
    let mut options = SortableOptions::default();

    let link = || {
        SortableLink::new("name")
            .query_param("tab", "orders")
            .query_param("extra", "x")
            .query_param("keep", None::<String>)
    };

    assert_eq!(
        link().render(&mut request, &options).expect("link"),
        r#"<a href="/users?tab=users&amp;extra=x&amp;keep=1&amp;sort=name&amp;direction=asc">Name</a> <i class="fa fa-sort"></i>"#
    );

    options.override_query_string = true;

    assert_eq!(
        link().render(&mut request, &options).expect("link"),
        r#"<a href="/users?tab=orders&amp;extra=x&amp;sort=name&amp;direction=asc">Name</a> <i class="fa fa-sort"></i>"#
    );
}

#[test]
fn href_takes_the_query_string_and_keeps_the_fragment_last() {
    let mut request = RequestState::new("/users", "tab=1");
    let options = SortableOptions::default();
    let render = |href: &str, request: &mut RequestState| {
        SortableLink::new("name")
            .href(href)
            .render(request, &options)
            .expect("link")
    };

    assert!(render("/people", &mut request).contains(r#"href="/people?tab=1&amp;sort=name&amp;direction=asc""#));
    assert!(
        render("/people?x=1", &mut request).contains(r#"href="/people?x=1&amp;tab=1&amp;sort=name&amp;direction=asc""#)
    );
    assert!(
        render("/people#list", &mut request).contains(r#"href="/people?tab=1&amp;sort=name&amp;direction=asc#list""#)
    );
    assert!(render("#users", &mut request).contains(r#"href="/users?tab=1&amp;sort=name&amp;direction=asc#users""#));
    assert!(
        render("https://x.test/p", &mut request)
            .contains(r#"href="https://x.test/p?tab=1&amp;sort=name&amp;direction=asc""#)
    );
    assert!(render("page", &mut request).contains(r#"href="/page?tab=1&amp;sort=name&amp;direction=asc""#));
}

#[test]
fn a_hostile_path_stays_root_relative_and_attributes_are_escaped() {
    let mut request = RequestState::new("/javascript://x/\"><script>", "");
    let html = SortableLink::new("name")
        .attribute("rel", "no\"follow")
        .attribute("data-x", "")
        .attribute("bad name", "x")
        .attribute("onclick\"", "x")
        .render(&mut request, &SortableOptions::default())
        .expect("link");

    assert_eq!(
        html,
        concat!(
            r#"<a href="/javascript://x/&quot;&gt;&lt;script&gt;?sort=name&amp;direction=asc" rel="no&quot;follow" data-x>"#,
            r#"Name</a> <i class="fa fa-sort"></i>"#
        )
    );
}

#[test]
fn titles_are_formatted_and_escaped_unless_they_are_markup() {
    let mut request = RequestState::default();
    let mut options = SortableOptions::default();
    let render = |link: SortableLink, request: &mut RequestState, options: &SortableOptions| {
        link.render(request, options).expect("link")
    };

    assert!(
        render(SortableLink::new("name").title("user <name>"), &mut request, &options)
            .contains(">User &lt;name&gt;</a>")
    );
    assert!(render(SortableLink::new("name").html_title("<b>x</b>"), &mut request, &options).contains("><b>x</b></a>"));

    options.format_custom_titles = false;
    assert!(render(SortableLink::new("name").title("user"), &mut request, &options).contains(">user</a>"));
    assert!(render(SortableLink::new("name"), &mut request, &options).contains(">Name</a>"));

    options.formatting_function = TitleFormat::None;
    assert!(render(SortableLink::new("name"), &mut request, &options).contains(">name</a>"));

    options.formatting_function = TitleFormat::Ucwords;
    options.format_custom_titles = true;
    assert!(render(SortableLink::new("name").title("first last"), &mut request, &options).contains(">First Last</a>"));

    options.formatting_function = TitleFormat::Custom(|title| title.to_uppercase());
    assert!(render(SortableLink::new("name").title("shout"), &mut request, &options).contains(">SHOUT</a>"));
}

#[test]
fn the_title_can_be_injected_into_the_query_string() {
    let mut options = SortableOptions::default();
    options.inject_title_as = Some("t".into());
    let mut request = RequestState::new("/users", "");

    let html = SortableLink::new("name")
        .title("User name")
        .render(&mut request, &options)
        .expect("link");

    assert!(
        html.contains("href=\"/users?t=User+name&amp;sort=name&amp;direction=asc\""),
        "{html}"
    );
    assert_eq!(request.params().get_str("t"), Some("User name"));
}

#[test]
fn classes_icons_and_separators_follow_the_options() {
    let mut options = SortableOptions::default();
    options.anchor_class = Some("sortable".into());
    options.active_anchor_class = Some("active".into());
    options.direction_anchor_class_prefix = Some("sort".into());
    let mut request = RequestState::new("/users", "sort=name&direction=desc");

    let html = SortableLink::new("name")
        .attribute("class", "btn  btn-link")
        .render(&mut request, &options)
        .expect("link");
    assert_eq!(
        html,
        r#"<a class="sortable active sort-desc btn btn-link" href="/users?sort=name&amp;direction=asc">Name</a> <i class="fa fa-sort-alpha-desc"></i>"#
    );

    let other = SortableLink::new("email").render(&mut request, &options).expect("link");
    assert!(other.starts_with(r#"<a class="sortable" href="#), "{other}");

    options.clickable_icon = true;
    options.icon_text_separator = "&nbsp;".into();
    let clickable = SortableLink::new("email").render(&mut request, &options).expect("link");
    assert!(
        clickable.ends_with(r#">Email&nbsp;<i class="fa fa-sort"></i></a>"#),
        "{clickable}"
    );

    options.enable_icons = false;
    let plain = SortableLink::new("email").render(&mut request, &options).expect("link");
    assert!(plain.ends_with(">Email</a>"), "{plain}");

    let options = SortableOptions::default().font_awesome_5();
    let fa5 = SortableLink::new("name").render(&mut request, &options).expect("link");
    assert!(fa5.contains("fa fa-sort-alpha-down"), "{fa5}");
}

#[test]
fn the_sort_url_is_the_href_without_the_anchor() {
    let request = RequestState::new("/users", "tab=1&page=2").with_base_url("https://example.com/");
    let options = SortableOptions::default();

    assert_eq!(
        SortableLink::new("name").url(&request, &options).expect("url"),
        "https://example.com/users?tab=1&sort=name&direction=asc"
    );
    assert_eq!(
        SortableLink::new("name")
            .query_param("direction", "desc")
            .href("/people#x")
            .url(&request, &options)
            .expect("url"),
        "https://example.com/people?tab=1&sort=name&direction=desc#x"
    );
}

#[test]
fn the_unsorted_direction_follows_default_direction_unsorted() {
    let mut options = SortableOptions::default();
    options.default_direction_unsorted = Direction::Desc;
    let mut request = RequestState::new("/users", "");

    let html = SortableLink::new("created_at")
        .render(&mut request, &options)
        .expect("link");

    assert!(html.contains("direction=desc"), "{html}");
}
