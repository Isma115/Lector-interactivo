#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod agents;
mod reader;
mod web;
use anyhow::{Context, Result, ensure};
use lector_interactivo::{Book, project};
use muda::{Menu, MenuEvent, MenuItem, Submenu};
use reader::Reader;
use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult};
use serde_json::{Value, json};
use std::{
    fs,
    io::Read,
    path::PathBuf,
    sync::Arc,
    thread,
    time::{Duration, Instant, SystemTime},
};
use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    platform::windows::WindowExtWindows,
    window::{Window, WindowBuilder},
};

type Proxy = EventLoopProxy<Message>;
type Loaded = (Book, Option<PathBuf>, bool);
enum Message {
    Ui(String, Value),
    Crash,
    Loaded(Box<Result<(Loaded, usize)>>),
    Exported(Result<u64>),
    Providers(u64, Value),
    ResourcesLoading(bool),
    Resource(u64, lector_interactivo::protocol::Response),
    Agent(Value),
}
struct App {
    window: Window,
    view: wry::WebView,
    resources: web::Resources,
    proxy: Proxy,
    _menu: Menu,
    files: Submenu,
    toggle: MenuItem,
    active: web::Active,
    progress: PathBuf,
    viewport: i64,
    busy: bool,
    quitting: bool,
    closing: bool,
    phase: &'static str,
    root: Option<PathBuf>,
    copied: bool,
    stale: bool,
    providers: Value,
    detection: u64,
    detecting: bool,
    issue: Option<String>,
    chat: agents::Chat,
    live_at: Option<Instant>,
    live_stamp: Option<(u64, Option<SystemTime>)>,
    input: Option<PathBuf>,
    #[cfg(debug_assertions)]
    smoke: bool,
}
fn display(path: &std::path::Path) -> String {
    path.to_string_lossy().trim_start_matches(r"\\?\").into()
}
impl App {
    fn paint(&self, data: Value) {
        if let Err(e) = self
            .view
            .evaluate_script(&format!("window.paint?.({data})"))
        {
            eprintln!("{e}")
        }
    }
    fn reader(&self) {
        let guard = self.active.borrow();
        match &*guard{
            Some(r)=>self.paint(json!({"reader":r.state(),"layout":r.layout()})),
            None=>self.paint(json!({"reader":{"status":"idle","book":null,"currentPageId":null,"targetPageId":null},"layout":null}))
        }
    }
    fn editor(&self) {
        let open = self.phase != "closed";
        self.files.set_enabled(!open && !self.busy);
        self.toggle
            .set_enabled(!self.busy && self.phase != "stopping");
        self.toggle.set_text(if open {
            "Volver a lectura"
        } else {
            "Modo edición"
        });
        let guard = self.active.borrow();
        let name = guard
            .as_ref()
            .filter(|_| self.root.is_some())
            .map(|r| &r.book.manifest.title);
        let copy = self
            .root
            .as_ref()
            .filter(|_| self.copied)
            .map(|p| display(p));
        let preview = if self.stale {
            "stale"
        } else if name.is_some() {
            "current"
        } else {
            "none"
        };
        self.paint(json!({"editor":{"phase":self.phase,"projectName":name,"copyPath":copy,"preview":preview,
            "providers":self.providers,"detecting":self.detecting,"issue":self.issue,"runId":self.chat.id,"turn":self.chat.selection}}))
    }
    fn confirm(&self, title: &str, detail: &str) -> bool {
        MessageDialog::new()
            .set_parent(&self.window)
            .set_title(title)
            .set_description(detail)
            .set_buttons(MessageButtons::OkCancel)
            .show()
            == MessageDialogResult::Ok
    }
    fn load(&mut self, phase: &'static str, f: impl FnOnce() -> Result<Loaded> + Send + 'static) {
        self.busy = true;
        if self.phase != "closed" {
            self.phase = phase;
            self.issue = None
        } else {
            self.paint(json!({"loading":true}))
        }
        self.editor();
        let proxy = self.proxy.clone();
        let anchor = self.active.borrow().as_ref().map(|r| r.page().id.clone());
        let progress = self.progress.clone();
        let same_project = self.root.is_some();
        thread::spawn(move || {
            let loaded = f().and_then(|data| {
                let (book, root, copied) = &data;
                let manifest = &book.manifest;
                let index = if root.is_some() {
                    anchor
                        .as_deref()
                        .filter(|_| *copied || same_project)
                        .and_then(|id| manifest.index(id))
                        .unwrap_or_else(|| manifest.index(&manifest.start_page).unwrap())
                } else {
                    manifest.resume(&progress)
                };
                book.copy_entry(&manifest.pages[index].path, None, &mut std::io::sink())?;
                Ok((data, index))
            });
            let _ = proxy.send_event(Message::Loaded(Box::new(loaded)));
        });
    }
    fn refresh(&mut self) {
        if let Some(path) = self.root.clone() {
            let copy = self.copied;
            self.load("refreshing", move || {
                Ok((project::preview(&path)?, Some(path), copy))
            });
        }
    }
    fn live_preview(&mut self) {
        let (Some(root), Some(rel)) = (self.root.clone(), self.chat.page_path.clone()) else {
            return;
        };
        let Ok(meta) = fs::metadata(root.join(&rel)) else {
            return;
        };
        if !meta.is_file() {
            return;
        }
        let stamp = (meta.len(), meta.modified().ok());
        let now = Instant::now();
        if self.live_stamp.as_ref() == Some(&stamp)
            || self
                .live_at
                .is_some_and(|t| now.duration_since(t) < Duration::from_millis(750))
        {
            return;
        }
        self.live_stamp = Some(stamp);
        self.live_at = Some(now);
        let Ok(file) = fs::File::open(root.join(&rel)) else {
            return;
        };
        let mut bytes = Vec::new();
        if file.take(512 * 1024).read_to_end(&mut bytes).is_err() || bytes.is_empty() {
            return;
        }
        self.paint(json!({"live":{"runId":self.chat.id,"path":rel,"code":String::from_utf8_lossy(&bytes)}}));
    }
    fn install(&mut self, (book, root, copy): Loaded, index: usize) {
        self.root = root;
        self.copied = copy;
        self.stale = false;
        self.active
            .replace(Some(Reader::new(Arc::new(book), index, self.viewport)));
        self.reader();
    }
    fn finish(&mut self, result: Result<()>) {
        self.busy = false;
        if self.phase != "closed" {
            if let Err(e) = result {
                if self.phase == "refreshing" {
                    self.stale = true
                }
                self.issue = Some(format!("{e:#}"));
            }
            self.phase = if self.root.is_some() {
                "idle"
            } else {
                "welcome"
            };
        } else if let Err(e) = result {
            self.reader();
            self.paint(json!({"error":format!("{e:#}")}));
        }
        self.editor();
    }
    fn close(&mut self, quit: bool) {
        if self.busy {
            self.quitting |= quit;
            return;
        }
        if self.chat.id.is_some() {
            if self.phase!="stopping" && !self.confirm("¿Cancelar el turno y salir de edición?","La cancelación puede dejar escrituras parciales en la carpeta. Se esperará al cierre del agente."){return}
            self.closing = true;
            self.quitting |= quit;
            self.chat.cancel();
            self.phase = "stopping";
            self.editor();
            return;
        }
        self.quitting |= quit;
        self.closing = false;
        if self.root.take().is_some() || quit {
            self.active.replace(None);
            self.reader()
        }
        self.chat = Default::default();
        self.stale = false;
        self.providers = json!([]);
        self.detecting = false;
        self.issue = None;
        self.phase = "closed";
        self.editor();
    }
    fn command(&mut self, cmd: &str, v: Value) -> Result<()> {
        let editing = self.phase != "closed";
        match cmd {
            "ready" => {
                self.reader();
                self.editor();
                if let Some(path) = self.input.take() {
                    self.load("opening", move || Ok((Book::open(&path)?, None, false)))
                }
            }
            "resize" | "goTo" | "height" | "wheel" | "scroll" | "seek" | "failed" => {
                if cmd == "resize" {
                    self.viewport = v.as_i64().unwrap_or(1).clamp(1, 100000)
                }
                let mut guard = self.active.borrow_mut();
                let Some(r) = guard.as_mut() else {
                    return Ok(());
                };
                if cmd == "goTo"
                    && let Err(e) = r.book.check()
                {
                    *guard = None;
                    drop(guard);
                    self.reader();
                    if self.root.is_some() {
                        self.stale = true;
                        self.editor()
                    }
                    return Err(e);
                }
                let changed = r.handle(cmd, &v);
                if cmd == "scroll" {
                    return Ok(());
                }
                let mut update = json!({
                    "layout":r.layout(), "relocate":matches!(cmd, "wheel" | "seek" | "goTo")
                });
                if changed {
                    r.save(&self.progress);
                    update["reader"] = r.state();
                }
                drop(guard);
                self.paint(update);
            }
            "send" if self.busy || self.phase != "idle" => {
                return Err(anyhow::anyhow!(
                    "El editor está ocupado. Vuelve a enviar la petición cuando termine."
                ));
            }
            _ if self.busy => {}
            "openBook" if !editing => {
                if let Some(p) = FileDialog::new()
                    .set_parent(&self.window)
                    .set_title("Abrir libro")
                    .add_filter("Libros interactivos", &["libi"])
                    .pick_file()
                {
                    self.load("opening", move || Ok((Book::open(&p)?, None, false)))
                }
            }
            "closeBook" if !editing => {
                self.active.replace(None);
                self.reader()
            }
            "toggle" if !editing => {
                self.phase = "welcome";
                let book = self.active.borrow().as_ref().map(|r| r.book.clone());
                if let Some(book) = book {
                    #[cfg(debug_assertions)]
                    let test_root = self
                        .smoke
                        .then(|| self.progress.parent().unwrap().to_owned());
                    self.load("opening", move || {
                        let docs = dirs::document_dir().context("No se encontró Documentos")?;
                        #[cfg(debug_assertions)]
                        let docs = test_root.unwrap_or(docs);
                        let path = project::editable_copy(&book, &docs)?;
                        let preview = project::preview(&path)
                            .with_context(|| format!("Copia guardada en {}", display(&path)))?;
                        Ok((preview, Some(path), true))
                    })
                } else {
                    self.editor()
                }
            }
            "toggle" | "close" if editing => self.close(false),
            "open" | "create" if self.phase == "welcome" => {
                let create = cmd == "create";
                let title = v.as_str().unwrap_or("").trim().to_owned();
                ensure!(!create || !title.is_empty(), "Escribe un título válido");
                if let Some(p) = FileDialog::new()
                    .set_parent(&self.window)
                    .set_title(if create {
                        "Seleccionar una carpeta vacía"
                    } else {
                        "Abrir carpeta de autoría"
                    })
                    .pick_folder()
                {
                    if self.active.borrow().is_some()
                        && !self.confirm(
                            "Cambiar libro",
                            "¿Cambiar del libro que estás leyendo a la carpeta de autoría?",
                        )
                    {
                        return Ok(());
                    }
                    self.load("opening", move || {
                        let path = if create {
                            project::create(&p, &title)?
                        } else {
                            project::directory(&p)?
                        };
                        Ok((project::preview(&path)?, Some(path), false))
                    });
                }
            }
            "refresh" if self.phase == "idle" => self.refresh(),
            "export" if self.phase == "idle" && !self.stale => {
                let title: String = self
                    .active
                    .borrow()
                    .as_ref()
                    .context("Sin libro")?
                    .book
                    .manifest
                    .title
                    .chars()
                    .filter(|c| c.is_alphanumeric() || " _-".contains(*c))
                    .take(80)
                    .collect();
                let name = if title.trim().is_empty() {
                    "libro"
                } else {
                    title.trim()
                };
                if let Some(out) = FileDialog::new()
                    .set_parent(&self.window)
                    .set_title("Exportar libro")
                    .set_file_name(format!("{name}.libi"))
                    .add_filter("Libros interactivos", &["libi"])
                    .save_file()
                {
                    let root = self.root.as_ref().unwrap();
                    ensure!(project::directory(root)? == *root, "La carpeta cambió");
                    let source = project::Source::inspect(root)?;
                    let list: Vec<_> = source
                        .entries()
                        .map(|(n, size)| format!("{n}  ({size} bytes)"))
                        .collect();
                    for (i, page) in list.chunks(20).enumerate() {
                        if !self.confirm(
                            &format!(
                                "Revisar exportación · Archivos {}–{} de {}",
                                i * 20 + 1,
                                i * 20 + page.len(),
                                list.len()
                            ),
                            &page.join("\n"),
                        ) {
                            return Ok(());
                        }
                    }
                    self.busy = true;
                    self.phase = "exporting";
                    self.issue = None;
                    self.editor();
                    let proxy = self.proxy.clone();
                    thread::spawn(move || {
                        let _ = proxy.send_event(Message::Exported(source.pack(&out)));
                    });
                }
            }
            "detect" if self.phase == "idle" && !self.detecting => {
                self.detection += 1;
                self.detecting = true;
                self.editor();
                #[cfg(debug_assertions)]
                if self.smoke {
                    let proxy = self.proxy.clone();
                    let id = self.detection;
                    thread::spawn(move || {
                        thread::sleep(std::time::Duration::from_secs(2));
                        let _ = proxy.send_event(Message::Providers(id, json!([
                            {"id":"codex","models":["prueba"],"available":true,"efforts":{"prueba":["high"]}}
                        ])));
                    });
                    return Ok(());
                }
                agents::detect(
                    self.proxy.clone(),
                    self.root.clone().unwrap(),
                    self.detection,
                );
            }
            "send" if self.phase == "idle" => {
                let guard = self.active.borrow();
                self.chat.start(
                    self.proxy.clone(),
                    self.root.clone().unwrap(),
                    &self.providers,
                    v,
                    guard.as_ref().map(Reader::page),
                    self.issue.as_deref(),
                )?;
                self.phase = "running";
                self.issue = None;
                self.editor();
            }
            "respond" if self.phase == "permission" => {
                self.chat.respond(&v)?;
                self.phase = "running";
                self.editor();
            }
            "cancel" if self.chat.id.as_ref().is_some_and(|id| v == *id) => {
                self.chat.cancel();
                self.phase = "stopping";
                self.editor();
            }
            _ => {}
        }
        Ok(())
    }
    fn event(&mut self, event: Message) {
        match event {
            Message::Ui(cmd, v) => {
                #[cfg(debug_assertions)]
                if self.smoke {
                    eprintln!("UI {cmd} {v}");
                    if cmd == "smokeWheel" {
                        web::smoke_wheel(&self.view, v.as_i64().unwrap());
                        return;
                    }
                    if cmd == "smokeResult" {
                        self.quitting = true;
                        if v != true {
                            std::process::exit(2)
                        }
                        return;
                    }
                    if cmd == "ready" {
                        let _ = self.view.evaluate_script(include_str!("../tests/smoke.js"));
                    }
                }
                if let Err(e) = self.command(&cmd, v) {
                    let key = if self.phase == "closed" {
                        "error"
                    } else {
                        "issue"
                    };
                    self.paint(json!({(key):format!("{e:#}")}));
                }
            }
            Message::Crash => {
                if let Some(r) = self.active.borrow_mut().as_mut() {
                    r.failed = true;
                }
                self.reader();
            }
            Message::Loaded(res) => {
                let result = res.map(|(data, index)| self.install(data, index));
                #[cfg(debug_assertions)]
                if self.smoke {
                    eprintln!("Carga: {result:?}");
                }
                self.finish(result);
            }
            Message::Exported(res) => self.finish(res.map(|_| ())),
            Message::Providers(id, providers) => {
                if self.detecting && id == self.detection {
                    self.detecting = false;
                    self.providers = providers;
                    self.editor();
                }
            }
            Message::ResourcesLoading(active) => self.paint(json!({"resourcesLoading":active})),
            Message::Resource(id, response) => {
                web::complete(&self.view, &self.resources, id, response);
                if self.resources.borrow().1.is_empty() {
                    self.paint(json!({"resourcesLoading":false}));
                }
            }
            Message::Agent(e) => {
                if e["runId"] != self.chat.id.as_deref().unwrap_or("") {
                    return;
                }
                if e["type"] == "end" {
                    self.live_at = None;
                    self.live_stamp = None;
                    self.chat.finish(&e);
                    self.paint(json!({"event":e}));
                    if self.closing {
                        self.close(self.quitting)
                    } else {
                        self.refresh();
                        self.issue = e["message"].as_str().map(str::to_owned);
                    }
                } else if self.phase != "stopping" {
                    self.chat.record(&e);
                    if e["type"] == "permission" {
                        self.phase = "permission";
                        self.editor()
                    }
                    if e["type"] == "permissionResolved" {
                        self.phase = "running";
                        self.editor();
                        return;
                    }
                    if matches!(e["type"].as_str(), Some("delta" | "activity")) {
                        self.live_preview();
                    }
                    self.paint(json!({"event":e}));
                }
            }
        }
    }
}

fn run() -> Result<()> {
    let events = EventLoopBuilder::<Message>::with_user_event().build();
    let proxy = events.create_proxy();
    let mut args = std::env::args_os().skip(1);
    let mut input = None;
    let mut data = dirs::data_dir()
        .context("Falta AppData")?
        .join("LectorInteractivo");
    let smoke = cfg!(debug_assertions) && std::env::args_os().any(|a| a == "--smoke");
    for a in &mut args {
        if let Some(p) = a.to_string_lossy().strip_prefix("--user-data-dir=") {
            data = PathBuf::from(p)
        } else if !a.to_string_lossy().starts_with("--") {
            input = Some(PathBuf::from(a))
        }
    }
    let test_dir = if smoke {
        Some(tempfile::TempDir::new()?)
    } else {
        None
    };
    if let Some(dir) = &test_dir {
        data = dir.path().to_path_buf();
    }
    let window = WindowBuilder::new()
        .with_title("Lector interactivo")
        .with_inner_size(tao::dpi::LogicalSize::new(1100., 800.))
        .with_visible(!smoke)
        .with_maximized(!smoke)
        .build(&events)?;
    let menu = Menu::new();
    let files = Submenu::new("Archivo", true);
    files.append(&MenuItem::with_id(
        "openBook",
        "Abrir libro…\tCtrl+O",
        true,
        None,
    ))?;
    files.append(&MenuItem::with_id("closeBook", "Cerrar libro", true, None))?;
    let toggle = MenuItem::with_id("toggle", "Modo edición", true, None);
    menu.append_items(&[&files, &toggle])?;
    unsafe { menu.init_for_hwnd(window.hwnd())? }
    let commands = proxy.clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |e| {
        let _ = commands.send_event(Message::Ui(e.id.0, Value::Null));
    })));
    let active = web::Active::default();
    let (view, resources) = web::build(
        &window,
        proxy.clone(),
        active.clone(),
        data.join("WebView2"),
        smoke,
    )?;
    if smoke {
        thread::spawn(|| {
            thread::sleep(std::time::Duration::from_secs(90));
            eprintln!("Tiempo de prueba agotado");
            std::process::exit(3)
        });
    }
    let mut app = App {
        window,
        view,
        resources,
        proxy,
        _menu: menu,
        files,
        toggle,
        active,
        progress: data.join("progress"),
        viewport: 700,
        busy: false,
        closing: false,
        quitting: false,
        phase: "closed",
        root: None,
        copied: false,
        stale: false,
        providers: json!([]),
        detection: 0,
        detecting: false,
        issue: None,
        chat: Default::default(),
        live_at: None,
        live_stamp: None,
        input,
        #[cfg(debug_assertions)]
        smoke,
    };
    events.run(move |event, _, flow| {
        let _ = &test_dir;
        *flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(msg) => app.event(msg),
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => app.close(true),
            _ => {}
        }
        if app.quitting && !app.busy && app.chat.id.is_none() {
            app.active.replace(None);
            *flow = ControlFlow::Exit;
        }
    });
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e:#}");
        if !cfg!(debug_assertions) {
            MessageDialog::new()
                .set_title("No se pudo iniciar el lector")
                .set_description(format!("{e:#}"))
                .show();
        }
        std::process::exit(1)
    }
}
