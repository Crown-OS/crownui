use graphics::{
    BoundaryId, Composition, CreateRenderer, DrawList, GraphicsBackend, GraphicsError, ImageId,
    RecordingTextLayout, RecordingTextSystem, Renderer, StreamFrame, TextLayoutId,
};

/// Shapes text like [`graphics::RecordingBackend`] and drops everything drawn, so a frame
/// measures CrownUI and not the formatting of recorded frames.
pub(crate) struct DiscardingBackend;

/// Keeps nothing of what it is given.
pub(crate) struct DiscardingRenderer;

impl Renderer for DiscardingRenderer {
    type TextLayout = RecordingTextLayout;

    fn set_viewport(&mut self, _width: u32, _height: u32, _scale: f32) {}

    fn upload_text(&mut self, _id: TextLayoutId, _layout: RecordingTextLayout) {}

    fn release_text(&mut self, _id: TextLayoutId) {}

    fn upload_image(
        &mut self,
        _id: ImageId,
        _width: u32,
        _height: u32,
        _rgba: &[u8],
    ) -> Result<(), GraphicsError> {
        Ok(())
    }

    fn replace_image(&mut self, _id: ImageId, _frame: StreamFrame) -> Result<(), GraphicsError> {
        Ok(())
    }

    fn release_image(&mut self, _id: ImageId) {}

    fn record_boundary(&mut self, _id: BoundaryId, list: &DrawList) {
        std::hint::black_box(list);
    }

    fn release_boundary(&mut self, _id: BoundaryId) {}

    fn render(&mut self, composition: &Composition) -> Result<(), GraphicsError> {
        std::hint::black_box(composition);
        Ok(())
    }
}

impl GraphicsBackend for DiscardingBackend {
    type TextLayout = RecordingTextLayout;
    type TextSystem = RecordingTextSystem;
    type Renderer = DiscardingRenderer;

    fn create_text_system() -> Result<RecordingTextSystem, GraphicsError> {
        Ok(RecordingTextSystem)
    }
}

impl<S> CreateRenderer<S> for DiscardingBackend {
    fn create_renderer(_surface: &S) -> Result<DiscardingRenderer, GraphicsError> {
        Ok(DiscardingRenderer)
    }
}
