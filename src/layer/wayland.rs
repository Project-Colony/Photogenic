//! The layer-shell protocol, on a connection and two threads of its own: one
//! hears the desktop, the other draws.

#[path = "sheet.rs"]
mod sheet;

use super::paint::Marks;
use super::{Part, Place, Seen, Spec, Touch};
use iced::time::Instant;
use iced::{Point, Vector};
use sheet::{Sheet, shared};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;
use wayland_client::globals::{BindError, GlobalList, GlobalListContents, registry_queue_init};
use wayland_client::protocol::{
    wl_buffer::{self, WlBuffer},
    wl_callback::{self, WlCallback},
    wl_compositor::WlCompositor,
    wl_keyboard::{self, WlKeyboard},
    wl_output::{self, WlOutput},
    wl_pointer::{self, ButtonState, WlPointer},
    wl_region::WlRegion,
    wl_registry::WlRegistry,
    wl_seat::{self, WlSeat},
    wl_shm::{Format, WlShm},
    wl_shm_pool::WlShmPool,
    wl_surface::WlSurface,
};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum, delegate_noop,
    protocol::wl_registry,
};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1::{Shape, WpCursorShapeDeviceV1},
    wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
};
use wayland_protocols::wp::relative_pointer::zv1::client::{
    zwp_relative_pointer_manager_v1::ZwpRelativePointerManagerV1,
    zwp_relative_pointer_v1::{self, ZwpRelativePointerV1},
};
use wayland_protocols::wp::viewporter::client::{
    wp_viewport::WpViewport, wp_viewporter::WpViewporter,
};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1},
    zwlr_layer_surface_v1::{self, Anchor, KeyboardInteractivity, ZwlrLayerSurfaceV1},
};

/// The name of the surfaces, for the rules of the desktop.
const NAMESPACE: &str = env!("CARGO_PKG_NAME");
/// A desktop that does not draw keeps nobody waiting.
const PATIENCE: Duration = Duration::from_millis(250);

/// The codes of the kernel, which Wayland uses.
const LEFT_BUTTON: u32 = 0x110;
const RIGHT_BUTTON: u32 = 0x111;
const MIDDLE_BUTTON: u32 = 0x112;
const ESCAPE: u32 = 1;
/// What a notch of the wheel is worth, on every desktop seen so far.
const NOTCH: f64 = 15.0;
/// The callback that wakes the thread that hears, once there is nothing left to
/// hear. No sheet has this index.
const OVER: usize = usize::MAX;

/// What the thread that draws has to do.
enum Order {
    Show(usize, Marks),
    Touch(usize, Touch),
    Put(usize, Part),
    Lift(usize),
    LiftAll(Sender<()>),
    Configured(usize, u32, (u32, u32)),
    Drawn(usize),
    Freed(WlBuffer),
    Closed(usize),
}

/// Sheets on the screens. They leave with it.
pub struct Layers {
    orders: Sender<Order>,
}

impl Layers {
    /// Lays the sheets. `None` on a desktop without the protocol.
    pub fn open(specs: Vec<Spec>, tell: impl Fn(Seen) + Send + 'static) -> Option<Self> {
        match Self::lay(specs, tell) {
            Ok(layers) => Some(layers),
            Err(error) => {
                tracing::info!("nothing can be laid over the screens: {error}");
                None
            }
        }
    }

    fn lay(
        specs: Vec<Spec>,
        tell: impl Fn(Seen) + Send + 'static,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let connection = Connection::connect_to_env()?;
        let (globals, mut events) = registry_queue_init::<Handler>(&connection)?;
        let queue = events.handle();
        let (orders, received) = mpsc::channel();
        let is_part = matches!(&specs[..], [spec, ..] if spec.place != Place::Screen);
        let mut handler = Handler {
            outputs: Vec::new(),
            orders: orders.clone(),
            tell: Box::new(tell),
            under: 0,
            shapes: globals.bind(&queue, 1..=1, ()).ok(),
            shifts: globals.bind(&queue, 1..=1, ()).ok().filter(|_| is_part),
            pointer: None,
            is_part,
            has_buttons: specs.iter().any(|spec| spec.touch != Touch::Everything),
            is_over: false,
        };
        let desk = Desk {
            compositor: globals.bind(&queue, 4..=6, ())?,
            shell: globals.bind(&queue, 1..=4, ())?,
            shm: globals.bind(&queue, 1..=1, ())?,
            viewporter: globals.bind(&queue, 1..=1, ()).ok(),
        };
        outputs(&globals, &queue, &mut handler);
        // The names of the screens, and what the seat has.
        let _seat: Result<WlSeat, BindError> = globals.bind(&queue, 1..=7, ());
        events.roundtrip(&mut handler)?;

        let scale = handler.outputs.iter().map(|output| output.scale).max();
        let sheets: Vec<_> = specs
            .into_iter()
            .enumerate()
            .map(|(index, spec)| desk.sheet(index, spec, &handler, &queue))
            .collect();
        let blank = shared(&desk.shm, (1, 1), Format::Argb8888, &queue);
        let artist = Artist {
            sheets,
            compositor: desk.compositor,
            blank: blank.ok().map(|(_, buffer)| buffer),
            scale: scale.unwrap_or(1),
            queue,
            connection: connection.clone(),
        };
        connection.flush()?;
        thread::spawn(move || listen(events, handler));
        thread::spawn(move || artist.work(&received));
        Ok(Self { orders })
    }

    /// Changes what is on a sheet.
    pub fn show(&self, sheet: usize, marks: Marks) {
        let _ = self.orders.send(Order::Show(sheet, marks));
    }

    /// Changes what the pointer can touch of a sheet.
    pub fn touch(&self, sheet: usize, touch: Touch) {
        let _ = self.orders.send(Order::Touch(sheet, touch));
    }

    /// Moves a sheet that covers a part of a screen.
    pub fn put(&self, sheet: usize, part: Part) {
        let _ = self.orders.send(Order::Put(sheet, part));
    }

    /// Takes a sheet away. The others stay.
    pub fn lift(&self, sheet: usize) {
        let _ = self.orders.send(Order::Lift(sheet));
    }

    /// Takes everything away, and returns once the desktop has drawn itself
    /// without it.
    pub fn leave(self) {
        let (sender, receiver) = mpsc::channel();
        let _ = self.orders.send(Order::LiftAll(sender));
        let _ = receiver.recv_timeout(PATIENCE * 2);
    }
}

impl Drop for Layers {
    fn drop(&mut self) {
        let (sender, _) = mpsc::channel();
        let _ = self.orders.send(Order::LiftAll(sender));
    }
}

/// Reads what the desktop says until the last sheet is gone.
fn listen(mut events: EventQueue<Handler>, mut handler: Handler) {
    while !handler.is_over {
        if events.blocking_dispatch(&mut handler).is_err() {
            // The desktop has ended.
            (handler.tell)(Seen::Closed);
            return;
        }
    }
}

/// What the desktop gives to make surfaces.
struct Desk {
    compositor: WlCompositor,
    shell: ZwlrLayerShellV1,
    shm: WlShm,
    viewporter: Option<WpViewporter>,
}

impl Desk {
    fn sheet(
        &self,
        index: usize,
        spec: Spec,
        handler: &Handler,
        queue: &QueueHandle<Handler>,
    ) -> Sheet {
        let surface = self.compositor.create_surface(queue, index);
        let output = spec.screen.as_ref().and_then(|name| {
            let mut outputs = handler.outputs.iter();
            outputs.find(|output| output.name == *name)
        });
        let layer = self.shell.get_layer_surface(
            &surface,
            output.map(|output| &output.output),
            match spec.place {
                Place::Screen => Layer::Overlay,
                Place::Part(_) => Layer::Top,
            },
            NAMESPACE.to_string(),
            queue,
            index,
        );
        let corner = Anchor::Top | Anchor::Left;
        match spec.place {
            Place::Screen => layer.set_anchor(corner | Anchor::Bottom | Anchor::Right),
            Place::Part(part) => {
                layer.set_anchor(corner);
                put(&layer, part);
            }
        }
        // Over the bars of the desktop, which are in the picture too.
        layer.set_exclusive_zone(-1);
        if spec.takes_keys {
            layer.set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
        }
        let viewporter = self.viewporter.as_ref();
        let viewport = viewporter.map(|viewporter| viewporter.get_viewport(&surface, queue, ()));
        let mut sheet = Sheet::new(
            index,
            surface,
            layer,
            viewport,
            self.shm.clone(),
            spec.ground,
            spec.marks,
        );
        sheet.touch(&self.compositor, queue, spec.touch);
        sheet.surface.commit();
        sheet
    }
}

fn put(layer: &ZwlrLayerSurfaceV1, part: Part) {
    layer.set_size(part.width, part.height);
    layer.set_margin(part.y, 0, 0, part.x);
}

/// Draws the sheets, on a thread of its own: a whole screen takes a few
/// milliseconds, which neither the pointer nor the window should wait for.
struct Artist {
    sheets: Vec<Sheet>,
    compositor: WlCompositor,
    blank: Option<WlBuffer>,
    scale: u32,
    queue: QueueHandle<Handler>,
    connection: Connection,
}

impl Artist {
    fn work(mut self, orders: &Receiver<Order>) {
        // Those who wait for the end, once it was asked for.
        let mut leaving: Vec<Sender<()>> = Vec::new();
        loop {
            let order = if leaving.is_empty() {
                orders.recv().map_err(|_| RecvTimeoutError::Disconnected)
            } else {
                orders.recv_timeout(PATIENCE)
            };
            match order {
                Ok(order) => self.obey(order, &mut leaving),
                Err(_) => self.sheets.iter_mut().for_each(Sheet::close),
            }
            // A quick hand gives many orders at once, and only the last one
            // can still be seen.
            while let Ok(order) = orders.try_recv() {
                self.obey(order, &mut leaving);
            }
            for sheet in &mut self.sheets {
                sheet.go();
                if let Err(error) = sheet.draw(&self.queue) {
                    tracing::warn!("a sheet cannot be drawn: {error}");
                    sheet.close();
                }
            }
            if self.connection.flush().is_err() {
                return;
            }
            if self.sheets.iter().all(Sheet::is_gone) {
                // Until the desktop has read it, a capture could still show
                // the last sheet.
                let _ = self.connection.roundtrip();
                self.connection.display().sync(&self.queue, OVER);
                let _ = self.connection.flush();
                return;
            }
        }
    }

    fn obey(&mut self, order: Order, leaving: &mut Vec<Sender<()>>) {
        let blank = self.blank.as_ref();
        match order {
            Order::Show(index, marks) => self.sheets[index].show(marks),
            Order::Touch(index, touch) => {
                self.sheets[index].touch(&self.compositor, &self.queue, touch);
            }
            Order::Put(index, part) => self.sheets[index].put(part),
            Order::Lift(index) => self.sheets[index].lift(blank, &self.queue),
            Order::LiftAll(sender) => {
                leaving.push(sender);
                for sheet in &mut self.sheets {
                    sheet.lift(blank, &self.queue);
                }
            }
            Order::Configured(index, serial, points) => {
                self.sheets[index].resize(serial, points, self.scale);
            }
            Order::Drawn(index) => self.sheets[index].drawn(),
            Order::Freed(buffer) => {
                for sheet in &mut self.sheets {
                    sheet.free(&buffer);
                }
            }
            Order::Closed(index) => self.sheets[index].close(),
        }
    }
}

struct Output {
    output: WlOutput,
    name: String,
    scale: u32,
}

/// Hears the desktop, and passes it on.
pub struct Handler {
    outputs: Vec<Output>,
    orders: Sender<Order>,
    tell: Box<dyn Fn(Seen) + Send>,
    /// The sheet under the pointer.
    under: usize,
    shapes: Option<WpCursorShapeManagerV1>,
    /// Says how far the hand goes, for a sheet that moves with it.
    shifts: Option<ZwpRelativePointerManagerV1>,
    pointer: Option<WpCursorShapeDeviceV1>,
    /// The sheet covers a part of a screen, and can be moved.
    is_part: bool,
    /// Only buttons can be touched on the sheets.
    has_buttons: bool,
    is_over: bool,
}

fn outputs(globals: &GlobalList, queue: &QueueHandle<Handler>, handler: &mut Handler) {
    // The name of a screen came with the version 4.
    const NAMED: u32 = 4;
    let list = globals.contents().clone_list();
    let screens = list.iter().filter(|global| global.interface == "wl_output");
    for (index, global) in screens.enumerate() {
        let version = global.version.min(NAMED);
        let output = globals.registry().bind(global.name, version, queue, index);
        handler.outputs.push(Output {
            output,
            name: String::new(),
            scale: 1,
        });
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Handler {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlOutput, usize> for Handler {
    fn event(
        handler: &mut Self,
        _: &WlOutput,
        event: wl_output::Event,
        index: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(output) = handler.outputs.get_mut(*index) else {
            return;
        };
        match event {
            wl_output::Event::Name { name } => output.name = name,
            wl_output::Event::Scale { factor } => output.scale = factor.max(1) as u32,
            _ => {}
        }
    }
}

impl Dispatch<ZwlrLayerSurfaceV1, usize> for Handler {
    fn event(
        handler: &mut Self,
        _: &ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        index: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let order = match event {
            zwlr_layer_surface_v1::Event::Configure {
                serial,
                width,
                height,
            } => {
                let scale = handler.outputs.iter().map(|output| output.scale).max();
                let sized = Seen::Sized(*index, (width, height), scale.unwrap_or(1));
                (handler.tell)(sized);
                Order::Configured(*index, serial, (width, height))
            }
            zwlr_layer_surface_v1::Event::Closed => {
                (handler.tell)(Seen::Closed);
                Order::Closed(*index)
            }
            _ => return,
        };
        let _ = handler.orders.send(order);
    }
}

/// The picture that asked for it has been drawn.
impl Dispatch<WlCallback, usize> for Handler {
    fn event(
        handler: &mut Self,
        _: &WlCallback,
        _: wl_callback::Event,
        index: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if *index == OVER {
            handler.is_over = true;
            return;
        }
        let _ = handler.orders.send(Order::Drawn(*index));
    }
}

impl Dispatch<WlBuffer, ()> for Handler {
    fn event(
        handler: &mut Self,
        buffer: &WlBuffer,
        event: wl_buffer::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_buffer::Event::Release = event {
            let _ = handler.orders.send(Order::Freed(buffer.clone()));
        }
    }
}

impl Dispatch<WlSeat, ()> for Handler {
    fn event(
        handler: &mut Self,
        seat: &WlSeat,
        event: wl_seat::Event,
        (): &(),
        _: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(has),
        } = event
        else {
            return;
        };
        if has.contains(wl_seat::Capability::Pointer) && handler.pointer.is_none() {
            let pointer = seat.get_pointer(queue, ());
            let shapes = handler.shapes.as_ref();
            if let Some(shifts) = &handler.shifts {
                shifts.get_relative_pointer(&pointer, queue, ());
            }
            handler.pointer = shapes.map(|shapes| shapes.get_pointer(&pointer, queue, ()));
        }
        if has.contains(wl_seat::Capability::Keyboard) {
            seat.get_keyboard(queue, ());
        }
    }
}

impl Dispatch<WlPointer, ()> for Handler {
    fn event(
        handler: &mut Self,
        _: &WlPointer,
        event: wl_pointer::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let place = |x: f64, y: f64| Point::new(x as f32, y as f32);
        let seen = match event {
            wl_pointer::Event::Enter {
                serial,
                surface,
                surface_x,
                surface_y,
            } => {
                if let Some(index) = surface.data::<usize>() {
                    handler.under = *index;
                }
                if let Some(pointer) = &handler.pointer {
                    let shape = if handler.is_part {
                        Shape::Grab
                    } else if handler.has_buttons {
                        Shape::Pointer
                    } else {
                        Shape::Crosshair
                    };
                    pointer.set_shape(serial, shape);
                }
                Seen::Moved(handler.under, place(surface_x, surface_y))
            }
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => Seen::Moved(handler.under, place(surface_x, surface_y)),
            wl_pointer::Event::Button {
                button,
                state: WEnum::Value(state),
                ..
            } => match (button, state) {
                (LEFT_BUTTON, ButtonState::Pressed) => Seen::Pressed,
                (LEFT_BUTTON, ButtonState::Released) => Seen::Released(Instant::now()),
                (RIGHT_BUTTON, ButtonState::Pressed) => Seen::Asked,
                (MIDDLE_BUTTON, ButtonState::Pressed) => Seen::PressedMiddle,
                _ => return,
            },
            wl_pointer::Event::Leave { .. } => Seen::Left,
            wl_pointer::Event::Axis {
                axis: WEnum::Value(wl_pointer::Axis::VerticalScroll),
                value,
                ..
            } => Seen::Turned((-value / NOTCH) as f32),
            _ => return,
        };
        (handler.tell)(seen);
    }
}

impl Dispatch<ZwpRelativePointerV1, ()> for Handler {
    fn event(
        handler: &mut Self,
        _: &ZwpRelativePointerV1,
        event: zwp_relative_pointer_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zwp_relative_pointer_v1::Event::RelativeMotion { dx, dy, .. } = event {
            (handler.tell)(Seen::Shifted(Vector::new(dx as f32, dy as f32)));
        }
    }
}

impl Dispatch<WlKeyboard, ()> for Handler {
    fn event(
        handler: &mut Self,
        _: &WlKeyboard,
        event: wl_keyboard::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_keyboard::Event::Key {
            key: ESCAPE,
            state: WEnum::Value(wl_keyboard::KeyState::Pressed),
            ..
        } = event
        {
            (handler.tell)(Seen::Escape);
        }
    }
}

impl Dispatch<WlSurface, usize> for Handler {
    fn event(
        _: &mut Self,
        _: &WlSurface,
        _: <WlSurface as Proxy>::Event,
        _: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(Handler: WlCompositor);
delegate_noop!(Handler: WlRegion);
delegate_noop!(Handler: WlShmPool);
delegate_noop!(Handler: ignore WlShm);
delegate_noop!(Handler: ZwlrLayerShellV1);
delegate_noop!(Handler: WpViewporter);
delegate_noop!(Handler: WpViewport);
delegate_noop!(Handler: ZwpRelativePointerManagerV1);
delegate_noop!(Handler: WpCursorShapeManagerV1);
delegate_noop!(Handler: WpCursorShapeDeviceV1);
