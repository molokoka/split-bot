use learn_core::contracts::DistilledDay;
use learn_core::slug::is_slug;

use crate::{GraphError, GraphResult};

pub fn read_distilled_day(text: &str) -> GraphResult<DistilledDay> {
    let day: DistilledDay = serde_json::from_str(text)?;
    match day.concepts.iter().find(|it| !is_slug(&it.slug)) {
        Some(concept) => Err(GraphError::InvalidSlug(concept.slug.clone())),
        None => Ok(day),
    }
}
