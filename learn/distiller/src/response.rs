use std::collections::HashSet;

use serde::{Deserialize, Deserializer};

#[derive(Debug, Deserialize)]
pub struct Response {
    pub concepts: Vec<DescribedConcept>,
    exchanges: Vec<LabelledExchange>,
}

#[derive(Debug, Deserialize)]
pub struct DescribedConcept {
    pub slug: String,
    pub term: String,
    pub definition: String,
    pub example: String,
}

#[derive(Debug, Deserialize)]
struct LabelledExchange {
    id: usize,
    #[serde(deserialize_with = "required_but_nullable")]
    slug: Option<String>,
}

fn required_but_nullable<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    Option::deserialize(deserializer)
}

impl Response {
    pub fn parse(text: &str) -> Result<Self, String> {
        serde_json::from_str(without_code_fence(text)).map_err(|error| error.to_string())
    }

    pub fn slugs_by_exchange(&self, exchange_count: usize) -> Result<Vec<Option<&str>>, String> {
        self.check_concepts()?;
        let defined: HashSet<&str> = self.concepts.iter().map(|concept| concept.slug.as_str()).collect();
        let mut answers: Vec<Option<Option<&str>>> = vec![None; exchange_count];
        for LabelledExchange { id, slug } in &self.exchanges {
            let answer = answers
                .get_mut(*id)
                .ok_or_else(|| format!("exchange {id} does not exist"))?;
            if answer.is_some() {
                return Err(format!("exchange {id} is answered twice"));
            }
            if let Some(slug) = slug.as_deref().filter(|slug| !defined.contains(slug)) {
                return Err(format!("exchange {id} names the undefined concept {slug:?}"));
            }
            *answer = Some(slug.as_deref());
        }
        let slugs = answers
            .into_iter()
            .enumerate()
            .map(|(id, answer)| answer.ok_or_else(|| format!("exchange {id} is missing")))
            .collect::<Result<Vec<_>, _>>()?;
        let used: HashSet<&str> = slugs.iter().flatten().copied().collect();
        match self
            .concepts
            .iter()
            .find(|concept| !used.contains(concept.slug.as_str()))
        {
            Some(unused) => Err(format!("concept {:?} has no exchange", unused.slug)),
            None => Ok(slugs),
        }
    }

    fn check_concepts(&self) -> Result<(), String> {
        for concept in &self.concepts {
            if !is_slug(&concept.slug) {
                return Err(format!("{:?} is not a slug", concept.slug));
            }
            for (field, value) in [
                ("term", &concept.term),
                ("definition", &concept.definition),
                ("example", &concept.example),
            ] {
                if value.trim().is_empty() {
                    return Err(format!("concept {:?} has a blank {field}", concept.slug));
                }
            }
        }
        Ok(())
    }
}

fn is_slug(text: &str) -> bool {
    text.split('-').all(|part| {
        !part.is_empty()
            && part
                .chars()
                .all(|char| char.is_ascii_lowercase() || char.is_ascii_digit())
    })
}

fn without_code_fence(text: &str) -> &str {
    let text = text.trim();
    text.strip_prefix("```")
        .and_then(|rest| rest.strip_suffix("```"))
        .map(|body| body.strip_prefix("json").unwrap_or(body))
        .unwrap_or(text)
}
