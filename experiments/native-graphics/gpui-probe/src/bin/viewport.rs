// Disposable owned-camera integration. File copies are deliberately measured, not zero-copy.
use gpui::{div, img, point, prelude::*, px, rgb, size, App, Application, Bounds, Context, MouseButton, Point, Pixels, RenderImage, Window, WindowBounds, WindowOptions};
use std::{fs, io::{BufRead, BufReader, Write}, path::PathBuf, process::{Child, ChildStdin, Command, Stdio}, sync::{Arc, Mutex}, thread, time::{Duration, Instant}};

#[derive(Default, Clone)]
struct DisplayState { selected: String, simulation_seconds: f64, paused: bool, connected: bool }

struct Renderer {
    child: Child,
    input: ChildStdin,
    events: Arc<Mutex<DisplayState>>,
}
impl Renderer {
    fn send(&mut self, command: &str) {
        println!("UI_COMMAND {command}");
        if let Err(error) = writeln!(self.input, "{command}") { eprintln!("COMMAND_FAILED {error}"); }
    }
}
impl Drop for Renderer {
    fn drop(&mut self) {
        let _ = writeln!(self.input, "quit");
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match self.child.try_wait() {
                Ok(Some(status)) => { println!("HELPER_EXIT {status}"); break; },
                _ if Instant::now() >= deadline => { let _ = self.child.kill(); println!("HELPER_FORCED_EXIT {:?}", self.child.wait()); break; },
                _ => thread::sleep(Duration::from_millis(25)),
            }
        }
    }
}
struct Viewport {
    renderer: Renderer,
    frame_path: PathBuf,
    image: Option<Arc<RenderImage>>,
    sequence: u64,
    dimensions: (u32, u32),
    last_poll: Instant,
    last_log: Instant,
    started: Instant,
    displayed: u64,
    skipped: u64,
    prepare_ms: f64,
    drag: Option<Point<Pixels>>,
    dragged: bool,
    pan_mode: bool,
    state: DisplayState,
    origin: Point<Pixels>,
    view_size: gpui::Size<Pixels>,
}
impl Viewport {
    fn read_frame(&mut self, window: &mut Window) {
        if self.last_poll.elapsed() < Duration::from_millis(30) { return; }
        self.last_poll = Instant::now();
        let started = Instant::now();
        let Ok(bytes) = fs::read(&self.frame_path) else { return; };
        if bytes.len() < 32 || &bytes[..8] != b"ROSMFRM1" { return; }
        let sequence = u64::from_le_bytes(bytes[8..16].try_into().unwrap());
        if sequence <= self.sequence { return; }
        let width = u32::from_le_bytes(bytes[16..20].try_into().unwrap());
        let height = u32::from_le_bytes(bytes[20..24].try_into().unwrap());
        if width == 0 || height == 0 || width > 1280 || height > 960 || bytes.len() != 32 + width as usize * height as usize * 4 { return; }
        let pixels = image::RgbaImage::from_raw(width, height, bytes[32..].to_vec()).unwrap();
        // RenderImage expects BGRA even though image::Frame's container is named RgbaImage.
        let next = Arc::new(RenderImage::new(vec![image::Frame::new(pixels)]));
        if let Some(previous) = self.image.replace(next) { let _ = window.drop_image(previous); }
        if self.sequence != 0 { self.skipped += sequence.saturating_sub(self.sequence + 1); }
        self.sequence = sequence;
        self.displayed += 1;
        self.prepare_ms += started.elapsed().as_secs_f64() * 1000.;
    }
    fn command(&mut self, command: &str, cx: &mut Context<Self>) { self.renderer.send(command); cx.notify(); }
}
impl Render for Viewport {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.origin = point(px(16.), px(106.));
        let available = window.viewport_size();
        self.view_size = size((available.width - px(32.)).max(px(240.)), (available.height - px(154.)).max(px(160.)));
        let width = f32::from(self.view_size.width); let height = f32::from(self.view_size.height);
        let scale = (1024. / width).min(768. / height).min(1.);
        let desired = ((width * scale).round() as u32, (height * scale).round() as u32);
        if desired != self.dimensions { self.dimensions = desired; self.renderer.send(&format!("resize {} {}", desired.0, desired.1)); }
        self.read_frame(window);
        self.state = self.renderer.events.lock().unwrap().clone();
        if self.last_log.elapsed() >= Duration::from_secs(1) {
            println!("UI_STATS elapsed_s={:.3} displayed={} sequence={} skipped={} mean_read_prepare_ms={:.3} live_images=1", self.started.elapsed().as_secs_f64(), self.displayed, self.sequence, self.skipped, self.prepare_ms / self.displayed.max(1) as f64);
            self.last_log = Instant::now();
        }
        window.request_animation_frame();
        let mut scene = div().id("owned-viewport").absolute().left(self.origin.x).top(self.origin.y).w(self.view_size.width).h(self.view_size.height).bg(rgb(0x090d12)).overflow_hidden()
            .on_mouse_down(MouseButton::Left, cx.listener(|view, event: &gpui::MouseDownEvent, _, _| { view.drag=Some(event.position); view.dragged=false; }))
            .on_mouse_move(cx.listener(|view, event: &gpui::MouseMoveEvent, _, cx| {
                if event.pressed_button != Some(MouseButton::Left) { view.drag = None; return; }
                if let Some(previous) = view.drag.replace(event.position) {
                    let delta = event.position - previous;
                    let dx = f32::from(delta.x); let dy = f32::from(delta.y);
                    if dx.abs() + dy.abs() > 0.5 { view.dragged=true; let operation=if view.pan_mode || event.modifiers.shift {"pan"} else {"orbit"}; view.command(&format!("{operation} {dx} {dy}"),cx); }
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|view, event: &gpui::MouseUpEvent, _, cx| {
                if !view.dragged {
                    let p=event.position-view.origin;
                    view.command(&format!("pick {} {}", f32::from(p.x)/f32::from(view.view_size.width),f32::from(p.y)/f32::from(view.view_size.height)),cx);
                }
                view.drag=None;
            }))
            .on_scroll_wheel(cx.listener(|view, event: &gpui::ScrollWheelEvent, _, cx| { view.command(&format!("zoom {}", f32::from(event.delta.pixel_delta(px(16.)).y) * 0.005),cx); }));
        if let Some(frame) = &self.image { scene=scene.child(img(frame.clone()).size_full().object_fit(gpui::ObjectFit::Fill)); }
        div().relative().size_full().bg(rgb(0x15191f)).text_color(rgb(0xe6edf3))
            .child(div().absolute().left_4().top_3().child("ROSM-2 · Owned native 3D camera"))
            .child(div().absolute().left_4().top(px(40.)).flex().gap_3()
                .child(div().id("camera-mode").p_2().bg(rgb(0x265e80)).cursor_pointer().child(if self.pan_mode {"Drag: Pan"} else {"Drag: Orbit"}).on_click(cx.listener(|view,_,_,cx| {view.pan_mode=!view.pan_mode; println!("UI_MODE pan={}",view.pan_mode); cx.notify();})))
                .child(div().id("zoom-in").p_2().bg(rgb(0x265e80)).cursor_pointer().child("Zoom in").on_click(cx.listener(|view,_,_,cx| view.command("zoom 0.4",cx))))
                .child(div().id("zoom-out").p_2().bg(rgb(0x265e80)).cursor_pointer().child("Zoom out").on_click(cx.listener(|view,_,_,cx| view.command("zoom -0.4",cx))))
                .child(div().id("pause-sim").p_2().bg(rgb(0x265e80)).cursor_pointer().child("Pause").on_click(cx.listener(|view,_,_,cx| view.command("pause",cx))))
                .child(div().id("resume-sim").p_2().bg(rgb(0x265e80)).cursor_pointer().child("Resume").on_click(cx.listener(|view,_,_,cx| view.command("resume",cx))))
                .child(div().id("reset-camera").p_2().bg(rgb(0x265e80)).cursor_pointer().child("Reset camera").on_click(cx.listener(|view,_,_,cx| view.command("reset",cx)))))
            .child(div().absolute().left_4().top(px(82.)).text_sm().child("Drag to orbit · Shift-drag to pan · Scroll to zoom · Click an object to select"))
            .child(scene)
            .child(div().absolute().left_4().bottom_3().text_sm().child(format!("{} · sim {:.3}s · {} · {} · frame {} · {}×{}", self.state.selected, self.state.simulation_seconds, if self.state.connected {"connected"} else {"waiting"}, if self.state.paused {"paused"} else {"running"}, self.sequence, self.dimensions.0,self.dimensions.1)))
    }
}
fn main() {
    let helper = std::env::var("ROSM_VIEWPORT_HELPER").expect("set ROSM_VIEWPORT_HELPER");
    let output = PathBuf::from(std::env::var("ROSM_VIEWPORT_OUTPUT").expect("set ROSM_VIEWPORT_OUTPUT"));
    fs::create_dir_all(&output).unwrap();
    let mut child = Command::new(helper).arg(output.join("latest.frame")).arg("300").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::from(fs::File::create(output.join("helper-stderr.log")).unwrap())).spawn().expect("start native rendering helper");
    let input = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let events = Arc::new(Mutex::new(DisplayState{selected:"No selection".into(),..Default::default()})); let shared = events.clone();
    let event_file=fs::File::create(output.join("helper-events.log")).unwrap();
    thread::spawn(move || { let mut file=event_file; for line in BufReader::new(stdout).lines().map_while(Result::ok) { let _=writeln!(file,"{line}"); if let Some((kind,payload))=line.split_once(' ') {
            if let Ok(value)=serde_json::from_str::<serde_json::Value>(payload) {
                let mut state=shared.lock().unwrap();
                if kind=="ROSM_PICK" { state.selected=if value["hit"].as_bool().unwrap_or(false) {value["entity"].as_str().unwrap_or("unknown").into()} else {"No selection".into()}; }
                if kind=="ROSM_STATE" { state.simulation_seconds=value["simulation_seconds"].as_f64().unwrap_or(0.); state.paused=value["paused"].as_bool().unwrap_or(false); state.connected=value["received"].as_bool().unwrap_or(false); }
            }
        } println!("HELPER {line}"); } });
    let renderer=Renderer{child,input,events};
    println!("VIEWPORT_START native_arch={} owned_visualization_camera=true",std::env::consts::ARCH);
    Application::new().run(move |cx: &mut App| {
        cx.on_window_closed(|cx| { if cx.windows().is_empty() {cx.quit();} }).detach();
        let bounds=Bounds::centered(None,size(px(920.),px(680.)),cx);
        cx.open_window(WindowOptions{window_bounds:Some(WindowBounds::Windowed(bounds)),titlebar:Some(gpui::TitlebarOptions{title:Some("ROSM-2 Owned 3D Probe".into()),..Default::default()}),..Default::default()},move |_,cx|cx.new(|_|Viewport{renderer,frame_path:output.join("latest.frame"),image:None,sequence:0,dimensions:(0,0),last_poll:Instant::now()-Duration::from_secs(1),last_log:Instant::now(),started:Instant::now(),displayed:0,skipped:0,prepare_ms:0.,drag:None,dragged:false,pan_mode:false,state:DisplayState::default(),origin:point(px(16.),px(106.)),view_size:size(px(888.),px(526.))})).unwrap();
        cx.activate(true);
    });
}
