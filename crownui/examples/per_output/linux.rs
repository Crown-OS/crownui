use std::hash::{DefaultHasher, Hash, Hasher};

use crownui::{
    prelude::*,
    surfaces::{Output, OutputId, Surfaces},
};

/// A label on every output with a bar, and a marker on the focused output, else the first.
#[derive(Default)]
struct OutputLabels {
    marked: Option<OutputId>,
}

impl Surfaces for OutputLabels {
    fn outputs(&mut self, outputs: &[Output]) {
        let focused = outputs
            .iter()
            .find(|output| output.crown.as_ref().is_some_and(|crown| crown.focused));
        self.marked = focused.or(outputs.first()).map(|output| output.id);
    }

    fn placement(&mut self, output: &Output) -> Option<u64> {
        let wanted = output.crown.as_ref().is_none_or(|crown| crown.shell.bar());
        let marked = self.marked == Some(output.id);
        wanted.then(|| label_key(output, marked))
    }

    fn build(&mut self, output: &Output) -> Vec<(AnyView, AppConfig)> {
        let config = AppConfig::new("Per output")
            .clear_color(rgba(0x0f172ae6))
            .layer(
                LayerOptions::new("per-output", Anchor::TOP | Anchor::RIGHT)
                    .width(LayerExtent::Fixed(320))
                    .height(LayerExtent::Fixed(104))
                    .margin(LayerMargin {
                        top: 16,
                        right: 16,
                        ..LayerMargin::default()
                    }),
            );
        let marked = self.marked == Some(output.id);
        vec![(label(output, marked).boxed(), config)]
    }
}

fn label_key(output: &Output, marked: bool) -> u64 {
    let mut hasher = DefaultHasher::new();
    let shown = output
        .crown
        .as_ref()
        .map(|crown| (&crown.identity, crown.primary, crown.focused));
    (&output.name, shown, marked).hash(&mut hasher);
    hasher.finish()
}

fn label(output: &Output, marked: bool) -> impl View {
    let name = output
        .name
        .clone()
        .unwrap_or_else(|| "unnamed output".into());
    let name = if marked {
        format!("{name} \u{2190}")
    } else {
        name
    };
    let details = match &output.crown {
        Some(crown) => format!(
            "{}\nprimary: {}  focused: {}",
            crown.identity, crown.primary, crown.focused
        ),
        None => "no crownos_output_info_v1".into(),
    };
    vstack((
        text(name).text_size(18.0).font_semibold().text_color(WHITE),
        text(details).text_size(13.0).text_color(rgb(0xcbd5e1)),
    ))
    .p(16.0)
    .gap(6.0)
}

pub(super) fn run() -> Result<(), crownui::RunError> {
    tracing_subscriber::fmt::init();
    crownui::run_surfaces(OutputLabels::default())
}
