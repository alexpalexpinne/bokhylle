use std::collections::HashMap;

use roxmltree::Document;

#[derive(Default)]
struct Collection {
    title: Option<String>,
    series: bool,
    ambiguous: bool,
    position: Option<String>,
}

/// Pair EPUB 3 refinements by local ID, independently of XML order. A set or
/// an untyped collection might be a reading list. Neither implies a series.
pub(super) fn read(opf: &Document<'_>) -> (Option<String>, Option<String>) {
    let mut groups = HashMap::<&str, Collection>::new();
    let mut order = Vec::new();
    let mut calibre = (None, None);

    for node in opf.descendants().filter(|n| {
        n.has_tag_name("meta") && n.parent().is_some_and(|p| p.has_tag_name("metadata"))
    }) {
        if let Some(content) = node
            .attribute("content")
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            match node.attribute("name") {
                Some("calibre:series") => calibre.0 = Some(content.to_owned()),
                Some("calibre:series_index") => calibre.1 = Some(content.to_owned()),
                _ => {}
            }
        }
        let Some(value) = super::text_of(&node) else {
            continue;
        };
        let property = node.attribute("property");
        if property == Some("belongs-to-collection") {
            if let Some(id) = node.attribute("id").filter(|s| !s.is_empty()) {
                let group = groups.entry(id).or_default();
                if group.title.replace(value).is_some() {
                    group.ambiguous = true;
                }
                order.push(id);
            }
        } else if let Some(id) = node.attribute("refines").and_then(|s| s.strip_prefix('#')) {
            match property {
                Some("collection-type") => {
                    let group = groups.entry(id).or_default();
                    if value.eq_ignore_ascii_case("series") {
                        group.series = true;
                    } else {
                        group.ambiguous = true;
                    }
                }
                Some("group-position") => {
                    groups.entry(id).or_default().position.get_or_insert(value);
                }
                _ => {}
            }
        }
    }

    // Preserve package order for a work in more than one explicit series.
    for id in order {
        if let Some(group) = groups.remove(id)
            && group.series
            && !group.ambiguous
        {
            return (group.title, group.position);
        }
    }
    if calibre.0.is_some() {
        calibre
    } else {
        (None, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(xml: &str, title: Option<&str>, number: Option<&str>) {
        let package = format!("<package><metadata>{xml}</metadata></package>");
        let result = read(&Document::parse(&package).unwrap());
        assert_eq!((result.0.as_deref(), result.1.as_deref()), (title, number));
    }

    #[test]
    fn associates_each_position_with_its_own_explicit_collection() {
        check(
            r##"
            <meta property="group-position" refines="#arc">1.5</meta>
            <meta name="calibre:series_index" content="9"/>
            <meta name="calibre:series" content="Another book"/>
            <meta property="collection-type" refines="#list">set</meta>
            <meta property="belongs-to-collection" id="arc">Lake Stories</meta>
            <meta property="belongs-to-collection" id="list">Favourite books</meta>
            <meta property="collection-type" refines="#arc">series</meta>
            <meta property="group-position" refines="#list">77</meta>
        "##,
            Some("Lake Stories"),
            Some("1.5"),
        );
    }

    #[test]
    fn first_explicit_series_wins_even_without_a_position() {
        check(
            r##"
            <meta property="belongs-to-collection" id="a">The First</meta>
            <meta property="belongs-to-collection" id="b">The Second</meta>
            <meta property="collection-type" refines="#b">series</meta>
            <meta property="group-position" refines="#b">12</meta>
            <meta property="collection-type" refines="#a">series</meta>
            <meta name="calibre:series_index" content="2"/>
        "##,
            Some("The First"),
            None,
        );
    }

    #[test]
    fn lists_and_untyped_or_conflicting_entries_do_not_create_a_series() {
        check(
            r##"
            <meta property="belongs-to-collection">Untyped</meta>
            <meta property="group-position">2</meta>
            <meta property="belongs-to-collection" id="a">Winners</meta>
            <meta property="collection-type" refines="#a">set</meta>
            <meta property="group-position" refines="#a">8</meta>
            <meta property="belongs-to-collection" id="b">Uncertain</meta>
            <meta property="collection-type" refines="#b">set</meta>
            <meta property="collection-type" refines="#b">series</meta>
            <meta name="calibre:series_index" content="6"/>
        "##,
            None,
            None,
        );
    }

    #[test]
    fn legacy_calibre_uses_only_its_own_index() {
        check(
            r##"
            <meta name="calibre:series_index" content=" 0.75 "/>
            <meta name="calibre:series" content="  Strange Roads "/>
            <meta property="belongs-to-collection" id="a">A list</meta>
            <meta property="collection-type" refines="#a">set</meta>
            <meta property="group-position" refines="#a">3</meta>
        "##,
            Some("Strange Roads"),
            Some("0.75"),
        );
    }
}
