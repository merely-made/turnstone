use cambium::{AnyView, GenetCtx, GenetElement, TextInput, el, lens, text_field_typed};

type Row<S, A> = Box<dyn AnyView<S, A, GenetCtx, GenetElement>>;

fn matches<'a>(filter: &str, lines: &'a [String]) -> impl Iterator<Item = &'a str> {
    let query = filter.trim().to_lowercase();
    lines
        .iter()
        .map(String::as_str)
        .filter(move |line| query.is_empty() || line.to_lowercase().contains(&query))
}

pub(crate) fn view<S: 'static>(
    label: &'static str,
    filter: &TextInput,
    lines: &[String],
    get: fn(&mut S) -> &mut TextInput,
) -> Row<S, ()> {
    let mut rows: Vec<Row<S, ()>> = matches(filter.text(), lines)
        .map(|line| {
            Box::new(el("div", line.to_owned()).attr("class", "status-line")) as Row<S, ()>
        })
        .collect();
    if rows.is_empty() {
        rows.push(Box::new(
            el(
                "div",
                if lines.is_empty() {
                    "Nothing to report"
                } else {
                    "Nothing matches this filter"
                },
            )
            .attr("role", "status"),
        ));
    }
    let field = lens(
        move |input: &mut TextInput| text_field_typed(input).attr("aria-label", label),
        get,
    );
    Box::new(el(
        "section",
        (
            el("div", label).attr("class", "pane-prompt"),
            el("div", field).attr("class", "pane-input"),
            rows,
        ),
    ))
}

#[test]
fn filtering_is_local_and_uses_current_status() {
    let rows = vec!["Flora: idle".into(), "Loading".into()];
    assert_eq!(
        matches(" flora ", &rows).collect::<Vec<_>>(),
        ["Flora: idle"]
    );
    assert_eq!(matches("", &rows).count(), 2);
    assert_eq!(matches("founder", &rows).count(), 0);
}
