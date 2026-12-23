//! One surface over a screen, with the two buffers that it shows in turn.

use super::Handler;
use crate::layer::paint::{Marks, changed, paint};
use crate::layer::{Part, Touch};
use image::RgbaImage;
use std::fs::File;
use std::io;
use std::os::fd::AsFd;
use std::os::unix::fs::{FileExt, OpenOptionsExt};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use wayland_client::QueueHandle;
use wayland_client::protocol::{
    wl_buffer::WlBuffer,
    wl_compositor::WlCompositor,
    wl_shm::{Format, WlShm},
    wl_surface::WlSurface,
};
use wayland_protocols::wp::viewporter::client::wp_viewport::WpViewport;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::ZwlrLayerSurfaceV1;

struct Buffer {
    file: File,
    buffer: WlBuffer,
    /// The desktop does not read it.
    is_free: bool,
    painted: Option<Marks>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Life {
    Shown,
    /// Emptied, and waiting for the desktop to have drawn it so.
    Leaving,
    Gone,
}

pub struct Sheet {
    index: usize,
    pub surface: WlSurface,
    layer: ZwlrLayerSurfaceV1,
    /// Without it the sheet has the size of its buffer, which is right on a
    /// screen of scale 1.
    viewport: Option<WpViewport>,
    ground: Option<Arc<RgbaImage>>,
    shm: WlShm,
    /// In pixels. Known from the picture, or once the desktop gives the size.
    size: (u32, u32),
    has_size: bool,
    buffers: Vec<Buffer>,
    wanted: Marks,
    shown: Option<Marks>,
    /// Where it has to go, once the desktop has drawn it where it is.
    next: Option<Part>,
    /// The desktop has not drawn the last picture yet.
    is_waiting: bool,
    life: Life,
}

impl Sheet {
    pub fn new(
        index: usize,
        surface: WlSurface,
        layer: ZwlrLayerSurfaceV1,
        viewport: Option<WpViewport>,
        shm: WlShm,
        ground: Option<Arc<RgbaImage>>,
        marks: Marks,
    ) -> Self {
        Self {
            index,
            surface,
            layer,
            viewport,
            size: ground.as_ref().map_or((0, 0), |ground| ground.dimensions()),
            ground,
            shm,
            has_size: false,
            buffers: Vec::new(),
            wanted: marks,
            shown: None,
            next: None,
            is_waiting: false,
            life: Life::Shown,
        }
    }

    /// The desktop says how large the sheet is, in points. `scale` is for a
    /// sheet without a ground, which can have any number of pixels.
    pub fn resize(&mut self, serial: u32, points: (u32, u32), scale: u32) {
        self.layer.ack_configure(serial);
        if self.ground.is_none() {
            let size = (points.0 * scale, points.1 * scale);
            if size != self.size {
                self.size = size;
                self.buffers.clear();
                self.shown = None;
            }
        }
        if let Some(viewport) = &self.viewport
            && points.0 > 0
            && points.1 > 0
        {
            viewport.set_destination(points.0 as i32, points.1 as i32);
        }
        self.has_size = self.size.0 > 0 && self.size.1 > 0;
    }

    /// Takes effect with the next picture.
    pub fn touch(&mut self, compositor: &WlCompositor, queue: &QueueHandle<Handler>, touch: Touch) {
        if self.life != Life::Shown {
            return;
        }
        let Touch::Only(area) = touch else {
            self.surface.set_input_region(None);
            return;
        };
        let region = compositor.create_region(queue, ());
        let [x, y, width, height] =
            [area.x, area.y, area.width, area.height].map(|value| value as i32);
        region.add(x, y, width, height);
        self.surface.set_input_region(Some(&region));
        region.destroy();
    }

    pub fn show(&mut self, marks: Marks) {
        self.wanted = marks;
    }

    pub fn put(&mut self, part: Part) {
        self.next = Some(part);
    }

    pub fn is_gone(&self) -> bool {
        self.life == Life::Gone
    }

    /// The desktop has drawn what the sheet shows.
    pub fn drawn(&mut self) {
        self.is_waiting = false;
        if self.life == Life::Leaving {
            self.close();
        }
    }

    pub fn free(&mut self, buffer: &WlBuffer) {
        for own in &mut self.buffers {
            own.is_free |= own.buffer == *buffer;
        }
    }

    /// Empties the sheet, then closes it: a desktop that makes its surfaces
    /// fade out would otherwise show it for some time more, in the next
    /// capture too.
    pub fn lift(&mut self, blank: Option<&WlBuffer>, queue: &QueueHandle<Handler>) {
        if self.life != Life::Shown {
            return;
        }
        // Not stretched over the screen, one pixel would be enough to empty it.
        let blank = blank.filter(|_| self.viewport.is_some() && self.shown.is_some());
        let Some(blank) = blank else {
            self.close();
            return;
        };
        self.surface.attach(Some(blank), 0, 0);
        self.surface.damage_buffer(0, 0, i32::MAX, i32::MAX);
        self.surface.frame(queue, self.index);
        self.surface.commit();
        self.life = Life::Leaving;
    }

    pub fn close(&mut self) {
        if self.life == Life::Gone {
            return;
        }
        self.life = Life::Gone;
        if let Some(viewport) = &self.viewport {
            viewport.destroy();
        }
        self.layer.destroy();
        self.surface.destroy();
        for buffer in self.buffers.drain(..) {
            buffer.buffer.destroy();
        }
    }

    /// Paints what changed, when the desktop is ready for it.
    pub fn draw(&mut self, queue: &QueueHandle<Handler>) -> io::Result<()> {
        if self.life != Life::Shown || self.is_waiting || !self.has_size {
            return Ok(());
        }
        let (width, height) = self.size;
        let since = |marks: &Option<Marks>| match marks {
            Some(marks) => changed(marks, &self.wanted, height),
            None => 0..height,
        };
        let next = self.next.take();
        if let Some(part) = next {
            super::put(&self.layer, part);
        }
        let damaged = since(&self.shown);
        if damaged.is_empty() {
            if next.is_some() {
                self.surface.frame(queue, self.index);
                self.surface.commit();
                self.is_waiting = true;
            }
            return Ok(());
        }
        while self.buffers.len() < 2 {
            let buffer = self.buffer(queue)?;
            self.buffers.push(buffer);
        }
        let Some(buffer) = self.buffers.iter_mut().find(|buffer| buffer.is_free) else {
            // Its new place, if any, comes with the picture.
            return Ok(());
        };
        let rows = since(&buffer.painted);
        let start = u64::from(rows.start) * u64::from(width) * 4;
        let pixels = paint(self.ground.as_deref(), width, &self.wanted, rows);
        // Unknown until the write is whole.
        buffer.painted = None;
        buffer.file.write_all_at(&pixels, start)?;
        buffer.painted = Some(self.wanted.clone());
        buffer.is_free = false;

        self.surface.attach(Some(&buffer.buffer), 0, 0);
        let (top, rows) = (damaged.start as i32, damaged.len() as i32);
        self.surface.damage_buffer(0, top, width as i32, rows);
        self.surface.frame(queue, self.index);
        self.surface.commit();
        self.is_waiting = true;
        self.shown = Some(self.wanted.clone());
        Ok(())
    }

    fn buffer(&self, queue: &QueueHandle<Handler>) -> io::Result<Buffer> {
        let format = if self.ground.is_some() {
            Format::Xrgb8888
        } else {
            Format::Argb8888
        };
        let (file, buffer) = shared(&self.shm, self.size, format, queue)?;
        Ok(Buffer {
            file,
            buffer,
            is_free: true,
            painted: None,
        })
    }
}

/// Memory that the desktop reads too. It has no name: nothing of the screen
/// can stay behind.
pub fn shared(
    shm: &WlShm,
    (width, height): (u32, u32),
    format: Format,
    queue: &QueueHandle<Handler>,
) -> io::Result<(File, WlBuffer)> {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let folder = std::env::var_os("XDG_RUNTIME_DIR").ok_or(io::ErrorKind::NotFound)?;
    let number = COUNT.fetch_add(1, Ordering::Relaxed);
    let path = PathBuf::from(folder).join(format!("photogenic-{}-{number}", std::process::id()));
    let file = File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    std::fs::remove_file(&path)?;
    let bytes =
        i32::try_from(u64::from(width) * u64::from(height) * 4).map_err(io::Error::other)?;
    file.set_len(bytes as u64)?;
    let pool = shm.create_pool(file.as_fd(), bytes, queue, ());
    let stride = width as i32 * 4;
    let buffer = pool.create_buffer(0, width as i32, height as i32, stride, format, queue, ());
    pool.destroy();
    Ok((file, buffer))
}
