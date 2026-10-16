// Disposable prerequisite probe; the owned 3D scene is a separate observation.
use gpui::{div, prelude::*, rgb, px, size, App, Application, Bounds, Context, Window, WindowBounds, WindowOptions};

struct Probe { clicks: usize }

impl Render for Probe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().bg(rgb(0x15191f)).text_color(rgb(0xe6edf3))
            .flex().flex_col().p_8().gap_4()
            .child("ROSM-2 · Native graphics probe")
            .child("GPUI 0.2.2 · Metal runtime shaders")
            .child("Toolchain prerequisite only. No simulation is connected yet.")
            .child(div().flex().gap_4()
                .child(div().w(px(120.)).h(px(100.)).bg(rgb(0xff0000)))
                .child(div().w(px(120.)).h(px(100.)).bg(rgb(0x0000ff))))
            .child(div().id("probe-control").p_3().bg(rgb(0x265e80)).cursor_pointer()
                .on_click(cx.listener(|view, _, _, cx| { view.clicks += 1; println!("CONTROL_CLICK {}", view.clicks); cx.notify(); }))
                .child(format!("Native control · {} clicks", self.clicks)))
    }
}

fn main() {
    println!("PROBE_START arch={} GPUI=0.2.2 runtime_shaders=true", std::env::consts::ARCH);
    Application::new().run(|cx: &mut App| {
        cx.on_window_closed(|cx| { if cx.windows().is_empty() { cx.quit(); } }).detach();
        let bounds = Bounds::centered(None, size(px(680.), px(400.)), cx);
        cx.open_window(WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(gpui::TitlebarOptions { title: Some("ROSM-2 Native Graphics Probe".into()), ..Default::default() }),
            ..Default::default()
        }, |_, cx| cx.new(|_| Probe { clicks: 0 })).unwrap();
        cx.activate(true);
        println!("WINDOW_OPENED");
    });
}
