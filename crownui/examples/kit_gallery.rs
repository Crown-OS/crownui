#[cfg(target_os = "linux")]
use crownui::kit::provide_configured_theme;
#[cfg(not(target_os = "linux"))]
use crownui::kit::use_theme as provide_configured_theme;
use crownui::{
    kit::{
        self, ButtonOptions, ButtonSize, ButtonVariant, StatusOptions, Tone, button, card,
        choice_list, icon_button, icons, radio_group, section, setting_row, slider, spinner,
        status, title_bar_spacer, toggle, toggle_group, window_controls,
    },
    prelude::*,
};

fn gallery(configured: Signal<kit::Theme>) -> impl View {
    component(move |cx| {
        let initial = configured.get(cx);
        let theme = kit::provide_theme(cx, initial);
        let theme_name = cx.signal(Some(2usize));
        cx.effect(move |runtime| {
            let preview = match theme_name.get(runtime) {
                Some(0) => kit::Theme::light(),
                Some(1) => kit::Theme::dark(),
                _ => configured.get(runtime),
            };
            theme.set(runtime, preview);
        });
        let feedback = cx.signal("Connected".to_owned());
        let wifi = cx.signal(true);
        let volume = cx.signal(0.4);
        let layout = cx.signal(0);
        let install_mode = cx.signal(None::<usize>);
        let header = hstack((
            text("CrownOS kit").text_size(20.0).font_semibold().px(18.0),
            title_bar_spacer(),
            window_controls(),
        ))
        .items_center()
        .p(6.0);
        let network = section(
            "Network",
            (
                setting_row("Wi-Fi", toggle(wifi)),
                setting_row("Volume", slider(volume).w(180.0)),
                setting_row(
                    "Layout",
                    toggle_group(
                        [kit::ToggleItem::text("Grid"), kit::ToggleItem::text("List")],
                        layout,
                    ),
                ),
            ),
        );
        let actions = card((
            hstack((
                status(feedback).tone(Tone::Success).self_center(),
                spinner(),
                spacer(),
                button("Add")
                    .leading_icon(icons::PLUS)
                    .control_size(ButtonSize::Small)
                    .variant(ButtonVariant::Tinted)
                    .on_click(move |cx, _| feedback.set(cx, "Add".to_owned())),
                icon_button(icons::SETTINGS, "Settings")
                    .variant(ButtonVariant::Ghost)
                    .on_click(move |cx, _| feedback.set(cx, "Settings".to_owned())),
            ))
            .items_center()
            .gap(8.0),
            hstack((
                button("Save")
                    .variant(ButtonVariant::Primary)
                    .on_click(move |cx, _| feedback.set(cx, "Save".to_owned())),
                button("Cancel").on_click(move |cx, _| feedback.set(cx, "Cancel".to_owned())),
                spacer(),
                button("Forget…")
                    .variant(ButtonVariant::Destructive)
                    .on_click(move |cx, _| feedback.set(cx, "Forget…".to_owned())),
            ))
            .items_center()
            .gap(8.0),
        ))
        .self_stretch()
        .p(16.0)
        .gap(16.0);
        let content = vstack((
            network,
            actions,
            radio_group(["Light", "Dark", "Auto"], theme_name),
            choice_list(
                [
                    kit::Choice::new("Erase disk", "Use the whole disk"),
                    kit::Choice::new("Alongside", "Keep your files"),
                ],
                install_mode,
            ),
        ))
        .px(24.0)
        .py(16.0)
        .gap(20.0);
        vstack((header, scroll_view(content).flex_1()))
            .bg(bind(move |runtime| {
                theme.with(runtime, |theme| theme.surface.bg)
            }))
            .text_color(bind(move |runtime| {
                theme.with(runtime, |theme| theme.text.primary)
            }))
    })
}

fn main() -> Result<(), crownui::RunError> {
    tracing_subscriber::fmt::init();
    crownui::run(
        component(|cx| gallery(provide_configured_theme(cx))),
        AppConfig::new("CrownOS kit")
            .size(520, 760)
            .font(kit::inter_font().to_vec(), Some(kit::INTER_FAMILY)),
    )
}
