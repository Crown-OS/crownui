//! Exercise variable row heights and multiline input in the same window.
use crownui::{kit::window_controls, prelude::*};

fn main() -> Result<(), crownui::RunError> {
    crownui::run(
        component(|cx| {
            let draft = cx.signal(String::new());
            let entries = cx.signal(
                (0..100usize)
                    .map(|i| {
                        (
                            i,
                            format!("Note {}\n{}", i + 1, "Line of text. ".repeat(i % 12 + 1)),
                        )
                    })
                    .collect::<Vec<_>>(),
            );
            let save = move |cx: &mut Cx| {
                let body = draft.get(cx);
                if !body.trim().is_empty() {
                    entries.update(cx, |rows| rows.insert(0, (rows.len(), body)));
                    draft.set(cx, String::new());
                }
            };
            vstack((
                hstack((text("Notes").font_semibold().flex_1(), window_controls())).items_center(),
                text_area(draft, "Write a note")
                    .w_full()
                    .on_submit(move |cx, _| save(cx)),
                button("Add note").on_click(move |cx, _| save(cx)),
                variable_list(
                    entries,
                    |row: &(usize, String)| row.0,
                    60.0,
                    |_, row| text(bind(move |rt| row.with(rt, |item| item.1.clone()))).p(10.0),
                )
                .flex_1(),
            ))
            .p(20.0)
            .gap(12.0)
            .bg(rgb(0xf7f7fa))
        }),
        AppConfig::new("Notes").size(540, 640),
    )
}
