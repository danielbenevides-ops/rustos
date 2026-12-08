//! Wayland layer surface for yamiwall wallpaper
//!
//! Uses smithay-client-toolkit to create a layer-shell surface
//! at the BACKGROUND layer for wallpaper display.

use crate::renderer::SpectrogramRenderer;
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
    delegate_compositor, delegate_layer, delegate_output, delegate_registry, delegate_shm,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    shm::{ShmHandler, ShmState},
};
use smithay_client_toolkit::reexports::client::{
    protocol::wl_surface::WlSurface,
    Connection, QueueHandle,
};
use smithay_client_toolkit::reexports::protocols::wp::layer_shell::v1::client::{
    wp_layer_shell_v1::{self, Layer},
    wp_layer_surface_v1::{self, Anchor, KeyboardInteractivity},
};
use std::cell::RefCell;
use std::os::unix::io::AsRawFd;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Double-buffered shared memory pool
struct Buffer {
    buffer: smithay_client_toolkit::reexports::client::protocol::wl_buffer::WlBuffer,
    data: Vec<u8>,
    _pool: smithay_client_toolkit::shm::Slot,
    busy: bool,
}

impl Buffer {
    fn new(shm: &ShmState, width: u32, height: u32) -> Result<Self, Box<dyn std::error::Error>> {
        let stride = width * 4;
        let size = (stride * height) as usize;

        let pool = shm.create_pool(size, None)?;
        let buffer = pool.create_buffer(
            0,
            width as i32,
            height as i32,
            stride as i32,
            smithay_client_toolkit::reexports::protocols::wl_shm::Format::Argb8888,
        );

        Ok(Self {
            buffer,
            data: vec![0; size],
            _pool: pool,
            busy: false,
        })
    }
}

/// Yamiwall Wayland layer state
pub struct YamiwallLayer {
    // SCTK state
    registry_state: RegistryState,
    compositor_state: CompositorState,
    output_state: OutputState,
    shm_state: ShmState,

    // Layer shell
    layer_shell: Option<wp_layer_shell_v1::WpLayerShellV1>,

    // Surface
    surface: Option<WlSurface>,
    layer_surface: Option<wp_layer_surface_v1::WpLayerSurfaceV1>,

    // Buffers
    buffers: [Option<Buffer>; 2],
    current_buffer: usize,

    // Output geometry
    output_width: u32,
    output_height: u32,
    output_name: Option<String>,

    // Renderer
    renderer: Rc<RefCell<SpectrogramRenderer>>,

    // Timing
    last_frame: Instant,
    target_fps: u32,
    frame_time: Duration,

    // Running state
    running: bool,
    first_configure: bool,
}

impl YamiwallLayer {
    /// Create new layer surface
    pub fn new(
        renderer: SpectrogramRenderer,
        width: u32,
        height: u32,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let conn = Connection::connect_to_env()?;
        let (globals, mut event_queue) = smithay_client_toolkit::registry::registry_queue_init(&conn)?;
        let qh = event_queue.handle();

        let registry_state = RegistryState::new(&globals);
        let compositor_state = CompositorState::bind(&globals, &qh)?;
        let output_state = OutputState::new(&globals, &qh)?;
        let shm_state = ShmState::new(&globals, &qh)?;

        // Bind layer shell
        let layer_shell = globals.bind::<wp_layer_shell_v1::WpLayerShellV1, _, _>(&qh, 1..=1, ()).ok();

        let renderer = Rc::new(RefCell::new(renderer));

        let mut this = Self {
            registry_state,
            compositor_state,
            output_state,
            shm_state,
            layer_shell,
            surface: None,
            layer_surface: None,
            buffers: [None, None],
            current_buffer: 0,
            output_width: width,
            output_height: height,
            output_name: None,
            renderer,
            last_frame: Instant::now(),
            target_fps: 30,
            frame_time: Duration::from_secs_f64(1.0 / 30.0),
            running: false,
            first_configure: true,
        };

        // Wait for outputs
        event_queue.roundtrip(&mut this)?;

        // Create surface if we have an output
        if this.output_name.is_some() {
            this.create_surface()?;
            this.create_buffers()?;
        }

        Ok(this)
    }

    fn create_surface(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let surface = self.compositor_state.create_surface(&self.queue_handle());
        let layer_shell = self.layer_shell.as_ref().unwrap();

        let output = self.output_state.outputs().next().unwrap();
        let layer_surface = layer_shell.get_layer_surface(
            surface.clone(),
            Some(output),
            Layer::Background,
            "yamiwall",
            &self.queue_handle(),
        );

        layer_surface.set_size(0, 0);
        layer_surface.set_anchor(
            Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right
        );
        layer_surface.set_exclusive_zone(-1);
        layer_surface.set_keyboard_interactivity(KeyboardInteractivity::None);

        surface.commit();

        self.surface = Some(surface);
        self.layer_surface = Some(layer_surface);

        Ok(())
    }

    fn create_buffers(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let width = self.output_width;
        let height = self.output_height;

        for i in 0..2 {
            self.buffers[i] = Some(Buffer::new(&self.shm_state, width, height)?);
        }

        Ok(())
    }

    fn queue_handle(&self) -> QueueHandle<Self> {
        // This is a placeholder - in real implementation, we'd store the queue handle
        unimplemented!("queue_handle needs proper implementation")
    }

    /// Run the render loop
    pub fn run(&mut self, fps: u32) -> Result<(), Box<dyn std::error::Error>> {
        self.target_fps = fps;
        self.frame_time = Duration::from_secs_f64(1.0 / fps as f64);
        self.running = true;
        self.last_frame = Instant::now();

        // In a real implementation, this would use the event queue
        // For now, this is a stub showing the structure
        println!("yamiwall-wayland: Starting render loop at {} FPS", fps);
        println!("Note: Full Wayland integration requires proper SCTK event loop setup");

        Ok(())
    }

    /// Render and submit a frame
    fn render_frame(&mut self, dt: f32) {
        // Get framebuffer from renderer
        let fb = self.renderer.borrow_mut().render_frame(dt);

        // Get current buffer
        let buffer = match &mut self.buffers[self.current_buffer] {
            Some(b) => b,
            None => return,
        };

        // Write pixels (ARGB8888 little endian)
        let width = self.output_width as usize;
        let height = self.output_height as usize;
        let scale = self.renderer.borrow().scale as usize;

        for y in 0..height {
            for x in 0..width {
                // Map output coordinates to internal resolution
                let ix = (x / scale).min(self.renderer.borrow().width as usize - 1);
                let iy = (y / scale).min(self.renderer.borrow().height as usize - 1);
                let pixel = fb[iy * self.renderer.borrow().width as usize + ix];

                let offset = (y * width + x) * 4;
                buffer.data[offset] = pixel as u8;           // B
                buffer.data[offset + 1] = (pixel >> 8) as u8; // G
                buffer.data[offset + 2] = (pixel >> 16) as u8; // R
                buffer.data[offset + 3] = 0xFF;               // A
            }
        }

        // Attach buffer and commit
        if let Some(surface) = &self.surface {
            surface.attach(Some(&buffer.buffer), 0, 0);
            surface.damage_buffer(0, 0, width as i32, height as i32);
            surface.commit();
        }

        self.current_buffer = 1 - self.current_buffer;
    }
}

// SCTK trait implementations
impl CompositorHandler for YamiwallLayer {
    fn scale_factor_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &WlSurface,
        _new_factor: i32,
    ) {
    }

    fn transform_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &WlSurface,
        _new_transform: smithay_client_toolkit::reexports::protocols::wl_output::Transform,
    ) {
    }

    fn frame(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &WlSurface,
        _time: u32,
    ) {
        // Frame callback - render next frame
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32();
        self.last_frame = now;

        if self.first_configure {
            self.first_configure = false;
        } else {
            self.render_frame(dt);
        }
    }
}

impl OutputHandler for YamiwallLayer {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }

    fn new_output(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        output: smithay_client_toolkit::output::Output,
    ) {
        let info = self.output_state.info(&output).unwrap();
        if self.output_name.is_none() {
            self.output_name = Some(info.name);
            self.output_width = info.logical_size.w as u32;
            self.output_height = info.logical_size.h as u32;
        }
    }

    fn update_output(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _output: smithay_client_toolkit::output::Output,
    ) {
    }

    fn output_destroyed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _output: smithay_client_toolkit::output::Output,
    ) {
    }
}

impl ShmHandler for YamiwallLayer {
    fn shm_state(&mut self) -> &mut ShmState {
        &mut self.shm_state
    }
}

impl ProvidesRegistryState for YamiwallLayer {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState, CompositorState, ShmState];
}

delegate_compositor!(YamiwallLayer);
delegate_output!(YamiwallLayer);
delegate_shm!(YamiwallLayer);
delegate_registry!(YamiwallLayer);
delegate_layer!(YamiwallLayer);