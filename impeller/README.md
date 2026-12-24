# impeller

CrownUI's GPU backend on [Impeller](https://docs.flutter.dev/perf/impeller) (Flutter's renderer,
via `impellers =0.4.3`). It implements the `graphics` contract for Wayland surfaces.

## Public API
- `ImpellerBackend`: `GraphicsBackend` + `CreateRenderer<S>` for any
  `S: HasWindowHandle + HasDisplayHandle` with Wayland handles.
- `ImpellerTextSystem`: one `TypographyContext` (≈160 ms to create, it scans the system fonts).
- `ImpellerTextLayout`: a shaped `Paragraph` plus metrics read once; `Send`.
- `ImpellerRenderer`: caches paragraphs, textures, the segment textures of small paths and one
  `DisplayList` per boundary; `render` composes them into a frame. Extras: `api()`,
  `frames_presented()`, `presented_size()`.
- `RenderApi`: `Vulkan` (default) or `Gles` (`CROWNUI_RENDERER=gles`, or when Vulkan fails);
  offscreen renderers report `GlesSurfaceless` or `GlesPbuffer`.
- `Offscreen { width, height, scale }`: `CreateRenderer<Offscreen>` renders headless into an
  multisampled (up to 8x) RGBA8 + stencil8 FBO on the EGL surfaceless platform (pbuffer fallback), no window or
  display. `ImpellerRenderer::read_pixels()` resolves it and returns `Pixels` (straight alpha, top row first);
  `encode_png(&Pixels)` encodes them.
- `unsafe select_vulkan_driver(main_device)`: sets `VK_LOADER_DRIVERS_SELECT` to the Vulkan
  driver of the compositor's GPU (a `dev_t`), so other GPUs' drivers are never loaded
  (≈50 MiB less RSS on hybrid laptops) and those GPUs stay asleep. User choices
  (`VK_*`, `DRI_PRIME`, `__NV_PRIME_RENDER_OFFLOAD`) win. Call it before any thread starts.
- Feature `static` links `libimpeller.a` instead of the shared library.

## Invariants
- Rounded rects, strokes, unblurred shadows and layers' rounded clips have analytic edge
  coverage: `shaders/rounded_box.frag` shades a slightly larger quad with the shape's signed
  distance divided by its screen-space gradient, so edges stay one device pixel wide at any
  transform. Brushes it cannot paint (images, more than 8 gradient stops) fill a layer it then
  masks; a clipped layer renders offscreen (bounded to its clip) and is masked as it closes.
- Unblurred paths at most 128 device pixels across (icons) have analytic edge coverage too:
  `shaders/flattened_path.frag` shades their quad from the path flattened to within 0.1 device
  pixel, measured with the viewport scale and the draw list's own transforms (layer transforms
  come later and are taken as identity). Fills use the non-zero rule; strokes keep butt, round
  and square caps but join segments round whatever their `StrokeJoin` (at icon sizes a miter
  or bevel differs by under a pixel), and strokes under a device pixel fade with their width.
  The segments are uploaded once as a one-row RGBA8 texture (15-bit fixed-point points, at most
  2048 segments) cached by a hash of the path's commands and flattening; the cache starts over
  past 256 paths. Gradient and image brushes fill a layer the shader then masks.
- Blurred paints, larger paths, paths with more than 4M segment visits (segments times pixels)
  and draw-list rounded clips (stencil) rely on MSAA: 4x on Vulkan (fixed by Impeller), up to
  8x on GLES windows and offscreen FBOs, single-sampled when the driver offers nothing better.
  If Impeller rejects a shader, what it draws falls back to MSAA too.
- `shaders/*.iplr` are committed `impellerc` output (the SDK's own compiler, so they match the
  linked engine); regenerate them with `cargo xtask shaders`. Runtime stages take no uniform
  arrays: uniforms are `vec4`s packed in declaration order by `util/shape_uniforms.rs` and
  `util/path_uniforms.rs`; samplers bind in declaration order.
- Blur radii follow CSS: `Paint::blur` and backdrop blur use σ = radius; `Shadow` blur uses
  σ = radius / 2 (`box-shadow`).
- Rounded rects, clips and shadows follow the renderer's `CornerShape`. `Squircle` matches
  crownpositor's `rounded_box` (a quarter of `x⁴ + y⁴ = 1` over 1.5× the radius, capped at half
  the shorter side): the shader evaluates it exactly; MSAA fallbacks draw one cubic per corner.
  Pills and circles stay circular under either shape; round radii shrink like CSS.
- Uploaded images are straight alpha and get premultiplied; colors are passed straight.
- Text width is the widest line, or the paragraph width for centered/trailing/justified/RTL text
  (unconstrained text of that kind is relaid out at its intrinsic width first).
- The renderer is `!Send`: create, use and drop it on one thread (GLES contexts are
  thread-bound). The caller keeps the window surface alive longer than the renderer.
- Teardown: swapchain (it owns the `VkSurfaceKHR`) → lists, paragraphs, textures, segment
  textures, shader programs → context.
- Present blocks for vsync (Vulkan FIFO, EGL swap interval 1). A frame without a surface
  (resize race) is skipped, not an error.

- Offscreen output is deterministic per GPU driver, not across drivers (NVIDIA and Mesa differ
  by antialiasing). NVIDIA's EGL segfaults freeing a context Impeller drew an offscreen layer
  with, so tests that draw layers are `#[ignore]`d and run with the Mesa vendor pinned. Pin the EGL vendor for golden tests, e.g.
  `__EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/50_mesa.json`.

## Why there is process-global state
Impeller creates Wayland swapchains 1x1 because Wayland reports no surface extent. The Vulkan
proc-address callback interposes `vkGetPhysicalDeviceSurfaceCapabilitiesKHR`,
`vkCreateSwapchainKHR`, `vkAcquireNextImageKHR`, `vkDestroySurfaceKHR` and
`vkDestroySwapchainKHR`; those are plain `extern "system"` functions
with no user data, so the wanted extent per `VkSurfaceKHR` lives in a fixed table of atomics
(32 surfaces) and the real function pointers in `OnceLock`s. No locks are taken.
The same table holds each surface's driver minimum image count: swapchains get that many images
(never fewer than three) instead of Impeller's minimum + 1, saving one full surface of memory.
It also puts destruction in order: when recreating a swapchain fails, Impeller destroys the surface
before the old swapchain, so the surface is held until that swapchain is gone. The renderer then
opens a new surface and swapchain for the window.

## Non-goals
X11, Windows and macOS surfaces; letter spacing (Impeller's C API has no setter, the field is
ignored); sharing one GPU context between windows; Vulkan offscreen rendering.
