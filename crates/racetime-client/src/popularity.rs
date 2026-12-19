//! How often each category has been raced. The API does not say, but the home
//! page does, for the 100 most popular ones.

use std::collections::HashMap;

/// Race counts by category slug. Anything unexpected is left out.
pub fn parse_popularity(home_page: &str) -> HashMap<String, u32> {
    home_page
        .split("data-slug=\"")
        .skip(1)
        .filter_map(|category| {
            let (slug, rest) = category.split_once('"')?;
            let (_, count) = rest.split_once("Raced ")?;
            let count = count.split_whitespace().next()?;
            Some((slug.to_owned(), count.replace(',', "").parse().ok()?))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_race_counts() {
        let counts = parse_popularity(include_str!("../../../fixtures/home.html"));
        assert_eq!(counts.len(), 2, "never raced categories have no count");
        assert_eq!(counts["sm64"], 24_268);
        assert_eq!(counts["ootr"], 1);
    }

    #[test]
    fn survives_other_pages() {
        assert!(parse_popularity("").is_empty());
        assert!(parse_popularity("<li data-slug=\"x\">Raced many times").is_empty());
    }
}
