//! Окно программы. Рисует процессор, без видеокарты: так Colert не будит игровые оверлеи, работает в любой
//! виртуальной машине и занимает меньше памяти. Кадр строится, только когда что-то изменилось.

use crate::ui::App;
use egui::{ViewportEvent, ViewportId, ViewportInfo};
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
use egui_winit::accesskit_winit;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy, OwnedDisplayHandle};
use winit::platform::run_on_demand::EventLoopExtRunOnDemand;
#[cfg(win)]
use winit::raw_window_handle::HasWindowHandle;
use winit::window::{Window, WindowId};

/// Чаще рисовать незачем: вертикальной синхронизации здесь нет, и анимация заняла бы всё ядро.
const FRAME: Duration = Duration::from_millis(16);

pub enum Event {
    Repaint(Instant),
    Reader(accesskit_winit::Event),
    /// Окно уничтожено, можно выходить.
    Gone,
}

impl From<accesskit_winit::Event> for Event {
    fn from(event: accesskit_winit::Event) -> Self {
        Event::Reader(event)
    }
}

/// Цикл событий можно создать один раз за жизнь программы, а окно открывают и закрывают много раз.
pub struct Screen {
    events: EventLoop<Event>,
}

impl Screen {
    pub fn new() -> Result<Self, String> {
        let events = EventLoop::with_user_event().build().map_err(|e| e.to_string())?;
        Ok(Self { events })
    }

    /// Показывает окно и ждёт, пока его закроют.
    pub fn show(&mut self, look: egui::ViewportBuilder, make: impl FnOnce(&egui::Context) -> App) -> Result<(), String> {
        let ctx = egui::Context::default();
        ctx.set_embed_viewports(true);
        ctx.options_mut(|o| o.max_passes = 2.try_into().expect("2"));
        let proxy = self.events.create_proxy();
        let waker = std::sync::Mutex::new(proxy.clone());
        ctx.set_request_repaint_callback(move |info| {
            let when = Instant::now() + info.delay.min(Duration::from_secs(86400));
            let _ = waker.lock().unwrap_or_else(|e| e.into_inner()).send_event(Event::Repaint(when));
        });
        let mut runner = Runner { ctx, proxy, look, make: Some(make), live: None, next: None, last: None, error: None };
        let done = self.events.run_app_on_demand(&mut runner).map_err(|e| e.to_string());
        match runner.error {
            Some(error) => Err(error),
            None => done,
        }
    }
}

struct Live {
    // Порядок важен: поверхность и буфер обмена должны исчезнуть раньше окна.
    surface: softbuffer::Surface<OwnedDisplayHandle, Rc<Window>>,
    input: egui_winit::State,
    window: Rc<Window>,
    info: ViewportInfo,
    painter: EguiSoftwareRender,
    app: App,
    shown: bool,
}

struct Runner<F> {
    ctx: egui::Context,
    proxy: EventLoopProxy<Event>,
    look: egui::ViewportBuilder,
    make: Option<F>,
    live: Option<Live>,
    /// Когда рисовать следующий кадр.
    next: Option<Instant>,
    last: Option<Instant>,
    error: Option<String>,
}

impl<F: FnOnce(&egui::Context) -> App> Runner<F> {
    fn open(&mut self, events: &ActiveEventLoop) -> Result<(), String> {
        let Some(make) = self.make.take() else { return Ok(()) };
        // Окно появится вместе с первым кадром, а до того оно было бы белым.
        let look = self.look.clone().with_visible(false);
        let window = Rc::new(egui_winit::create_window(&self.ctx, events, &look).map_err(|e| e.to_string())?);
        if let Some(monitor) = window.current_monitor().or(window.primary_monitor()) {
            let (screen, size, corner) = (monitor.size(), window.outer_size(), monitor.position());
            let middle = |all: u32, own: u32| all.saturating_sub(own) as i32 / 2;
            window.set_outer_position(winit::dpi::PhysicalPosition::new(
                corner.x + middle(screen.width, size.width),
                corner.y + middle(screen.height, size.height),
            ));
        }
        let display = softbuffer::Context::new(events.owned_display_handle()).map_err(|e| e.to_string())?;
        let surface = softbuffer::Surface::new(&display, window.clone()).map_err(|e| e.to_string())?;
        let scale = window.scale_factor() as f32;
        let mut input = egui_winit::State::new(self.ctx.clone(), ViewportId::ROOT, &window, Some(scale), window.theme(), None);
        input.init_accesskit(events, &window, self.proxy.clone());
        let app = make(&self.ctx);
        #[cfg(win)]
        if let Ok(handle) = window.window_handle() {
            if let winit::raw_window_handle::RawWindowHandle::Win32(handle) = handle.as_raw() {
                app.host.set_handle(handle.hwnd.get());
            }
        }
        let mut info = ViewportInfo::default();
        egui_winit::update_viewport_info(&mut info, &self.ctx, &window, true);
        let painter = EguiSoftwareRender::new(ColorFieldOrder::Bgra);
        self.live = Some(Live { surface, input, window, info, painter, app, shown: false });
        self.paint(events)
    }

    fn paint(&mut self, events: &ActiveEventLoop) -> Result<(), String> {
        let Some(live) = &mut self.live else { return Ok(()) };
        self.last = Some(Instant::now());
        self.next = None;
        egui_winit::update_viewport_info(&mut live.info, &self.ctx, &live.window, false);
        let mut raw = live.input.take_egui_input(&live.window);
        raw.viewports.insert(ViewportId::ROOT, live.info.clone());
        live.info.events.clear();
        let app = &mut live.app;
        let output = self.ctx.run(raw, |ctx| app.update(ctx));
        live.input.handle_platform_output(&live.window, output.platform_output);
        let mut paste = Vec::new();
        for view in output.viewport_output.into_values() {
            egui_winit::process_viewport_commands(&self.ctx, &mut live.info, view.commands, &live.window, &mut paste);
        }
        for action in paste {
            use egui_winit::ActionRequested::*;
            let event = match action {
                Cut => Some(egui::Event::Cut),
                Copy => Some(egui::Event::Copy),
                Paste => live.input.clipboard_text().map(|t| egui::Event::Paste(t.replace("\r\n", "\n"))),
                Screenshot(_) => None,
            };
            live.input.egui_input_mut().events.extend(event);
        }
        let shapes = self.ctx.tessellate(output.shapes, output.pixels_per_point);
        let size = live.window.inner_size();
        // У свёрнутого окна нулевой размер, но новые текстуры всё равно надо принять.
        let (width, height) = (size.width.max(1), size.height.max(1));
        let side = |n| NonZeroU32::new(n).expect("max(1)");
        live.surface.resize(side(width), side(height)).map_err(|e| e.to_string())?;
        let mut buffer = live.surface.buffer_mut().map_err(|e| e.to_string())?;
        buffer.fill(0);
        let mut pixels = BufferMutRef::new(bytemuck::cast_slice_mut(&mut buffer), width as usize, height as usize);
        live.painter.render(&mut pixels, &shapes, &output.textures_delta, output.pixels_per_point);
        buffer.present().map_err(|e| e.to_string())?;
        if !std::mem::replace(&mut live.shown, true) {
            live.window.set_visible(true);
            live.window.focus_window();
        }
        if live.info.events.contains(&ViewportEvent::Close) {
            self.close(events);
        }
        Ok(())
    }

    /// Windows уничтожает окно, пока цикл ещё работает, поэтому выходим не сразу, а следующим событием.
    fn close(&mut self, events: &ActiveEventLoop) {
        let Some(mut live) = self.live.take() else { return };
        live.window.set_visible(false);
        live.app.closing();
        drop(live);
        if self.proxy.send_event(Event::Gone).is_err() {
            events.exit();
        }
    }

    fn plan(&mut self, when: Instant) {
        let when = self.last.map_or(when, |last| when.max(last + FRAME));
        self.next = Some(self.next.map_or(when, |next| next.min(when)));
    }

    fn check(&mut self, events: &ActiveEventLoop, result: Result<(), String>) {
        if let Err(error) = result {
            self.error = Some(error);
            self.close(events);
            events.exit();
        }
    }
}

impl<F: FnOnce(&egui::Context) -> App> ApplicationHandler<Event> for Runner<F> {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        let result = self.open(events);
        self.check(events, result);
    }

    fn user_event(&mut self, events: &ActiveEventLoop, event: Event) {
        match event {
            Event::Gone => events.exit(),
            Event::Repaint(when) => self.plan(when),
            Event::Reader(event) => {
                let Some(live) = &mut self.live else { return };
                match event.window_event {
                    accesskit_winit::WindowEvent::InitialTreeRequested => self.ctx.enable_accesskit(),
                    accesskit_winit::WindowEvent::ActionRequested(request) => live.input.on_accesskit_action_request(request),
                    accesskit_winit::WindowEvent::AccessibilityDeactivated => self.ctx.disable_accesskit(),
                }
                self.plan(Instant::now());
            }
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(live) = &mut self.live else { return };
        match event {
            WindowEvent::RedrawRequested => {
                let result = self.paint(events);
                return self.check(events, result);
            }
            WindowEvent::CloseRequested => return self.close(events),
            _ => {}
        }
        if live.input.on_window_event(&live.window, &event).repaint {
            self.plan(Instant::now());
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        let Some(live) = &self.live else { return };
        match self.next {
            Some(when) if when <= Instant::now() => {
                self.next = None;
                live.window.request_redraw();
                events.set_control_flow(ControlFlow::Wait);
            }
            Some(when) => events.set_control_flow(ControlFlow::WaitUntil(when)),
            None => events.set_control_flow(ControlFlow::Wait),
        }
    }
}
