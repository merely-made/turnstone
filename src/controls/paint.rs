use super::{Division, Style};
use cambium::{AnyView, GenetCtx, GenetElement, el};
type Paint<S, A> = Box<dyn AnyView<S, A, GenetCtx, GenetElement>>;
pub(crate) fn region<S: 'static, A: 'static>(
    style: &Style,
    division: Division,
    n: usize,
    w: f32,
    h: f32,
    hot: Option<usize>,
) -> Vec<Paint<S, A>> {
    let mut lines = vec![];
    for y in 0..h as usize {
        let mut start = 0;
        let mut previous = None;
        for x in 0..=w as usize {
            let member = division.member(style, n, (x as f32 + 0.5, y as f32 + 0.5), (w, h));
            if member != previous {
                if let Some(i) = previous {
                    let color = match (style.accent, i % 2 == 0) {
                        _ if hot == Some(i) => "rgba(74,151,235,.68)",
                        (true, true) => "rgba(65,147,233,.48)",
                        (true, false) => "rgba(65,147,233,.34)",
                        (false, true) => "rgba(128,145,160,.28)",
                        (false, false) => "rgba(128,145,160,.16)",
                    };
                    let line=el::<_,S,A>("span",())
                        .attr("aria-hidden","true")
                        .attr("style",format!("position:absolute;pointer-events:none;left:{start}px;top:{y}px;width:{}px;height:1px;background-color:{color}",x-start));
                    lines.push(Box::new(line) as Paint<S, A>);
                }
                previous = member;
                start = x;
            }
        }
    }
    lines
}
