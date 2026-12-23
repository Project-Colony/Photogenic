//! A Wayland desktop without a screen, for the tests: it has monitors to
//! capture and a clipboard, and speaks the protocols that Photogenic uses.
//! Nothing here reaches the desktop of whoever runs the tests.

use image::RgbaImage;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use wayland_protocols::ext::data_control::v1::server::{
    ext_data_control_device_v1::{self, ExtDataControlDeviceV1},
    ext_data_control_manager_v1::{self, ExtDataControlManagerV1},
    ext_data_control_offer_v1::{self, ExtDataControlOfferV1},
    ext_data_control_source_v1::{self, ExtDataControlSourceV1},
};
use wayland_protocols::wp::viewporter::server::{
    wp_viewport::WpViewport,
    wp_viewporter::{self, WpViewporter},
};
use wayland_protocols::xdg::xdg_output::zv1::server::{
    zxdg_output_manager_v1::{self, ZxdgOutputManagerV1},
    zxdg_output_v1::ZxdgOutputV1,
};
use wayland_protocols_wlr::layer_shell::v1::server::{
    zwlr_layer_shell_v1::{self, ZwlrLayerShellV1},
    zwlr_layer_surface_v1::{self, ZwlrLayerSurfaceV1},
};
use wayland_protocols_wlr::screencopy::v1::server::{
    zwlr_screencopy_frame_v1::{self, Flags, ZwlrScreencopyFrameV1},
    zwlr_screencopy_manager_v1::{self, ZwlrScreencopyManagerV1},
};
use wayland_server::backend::{ClientData, ClientId, ObjectId};
use wayland_server::protocol::{
    wl_buffer::WlBuffer,
    wl_callback::WlCallback,
    wl_compositor::{self, WlCompositor},
    wl_output::{self, Transform, WlOutput},
    wl_region::WlRegion,
    wl_seat::WlSeat,
    wl_shm::{self, WlShm},
    wl_shm_pool::{self, WlShmPool},
    wl_surface::{self, WlSurface},
};
use wayland_server::{
    Client, DataInit, Dispatch, Display, DisplayHandle, GlobalDispatch, ListeningSocket, New,
    Resource, WEnum,
};

pub struct FakeScreen {
    pub name: &'static str,
    /// What the desktop hands over, turned or not.
    pub frame: RgbaImage,
    pub transform: Transform,
    /// Place and size in points.
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    /// Accepts to be captured, and never is: it sleeps, or the desktop hangs.
    pub is_stuck: bool,
}

pub enum Clipboard {
    Empty,
    /// Offered by a program.
    Program(ExtDataControlSourceV1),
    /// Offered by the test itself.
    Test(Vec<(&'static str, Vec<u8>)>),
}

/// What the programs did to the screens, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// A surface over everything shows a picture of this size.
    Laid(i32, i32),
    /// It has none any more.
    Lifted,
    Captured,
}

pub struct State {
    pub events: Vec<Event>,
    /// Those who wait for the next picture of the screen.
    callbacks: Vec<WlCallback>,
    screens: Vec<FakeScreen>,
    pub clipboard: Clipboard,
    devices: Vec<ExtDataControlDeviceV1>,
}

pub struct FakeDesktop {
    pub state: Arc<Mutex<State>>,
    /// The folder of the session, with the socket.
    pub runtime: PathBuf,
}

/// The name of the socket in the folder of the session.
pub const DISPLAY: &str = "wayland-test";

impl FakeDesktop {
    pub fn start(folder: &Path, screens: Vec<FakeScreen>, clipboard: Clipboard) -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let runtime = folder.join(format!("run{}", COUNT.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&runtime).unwrap();
        let socket = ListeningSocket::bind_absolute(runtime.join(DISPLAY)).unwrap();

        let mut display = Display::<State>::new().unwrap();
        let globals = display.handle();
        globals.create_global::<State, WlCompositor, _>(4, ());
        globals.create_global::<State, WlShm, _>(1, ());
        globals.create_global::<State, WlSeat, _>(7, ());
        globals.create_global::<State, ZxdgOutputManagerV1, _>(3, ());
        globals.create_global::<State, ZwlrScreencopyManagerV1, _>(3, ());
        globals.create_global::<State, ExtDataControlManagerV1, _>(1, ());
        globals.create_global::<State, ZwlrLayerShellV1, _>(4, ());
        globals.create_global::<State, WpViewporter, _>(1, ());
        for index in 0..screens.len() {
            globals.create_global::<State, WlOutput, _>(4, index);
        }

        let state = Arc::new(Mutex::new(State {
            events: Vec::new(),
            callbacks: Vec::new(),
            screens,
            clipboard,
            devices: Vec::new(),
        }));
        let shared = state.clone();
        thread::spawn(move || {
            loop {
                while let Some(stream) = socket.accept().unwrap() {
                    display
                        .handle()
                        .insert_client(stream, Arc::new(Anyone))
                        .unwrap();
                }
                let mut state = shared.lock().unwrap();
                display.dispatch_clients(&mut *state).unwrap();
                for callback in state.callbacks.drain(..) {
                    callback.done(0);
                }
                drop(state);
                display.flush_clients().unwrap();
                thread::sleep(Duration::from_millis(1));
            }
        });
        Self { state, runtime }
    }

    /// Changes what a screen shows.
    #[allow(dead_code, reason = "each test program uses its own part")]
    pub fn show(&self, screen: usize, frame: RgbaImage) {
        self.state.lock().unwrap().screens[screen].frame = frame;
    }

    /// What a program that pastes would get, or `None` for an empty clipboard.
    #[allow(dead_code, reason = "each test program uses its own part")]
    pub fn pasted(&self, mime_type: &str) -> Option<Vec<u8>> {
        let (mut reader, writer) = std::io::pipe().unwrap();
        match &self.state.lock().unwrap().clipboard {
            Clipboard::Program(source) => source.send(mime_type.to_string(), writer.as_fd()),
            _ => return None,
        }
        drop(writer);
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).unwrap();
        Some(bytes)
    }

    /// Copies something else, as another program would.
    #[allow(dead_code, reason = "each test program uses its own part")]
    pub fn replace_clipboard(&self) {
        let mut state = self.state.lock().unwrap();
        let old = std::mem::replace(&mut state.clipboard, Clipboard::Test(Vec::new()));
        if let Clipboard::Program(source) = old {
            source.cancelled();
        }
    }
}

struct Anyone;

impl ClientData for Anyone {}

type Request<T> = <T as Resource>::Request;

impl GlobalDispatch<WlOutput, usize> for State {
    fn bind(
        state: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        output: New<WlOutput>,
        index: &usize,
        init: &mut DataInit<'_, Self>,
    ) {
        let screen = &state.screens[*index];
        let output = init.init(output, *index);
        output.geometry(
            screen.x,
            screen.y,
            600,
            340,
            wl_output::Subpixel::Unknown,
            "Fake".to_string(),
            screen.name.to_string(),
            screen.transform,
        );
        let (width, height) = screen.frame.dimensions();
        output.mode(
            wl_output::Mode::Current,
            width as i32,
            height as i32,
            60_000,
        );
        output.scale(1);
        output.name(screen.name.to_string());
        output.description("a fake screen".to_string());
        output.done();
    }
}

impl Dispatch<ZxdgOutputManagerV1, ()> for State {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &ZxdgOutputManagerV1,
        request: Request<ZxdgOutputManagerV1>,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if let zxdg_output_manager_v1::Request::GetXdgOutput { id, output } = request {
            let screen = &state.screens[*output.data::<usize>().unwrap()];
            let xdg_output: ZxdgOutputV1 = init.init(id, ());
            xdg_output.logical_position(screen.x, screen.y);
            xdg_output.logical_size(screen.width, screen.height);
            output.done();
        }
    }
}

impl Dispatch<ZwlrScreencopyManagerV1, ()> for State {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &ZwlrScreencopyManagerV1,
        request: Request<ZwlrScreencopyManagerV1>,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if let zwlr_screencopy_manager_v1::Request::CaptureOutput { frame, output, .. } = request {
            let index = *output.data::<usize>().unwrap();
            let (width, height) = state.screens[index].frame.dimensions();
            let frame = init.init(frame, index);
            frame.buffer(wl_shm::Format::Xrgb8888, width, height, width * 4);
            frame.buffer_done();
        }
    }
}

impl Dispatch<ZwlrScreencopyFrameV1, usize> for State {
    fn request(
        state: &mut Self,
        _: &Client,
        frame: &ZwlrScreencopyFrameV1,
        request: Request<ZwlrScreencopyFrameV1>,
        index: &usize,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if let zwlr_screencopy_frame_v1::Request::Copy { buffer } = request
            && !state.screens[*index].is_stuck
        {
            // The fourth byte means nothing in this format.
            let pixels: Vec<u8> = state.screens[*index]
                .frame
                .pixels()
                .flat_map(|pixel| [pixel[2], pixel[1], pixel[0], 0])
                .collect();
            let memory = buffer.data::<Memory>().unwrap();
            memory.file.write_all_at(&pixels, 0).unwrap();
            state.events.push(Event::Captured);
            frame.flags(Flags::empty());
            frame.ready(0, 0, 0);
        }
    }
}

impl Dispatch<WlShm, ()> for State {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &WlShm,
        request: Request<WlShm>,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if let wl_shm::Request::CreatePool { id, fd, .. } = request {
            init.init(id, Arc::new(File::from(fd)));
        }
    }
}

impl Dispatch<WlShmPool, Arc<File>> for State {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &WlShmPool,
        request: Request<WlShmPool>,
        memory: &Arc<File>,
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if let wl_shm_pool::Request::CreateBuffer {
            id, width, height, ..
        } = request
        {
            let file = memory.clone();
            init.init(
                id,
                Memory {
                    file,
                    width,
                    height,
                },
            );
        }
    }
}

pub struct Memory {
    file: Arc<File>,
    width: i32,
    height: i32,
}

impl Dispatch<WlCompositor, ()> for State {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &WlCompositor,
        request: Request<WlCompositor>,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        match request {
            wl_compositor::Request::CreateSurface { id } => {
                init.init(id, Mutex::default());
            }
            wl_compositor::Request::CreateRegion { id } => {
                init.init(id, ());
            }
            _ => {}
        }
    }
}

/// What a surface shows: the screen of the size of this buffer.
type Shown = Mutex<Option<WlBuffer>>;

impl Dispatch<WlSurface, Shown> for State {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &WlSurface,
        request: Request<WlSurface>,
        shown: &Shown,
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        match request {
            wl_surface::Request::Attach { buffer, .. } => *shown.lock().unwrap() = buffer,
            wl_surface::Request::Frame { callback } => {
                state.callbacks.push(init.init(callback, ()));
            }
            wl_surface::Request::Commit => {
                if let Some(buffer) = shown.lock().unwrap().take() {
                    let memory = buffer.data::<Memory>().unwrap();
                    state.events.push(Event::Laid(memory.width, memory.height));
                    buffer.release();
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<ZwlrLayerShellV1, ()> for State {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &ZwlrLayerShellV1,
        request: Request<ZwlrLayerShellV1>,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if let zwlr_layer_shell_v1::Request::GetLayerSurface {
            id, output, layer, ..
        } = request
        {
            let index = output.map_or(0, |output| *output.data::<usize>().unwrap());
            let (width, height) = (state.screens[index].width, state.screens[index].height);
            let surface: ZwlrLayerSurfaceV1 = init.init(id, ());
            // A real one waits for the first commit, which comes next. A surface
            // under the full screen ones says its size first.
            if layer != WEnum::Value(zwlr_layer_shell_v1::Layer::Top) {
                surface.configure(1, width as u32, height as u32);
            }
        }
    }
}

impl Dispatch<ZwlrLayerSurfaceV1, ()> for State {
    fn request(
        _: &mut Self,
        _: &Client,
        surface: &ZwlrLayerSurfaceV1,
        request: zwlr_layer_surface_v1::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if let zwlr_layer_surface_v1::Request::SetSize { width, height } = request {
            surface.configure(1, width, height);
        }
    }

    fn destroyed(state: &mut Self, _: ClientId, _: &ZwlrLayerSurfaceV1, _: &()) {
        state.events.push(Event::Lifted);
    }
}

impl Dispatch<WpViewporter, ()> for State {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &WpViewporter,
        request: Request<WpViewporter>,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if let wp_viewporter::Request::GetViewport { id, .. } = request {
            init.init(id, ());
        }
    }
}

impl Dispatch<ExtDataControlManagerV1, ()> for State {
    fn request(
        state: &mut Self,
        client: &Client,
        _: &ExtDataControlManagerV1,
        request: Request<ExtDataControlManagerV1>,
        _: &(),
        display: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        match request {
            ext_data_control_manager_v1::Request::CreateDataSource { id } => {
                init.init(id, Mutex::default());
            }
            ext_data_control_manager_v1::Request::GetDataDevice { id, .. } => {
                let device = init.init(id, ());
                state.offer_to(client, &device, display);
                state.devices.push(device);
            }
            _ => {}
        }
    }
}

type Types = Mutex<Vec<String>>;

impl State {
    fn offer_to(&self, client: &Client, device: &ExtDataControlDeviceV1, display: &DisplayHandle) {
        let types: Vec<String> = match &self.clipboard {
            Clipboard::Empty => return device.selection(None),
            Clipboard::Program(source) => source.data::<Types>().unwrap().lock().unwrap().clone(),
            Clipboard::Test(contents) => contents
                .iter()
                .map(|(mime_type, _)| (*mime_type).to_string())
                .collect(),
        };
        let offer = client
            .create_resource::<ExtDataControlOfferV1, _, Self>(display, 1, ())
            .unwrap();
        device.data_offer(&offer);
        for mime_type in types {
            offer.offer(mime_type);
        }
        device.selection(Some(&offer));
    }
}

impl Dispatch<ExtDataControlSourceV1, Types> for State {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &ExtDataControlSourceV1,
        request: Request<ExtDataControlSourceV1>,
        types: &Types,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if let ext_data_control_source_v1::Request::Offer { mime_type } = request {
            types.lock().unwrap().push(mime_type);
        }
    }

    /// A copy disappears with the program that offers it.
    fn destroyed(state: &mut Self, _: ClientId, source: &ExtDataControlSourceV1, _: &Types) {
        if matches!(&state.clipboard, Clipboard::Program(current) if current == source) {
            state.clipboard = Clipboard::Empty;
        }
    }
}

impl Dispatch<ExtDataControlDeviceV1, ()> for State {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &ExtDataControlDeviceV1,
        request: Request<ExtDataControlDeviceV1>,
        _: &(),
        display: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if let ext_data_control_device_v1::Request::SetSelection { source } = request {
            let new = source.map_or(Clipboard::Empty, Clipboard::Program);
            if let Clipboard::Program(old) = std::mem::replace(&mut state.clipboard, new) {
                old.cancelled();
            }
            for device in &state.devices {
                if let Some(client) = device.client() {
                    state.offer_to(&client, device, display);
                }
            }
        }
    }

    fn destroyed(state: &mut Self, _: ClientId, device: &ExtDataControlDeviceV1, _: &()) {
        let gone: ObjectId = device.id();
        state.devices.retain(|device| device.id() != gone);
    }
}

impl Dispatch<ExtDataControlOfferV1, ()> for State {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &ExtDataControlOfferV1,
        request: Request<ExtDataControlOfferV1>,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        let ext_data_control_offer_v1::Request::Receive { mime_type, fd } = request else {
            return;
        };
        match &state.clipboard {
            Clipboard::Program(source) => source.send(mime_type, fd.as_fd()),
            Clipboard::Test(contents) => {
                let bytes = contents
                    .iter()
                    .find(|(known, _)| *known == mime_type)
                    .map(|(_, bytes)| bytes.clone())
                    .unwrap_or_default();
                send(fd, bytes);
            }
            Clipboard::Empty => {}
        }
    }
}

/// On a thread: a pipe holds little, and its reader may be slow.
fn send(pipe: OwnedFd, bytes: Vec<u8>) {
    thread::spawn(move || {
        let _ = File::from(pipe).write_all(&bytes);
    });
}

/// Protocols that must be there, and whose requests change nothing here.
macro_rules! bind_only {
    ($($interface:ty),*) => {$(
        impl GlobalDispatch<$interface, ()> for State {
            fn bind(
                _: &mut Self,
                _: &DisplayHandle,
                _: &Client,
                resource: New<$interface>,
                _: &(),
                init: &mut DataInit<'_, Self>,
            ) {
                init.init(resource, ());
            }
        }
    )*};
}

macro_rules! ignore_requests {
    ($($interface:ty: $data:ty),*) => {$(
        impl Dispatch<$interface, $data> for State {
            fn request(
                _: &mut Self,
                _: &Client,
                _: &$interface,
                _: Request<$interface>,
                _: &$data,
                _: &DisplayHandle,
                _: &mut DataInit<'_, Self>,
            ) {
            }
        }
    )*};
}

bind_only!(
    WlCompositor,
    WlShm,
    WlSeat,
    ZxdgOutputManagerV1,
    ZwlrScreencopyManagerV1,
    ExtDataControlManagerV1,
    ZwlrLayerShellV1,
    WpViewporter
);
ignore_requests!(
    WlSeat: (),
    WlOutput: usize,
    WlRegion: (),
    WlCallback: (),
    WpViewport: (),
    WlBuffer: Memory,
    ZxdgOutputV1: ()
);
