//! Tags: the words or phrases that group bookmarks. One tag is one spelling
//! compared without case; a list of tags is trimmed and holds each tag once, in
//! the spelling it met first. Every list of tags goes through these rules, so a
//! store, a filter and a screen cannot disagree on what counts as one tag.

/// Whether `a` and `b` are one tag, spelled in either case.
pub fn same(a: &str, b: &str) -> bool {
    a.chars()
        .flat_map(char::to_lowercase)
        .eq(b.chars().flat_map(char::to_lowercase))
}

/// `tags` trimmed, the empty ones dropped and each kept once.
pub fn clean(tags: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(tags.len());
    for tag in tags {
        let tag = tag.trim();
        if !tag.is_empty() && !out.iter().any(|t| same(t, tag)) {
            out.push(tag.to_string());
        }
    }
    out
}

/// Tags typed as one comma-separated line.
pub fn split(text: &str) -> Vec<String> {
    clean(text.split(',').map(str::to_string).collect())
}

/// `tags` then those of `more` not among them.
pub fn merged(tags: &[String], more: &[String]) -> Vec<String> {
    clean([tags, more].concat())
}

/// `tags` without `tag`.
pub fn without(tags: &[String], tag: &str) -> Vec<String> {
    tags.iter().filter(|t| !same(t, tag)).cloned().collect()
}

/// `tags` with `from` spelled `to`, kept once where `to` is there already.
pub fn renamed(tags: &[String], from: &str, to: &str) -> Vec<String> {
    let respelled = tags.iter().map(|t| match same(t, from) {
        true => to.to_string(),
        false => t.clone(),
    });
    clean(respelled.collect())
}

/// Every tag in `lists` with how many lists hold it, the most held first, then
/// by name.
pub fn counts<'a>(lists: impl IntoIterator<Item = &'a Vec<String>>) -> Vec<(&'a str, usize)> {
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for tag in lists.into_iter().flatten() {
        match counts.iter_mut().find(|(t, _)| same(t, tag)) {
            Some((_, n)) => *n += 1,
            None => counts.push((tag, 1)),
        }
    }
    counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    counts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(list: &[&str]) -> Vec<String> {
        list.iter().map(|t| t.to_string()).collect()
    }

    #[test]
    fn tags_split_on_commas() {
        assert_eq!(split(" arcade, ,co-op ,arcade"), ["arcade", "co-op"]);
        assert_eq!(split("News, news"), ["News"]);
        assert!(split("  ").is_empty());
    }

    #[test]
    fn a_merge_keeps_the_first_spelling() {
        let rpg = tags(&["rpg", "co-op"]);
        assert_eq!(
            merged(&rpg, &tags(&["Co-op", "jrpg"])),
            ["rpg", "co-op", "jrpg"]
        );
    }

    #[test]
    fn a_renamed_tag_merges_into_its_new_spelling() {
        let rpg = tags(&["rpg", "jrpg", "co-op"]);
        assert_eq!(renamed(&rpg, "RPG", "Role"), ["Role", "jrpg", "co-op"]);
        assert_eq!(renamed(&rpg, "rpg", "co-op"), ["co-op", "jrpg"]);
        assert_eq!(without(&rpg, "JRPG"), ["rpg", "co-op"]);
    }

    #[test]
    fn tags_count_the_most_held_first() {
        let lists = [tags(&["rpg", "News"]), tags(&["news"]), tags(&["arcade"])];
        assert_eq!(counts(&lists), [("News", 2), ("arcade", 1), ("rpg", 1)]);
    }
}
