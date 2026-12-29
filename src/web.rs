use crate::{Message, Proxy, Reader};
use anyhow::Result;
use lector_interactivo::{
    Book,
    protocol::{Body, Response, mime},
};
use std::{
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    sync::{Arc, Mutex, mpsc},
    thread,
};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::core::{HSTRING, Interface, PWSTR, w};
use wry::{WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};
pub type Active = Rc<RefCell<Option<Reader>>>;
const HOME: &str = "https://lector.localhost/index.html";

type Pending = (
    ICoreWebView2WebResourceRequestedEventArgs,
    ICoreWebView2Deferral,
);
pub type Resources = Rc<RefCell<(u64, HashMap<u64, Pending>)>>;
type Request = (u64, Arc<Book>, String, String, Option<String>);

#[cfg(debug_assertions)]
pub fn smoke_wheel(view: &WebView, delta: i64) {
    let args = serde_json::json!({"type":"mouseWheel","x":400,"y":350,"deltaX":0,"deltaY":delta});
    unsafe {
        view.webview()
            .CallDevToolsProtocolMethod(
                w!("Input.dispatchMouseEvent"),
                &HSTRING::from(args.to_string()),
                &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|result, _| result)),
            )
            .unwrap();
    }
}

fn local_resource(url: &str) -> Option<Response> {
    if let Some(name) = url.strip_prefix("https://lector.localhost/") {
        let data: &[u8] = match name {
            "index.html" => include_bytes!("reader/index.html"),
            "styles.css" => include_bytes!("reader/styles.css"),
            "index.js" => include_bytes!("reader/index.js"),
            _ => return Some(Response::error(404)),
        };
        return Some(Response {
            status: 200,
            headers: format!(
                "Content-Type: {}\r\nCache-Control: no-store\r\nContent-Security-Policy: frame-ancestors 'none'",
                mime(name)
            ),
            body: Some(Body::Bytes(data.to_vec())),
        });
    }
    None
}

fn reply(
    env: &ICoreWebView2Environment,
    args: &ICoreWebView2WebResourceRequestedEventArgs,
    res: Response,
) -> windows::core::Result<()> {
    let reason = wry::http::StatusCode::from_u16(res.status)
        .ok()
        .and_then(|status| status.canonical_reason())
        .unwrap_or("Error");
    let status = res.status.into();
    let headers = HSTRING::from(&res.headers);
    unsafe {
        let response = env.CreateWebResourceResponse(
            res.into_stream().as_ref(),
            status,
            &HSTRING::from(reason),
            &headers,
        )?;
        args.SetResponse(&response)
    }
}

pub fn complete(view: &WebView, resources: &Resources, id: u64, res: Response) {
    let pending = resources.borrow_mut().1.remove(&id);
    if let Some((args, deferral)) = pending {
        let _ = reply(&view.environment(), &args, res);
        let _ = unsafe { deferral.Complete() };
    }
}

pub fn build(
    window: &tao::window::Window,
    proxy: Proxy,
    active: Active,
    dir: std::path::PathBuf,
    _smoke: bool,
) -> Result<(WebView, Resources)> {
    let resources = Resources::default();
    let (queue, requests) = mpsc::channel::<Request>();
    let requests = Arc::new(Mutex::new(requests));
    for _ in 0..2 {
        let requests = requests.clone();
        let proxy = proxy.clone();
        thread::spawn(move || {
            loop {
                let item = requests.lock().unwrap().recv();
                let Ok((id, book, name, method, range)) = item else {
                    break;
                };
                #[cfg(debug_assertions)]
                if _smoke && name == "pages/pagina-004/index.html" {
                    thread::sleep(std::time::Duration::from_secs(3));
                }
                let res = book
                    .serve(&name, &method, range.as_deref())
                    .unwrap_or_else(|_| Response::error(500));
                if proxy.send_event(Message::Resource(id, res)).is_err() {
                    break;
                }
            }
        });
    }
    let mut ctx = wry::WebContext::new(Some(dir));
    let events = proxy.clone();
    let scripts = include_str!("reader/page.js");
    #[cfg(debug_assertions)]
    let scripts = if _smoke {
        concat!(
            include_str!("reader/page.js"),
            "\n",
            include_str!("../tests/page-smoke.js")
        )
    } else {
        scripts
    };
    let mut browser_args = String::from(
        "--disable-background-networking --disable-features=msEdgeSidebarV2 --force-webrtc-ip-handling-policy=disable_non_proxied_udp --disable-dns-prefetch --host-resolver-rules=\"MAP * ~NOTFOUND\"",
    );
    if std::env::args_os().any(|arg| arg == "--force-renderer-accessibility") {
        browser_args.push_str(" --force-renderer-accessibility");
    }
    let view = WebViewBuilder::new_with_web_context(&mut ctx)
        .with_incognito(true)
        .with_devtools(false)
        .with_general_autofill_enabled(false)
        .with_browser_accelerator_keys(false)
        .with_default_context_menus(false)
        .with_additional_browser_args(browser_args)
        .with_permission_handler(|_| wry::PermissionResponse::Deny)
        .with_download_started_handler(|_, _| false)
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
        .with_navigation_handler(|s| s == HOME)
        .with_initialization_script_for_main_only(scripts, false)
        .with_ipc_handler(move |req| {
            if req.uri() == HOME
                && req.body().len() < 512 * 1024
                && let Ok((cmd, v)) =
                    serde_json::from_str::<(String, serde_json::Value)>(req.body())
            {
                let _ = events.send_event(Message::Ui(cmd, v));
            }
        })
        .build(window)?;
    let core = view.webview();
    let env = view.environment();
    let mut token = 0;
    // Interceptar todas las solicitudes, incluidos recursos de marcos secundarios.
    unsafe {
        core.Settings()?.SetAreDefaultScriptDialogsEnabled(false)?;
        core.cast::<ICoreWebView2_22>()?
            .AddWebResourceRequestedFilterWithRequestSourceKinds(
                w!("*"),
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
            )?;
        let pages = active.clone();
        core.add_FrameNavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut url = PWSTR::null();
                    args.Uri(&mut url)?;
                    let url = take_pwstr(url);
                    let allowed = pages.borrow().as_ref().is_some_and(|r| {
                        url.strip_prefix(&r.origin)
                            .and_then(|s| s.strip_prefix('/'))
                            .is_some_and(|s| {
                                r.book
                                    .manifest
                                    .pages
                                    .iter()
                                    .any(|p| p.path == s.split(['?', '#']).next().unwrap())
                            })
                    });
                    args.SetCancel(!allowed)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
        let pending = resources.clone();
        let activity = proxy.clone();
        core.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let req = args.Request()?;
                let mut s = PWSTR::null();
                req.Uri(&mut s)?;
                let url = take_pwstr(s);
                req.Method(&mut s)?;
                let method = take_pwstr(s);
                let range = req
                    .Headers()?
                    .GetHeader(w!("Range"), &mut s)
                    .ok()
                    .map(|_| take_pwstr(s));
                if let Some(res) = local_resource(&url) {
                    return reply(&env, &args, res);
                }
                let book_request = active.borrow().as_ref().and_then(|reader| {
                    let path = url.strip_prefix(&reader.origin)?.strip_prefix('/')?;
                    let name = path.split(['?', '#']).next()?;
                    Some((reader.book.clone(), name.to_owned()))
                });
                let Some((book, name)) = book_request else {
                    return reply(&env, &args, Response::error(403));
                };
                let mut pending = pending.borrow_mut();
                let id = pending.0;
                pending.0 += 1;
                // La descompresión y las lecturas del ZIP se completan fuera del hilo de la ventana.
                let deferral = args.GetDeferral()?;
                if pending.1.is_empty() {
                    let _ = activity.send_event(Message::ResourcesLoading(true));
                }
                if queue.send((id, book, name, method, range)).is_err() {
                    if pending.1.is_empty() {
                        let _ = activity.send_event(Message::ResourcesLoading(false));
                    }
                    let result = reply(&env, &args, Response::error(500));
                    deferral.Complete()?;
                    return result;
                }
                pending.1.insert(id, (args, deferral));
                Ok(())
            })),
            &mut token,
        )?;
        core.add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(move |_, _| {
                let _ = proxy.send_event(Message::Crash);
                Ok(())
            })),
            &mut token,
        )?;
    }
    view.load_url(HOME)?;
    Ok((view, resources))
}
