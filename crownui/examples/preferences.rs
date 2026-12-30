use crownui::{
    kit::{self, ButtonOptions, TextInputOptions, ToggleOptions},
    prelude::*,
};

pub fn config() -> AppConfig {
    AppConfig::new("Preferences")
        .size(640, 520)
        .font(kit::inter_font().to_vec(), Some(kit::INTER_FAMILY))
}

pub fn preferences() -> impl View {
    component(|cx| {
        let theme = kit::use_theme(cx);
        let name = cx.signal(String::new());
        let sync = cx.signal(false);
        let layouts = cx.signal(vec![String::from("Compact"), String::from("Detailed")]);
        let layout = cx.signal(Some(0));
        let reset = kit::button("Restore defaults")
            .variant(kit::ButtonVariant::Secondary)
            .on_click(move |cx, _| {
                name.set(cx, String::new());
                sync.set(cx, false);
                layout.set(cx, Some(0));
            });
        let form = vstack((
            kit::section(
                "Profile",
                (
                    kit::setting_row("Name", kit::text_input(name).placeholder("Name")),
                    kit::setting_row("Layout", kit::select(layouts, layout).label("Layout")),
                    kit::toggle(sync).caption("Sync").self_stretch().p(16.0),
                ),
            ),
            reset,
        ))
        .p(16.0)
        .gap(18.0);
        vstack((
            kit::window_header("Preferences"),
            scroll_view(form).flex_1(),
        ))
        .w_full()
        .h_full()
        .bg(bind(move |runtime| {
            theme.with(runtime, |theme| theme.surface.bg)
        }))
    })
}

#[cfg(not(target_os = "android"))]
fn main() -> Result<(), crownui::RunError> {
    crownui::run(preferences(), config())
}
