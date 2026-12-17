//! A transparent surface above the EGL video. Buttons are composited by Wayland and never
//! enter mpv's subtitle atlas. Rasterize off the UI and video threads, only on changes.
use super::*;
use std::io::Write;
use std::os::fd::AsFd;
use wayland_client::globals::GlobalList;
use wayland_client::protocol::{wl_buffer::WlBuffer, wl_shm::{Format, WlShm}, wl_shm_pool::WlShmPool};

ignore_events!(WlShm, WlShmPool, WlBuffer);

pub(super) struct Overlay {
    tx: Option<Sender<Option<String>>>,
    last: Option<String>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl Overlay {
    pub(super) fn new(globals: &GlobalList, qh: &QueueHandle<State>, conn: &Connection,
        compositor: &WlCompositor, subs: &WlSubcompositor, video: &WlSurface) -> Option<Self> {
        let shm: WlShm = globals.bind(qh, 1..=1, ()).ok()?;
        let manager: WpViewporter = globals.bind(qh, 1..=1, ()).ok()?;
        let surface = compositor.create_surface(qh, ());
        let viewport = manager.get_viewport(&surface, qh, ());
        let sub = subs.get_subsurface(&surface, video, qh, ());
        sub.set_desync();
        let region = compositor.create_region(qh, ());
        surface.set_input_region(Some(&region));
        region.destroy();
        let (conn, qh) = (conn.clone(), qh.clone());
        let (tx, rx) = channel::<Option<String>>();
        let worker = std::thread::Builder::new().name("video-controls".into()).spawn(move || {
            let mut opts = resvg::usvg::Options::default();
            opts.fontdb_mut().load_system_fonts();
            opts.font_family = "DejaVu Sans".into();
            while let Ok(mut frame) = rx.recv() {
                for next in rx.try_iter() { frame = next; }
                if let Some(svg) = frame {
                    let Ok(tree) = resvg::usvg::Tree::from_str(&svg, &opts) else { continue };
                    let size = tree.size().to_int_size();
                    let (w, h) = (size.width() as i32, size.height() as i32);
                    viewport.set_destination(w, h);
                    let Some(mut pixels) = resvg::tiny_skia::Pixmap::new(size.width() * 2, size.height() * 2) else { continue };
                    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(2., 2.), &mut pixels.as_mut());
                    for pixel in pixels.data_mut().chunks_exact_mut(4) { pixel.swap(0, 2); }
                    let Ok(fd) = rustix::fs::memfd_create("gputube-controls", rustix::fs::MemfdFlags::CLOEXEC) else { continue };
                    let mut file = std::fs::File::from(fd);
                    if file.write_all(pixels.data()).is_err() { continue; }
                    let pool = shm.create_pool(file.as_fd(), pixels.data().len() as i32, &qh, ());
                    let buffer = pool.create_buffer(0, 2*w, 2*h, 8*w, Format::Argb8888, &qh, ());
                    pool.destroy();
                    surface.attach(Some(&buffer), 0, 0);
                    surface.damage(0, 0, w, h);
                    surface.commit();
                    // The compositor keeps its reference. Never reuse this frame's storage.
                    buffer.destroy();
                } else {
                    surface.attach(None, 0, 0);
                    surface.commit();
                }
                let _ = conn.flush();
            }
            viewport.destroy();
            manager.destroy();
            sub.destroy();
            surface.destroy();
            let _ = conn.flush();
        }).ok()?;
        Some(Self { tx: Some(tx), last: None, worker: Some(worker) })
    }

    pub(super) fn show(&mut self, frame: Option<String>) {
        if frame != self.last {
            self.last = frame.clone();
            if let Some(tx) = &self.tx { let _ = tx.send(frame); }
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.tx.take();
        if let Some(worker) = self.worker.take() { let _ = worker.join(); }
    }
}
