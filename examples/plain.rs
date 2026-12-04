//! Resolve a request into a sort plan and render sortable links. No framework needed.
//!
//! ```shell
//! cargo run --example plain
//! ```

use laravel_column_sortable::{
    DefaultSort, Direction, RelationSpec, RequestState, SortableLink, SortableOptions, SortableSpec,
};

fn main() -> laravel_column_sortable::Result<()> {
    let options = SortableOptions::default();

    // The users table: three sortable columns, one alias (a `with_count` column) and a has-one relation.
    let users = SortableSpec::new("users")
        .sortable(["id", "name", "created_at"])
        .sortable_as(["posts_count"])
        .relation(RelationSpec::has_one("detail", "user_details", "user_id", "id").sortable(["phone_number"]));

    let mut request = RequestState::new("/users", "sort=detail.phone_number&direction=desc&tab=staff&page=3");
    let plan = users.resolve(&mut request, None, &options)?;

    if let Some(join) = &plan.join {
        println!("join {} on {:?}", join.name(), join.on);
    }
    if let Some(order) = &plan.order {
        println!("order by {} {}", order.qualified(), order.direction);
    }

    // The links keep the other query parameters, drop the page and toggle the direction.
    println!(
        "{}",
        SortableLink::new("detail.phone_number")
            .title("Phone")
            .render(&mut request, &options)?
    );
    println!("{}", SortableLink::new("name").render(&mut request, &options)?);

    // A default sort for the first visit.
    let mut first_visit = RequestState::new("/users", "");
    let plan = users.resolve(
        &mut first_visit,
        Some(&DefaultSort::new("name", Direction::Desc)),
        &options,
    )?;
    println!("default: {:?}", plan.order.map(|order| order.qualified()));

    Ok(())
}
