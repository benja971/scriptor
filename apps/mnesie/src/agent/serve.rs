//! Serveur local de l'app : ses fichiers, la Bibliothèque et les Envois.
//!
//! Il n'écoute que sur la boucle locale, et ne répond qu'au compte Linux qui l'a lancé. Une page web
//! ouverte sur ce PC peut quand même viser cette adresse : l'hôte demandé et l'origine sont
//! vérifiés.

use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
use axum::Router;
use axum::body::Body;
use axum::extract::{ConnectInfo, Json, Path, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use clap::Args;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tower::ServiceExt;
use tower_http::compression::CompressionLayer;
use tower_http::compression::predicate::{DefaultPredicate, NotForContentType, Predicate};
use tower_http::services::ServeFile;

use super::caller::Caller;
use super::entries::{Change, Wording};
use super::sends::Started;
use super::{
    account, assistants, autostart, background, descriptions, devices, dropped_files, entries,
    key_images, own_ai, pairing, print_json, removals, sends, sha256_bytes, transcriptions,
};
use crate::model::Download;

const DEFAULT_PORT: u16 = 8420;
const OTHER_ACCOUNT: &str = "Mnésie ne répond qu'au compte Linux qui l'a lancée sur ce PC. Lance-la depuis ton compte, sur un autre port.";
const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; img-src 'self' blob: data:; \
     base-uri 'none'; form-action 'self'; frame-ancestors 'none'";

const WORKER: &str = include_str!("../../../../packages/interface/sw.js");

/// Fichiers de `packages/interface/`, embarqués pour que l'app et le binaire restent accordés.
const APP_FILES: &[(&str, &str, &[u8])] = &[
    (
        "/",
        "text/html; charset=utf-8",
        include_bytes!("../../../../packages/interface/index.html"),
    ),
    (
        "/ai-page.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/ai-page.js"),
    ),
    (
        "/relay-page.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/relay-page.js"),
    ),
    (
        "/app.css",
        "text/css; charset=utf-8",
        include_bytes!("../../../../packages/interface/app.css"),
    ),
    (
        "/app.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/app.js"),
    ),
    (
        "/app-state.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/app-state.js"),
    ),
    (
        "/dates.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/dates.js"),
    ),
    (
        "/devices.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/devices.js"),
    ),
    (
        "/pairing.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/pairing.js"),
    ),
    (
        "/parts.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/parts.js"),
    ),
    (
        "/status.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/status.js"),
    ),
    (
        "/tidy.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/tidy.js"),
    ),
    (
        "/settings.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/settings.js"),
    ),
    (
        "/sends.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/sends.js"),
    ),
    (
        "/share-sheet.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/share-sheet.js"),
    ),
    (
        "/route.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/route.js"),
    ),
    (
        "/filters.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/filters.js"),
    ),
    (
        "/notes.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/notes.js"),
    ),
    (
        "/viewer.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/viewer.js"),
    ),
    (
        "/quick-actions.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/quick-actions.js"),
    ),
    (
        "/finder.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/finder.js"),
    ),
    (
        "/profile.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/profile.js"),
    ),
    (
        "/card.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/card.js"),
    ),
    (
        "/library.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/library.js"),
    ),
    (
        "/dom.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/dom.js"),
    ),
    (
        "/entry.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/entry.js"),
    ),
    (
        "/actions.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/actions.js"),
    ),
    (
        "/assistants.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/assistants.js"),
    ),
    (
        "/detail.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/detail.js"),
    ),
    (
        "/reread.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/reread.js"),
    ),
    (
        "/pictures.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/pictures.js"),
    ),
    (
        "/seek.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/seek.js"),
    ),
    (
        "/search.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/search.js"),
    ),
    (
        "/laptop.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/laptop.js"),
    ),
    (
        "/phone.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/phone.js"),
    ),
    (
        "/relay.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/relay.js"),
    ),
    (
        "/motion.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/motion.js"),
    ),
    (
        "/scan.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/scan.js"),
    ),
    (
        "/adder.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/adder.js"),
    ),
    (
        "/drop.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/drop.js"),
    ),
    (
        "/vendor/snowball.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../../../packages/interface/vendor/snowball.js"),
    ),
    (
        "/manifest.webmanifest",
        "application/manifest+json",
        include_bytes!("../../../../packages/interface/manifest.webmanifest"),
    ),
    (
        "/fonts/inter.woff2",
        "font/woff2",
        include_bytes!("../../../../packages/interface/fonts/inter.woff2"),
    ),
    (
        "/icons/favicon.svg",
        "image/svg+xml",
        include_bytes!("../../../../packages/interface/icons/favicon.svg"),
    ),
    (
        "/icons/icon.svg",
        "image/svg+xml",
        include_bytes!("../../../../packages/interface/icons/icon.svg"),
    ),
    (
        "/icons/mnesie.svg",
        "image/svg+xml",
        include_bytes!("../../../../packages/interface/icons/mnesie.svg"),
    ),
    (
        "/icons/icon-192.png",
        "image/png",
        include_bytes!("../../../../packages/interface/icons/icon-192.png"),
    ),
    (
        "/icons/icon-512.png",
        "image/png",
        include_bytes!("../../../../packages/interface/icons/icon-512.png"),
    ),
    (
        "/icons/maskable-512.png",
        "image/png",
        include_bytes!("../../../../packages/interface/icons/maskable-512.png"),
    ),
];

#[derive(Args)]
pub(super) struct ServeCommand {
    /// Port d'écoute, sur ce PC seulement. `0` en choisit un libre.
    #[arg(long, default_value_t = DEFAULT_PORT)]
    port: u16,
}

#[derive(Serialize)]
struct Listening {
    url: String,
}

struct ApiError(anyhow::Error);

impl<E: Into<anyhow::Error>> From<E> for ApiError {
    fn from(error: E) -> Self {
        Self(error.into())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = if super::is_not_found(&self.0) {
            StatusCode::NOT_FOUND
        } else {
            StatusCode::BAD_REQUEST
        };
        (
            status,
            Json(json!({"error": {"message": format!("{:#}", self.0)}})),
        )
            .into_response()
    }
}

type ApiResult = std::result::Result<Response, ApiError>;

#[derive(Deserialize)]
struct NewSend {
    url: String,
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    theme: Option<String>,
}

#[derive(Deserialize)]
struct AnnotationChange {
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    theme: Option<String>,
}

pub(super) fn run(command: &ServeCommand) -> Result<()> {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("starting the local server runtime")?
        .block_on(serve(command.port))
}

async fn serve(port: u16) -> Result<()> {
    let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port))
        .await
        .with_context(|| format!("listening on 127.0.0.1:{port}"))?;
    let address = listener
        .local_addr()
        .context("reading the local server address")?;
    print_json(&Listening {
        url: format!("http://localhost:{}", address.port()),
    })?;
    std::thread::spawn(descriptions::keep_up);
    let download = Arc::new(Download::default());
    let watched = Arc::clone(&download);
    std::thread::spawn(move || transcriptions::keep_up(&watched));
    std::thread::spawn(background::keep_syncing);
    std::thread::spawn(|| {
        if let Err(error) = dropped_files::remove_finished() {
            eprintln!("Anciens dépôts non effacés : {error:#}");
        }
    });
    let app = router(address, download)?.into_make_service_with_connect_info::<Caller>();
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            drop(tokio::signal::ctrl_c().await);
        })
        .await
        .context("serving the app")
}

fn router(address: SocketAddr, download: Arc<Download>) -> Result<Router> {
    let worker = mnesie_app_version::stamp(WORKER, |name| {
        let wanted = match name {
            "index.html" => "/".to_string(),
            name => format!("/{name}"),
        };
        APP_FILES
            .iter()
            .find(|(path, ..)| *path == wanted)
            .map(|&(.., content)| content)
            .context("missing from the embedded app")
    })?;
    let mut router = Router::new().route(
        "/sw.js",
        get(move |headers: HeaderMap| async move {
            cached(&headers, "text/javascript; charset=utf-8", worker.into())
        }),
    );
    for &(path, mime, content) in APP_FILES {
        router = router.route(
            path,
            get(move |headers: HeaderMap| async move { cached(&headers, mime, content.into()) }),
        );
    }
    Ok(router
        .route("/api/library", get(read_library))
        .route(
            "/api/entries/{entry_id}",
            put(annotate).delete(remove_entry),
        )
        .route("/api/entries/{entry_id}/restore", post(restore_entry))
        .route("/api/entries/{entry_id}/reread", post(reread_entry))
        .route("/api/details/{capture_id}", post(write_detail))
        .route("/api/sends", get(read_sends))
        .route("/api/sends", post(create_send))
        .route("/api/drops", post(add_dropped_files))
        .route("/api/sends/{job_id}/{position}", delete(forget_send))
        .route("/api/setup", get(read_setup))
        .route("/api/startup", put(change_startup))
        .route("/api/assistants", get(read_assistants))
        .route(
            "/api/assistants/{id}",
            put(connect_assistant).delete(disconnect_assistant),
        )
        .route("/api/relay", get(read_relay).put(change_relay))
        .route("/api/relay/check", post(check_relay))
        .route("/api/ai/describe", post(describe_missing))
        .route("/api/ai/documents", put(send_documents))
        .route("/api/ai", put(connect_ai).delete(unplug_ai))
        .route("/api/ai/check", post(check_ai))
        .route("/api/ai/restore", post(restore_ai))
        .route("/api/ai/local-models", get(read_local_models))
        .route("/api/devices", post(invite))
        .route("/api/devices/{name}", put(rename_device).delete(revoke))
        .with_state(download)
        .route("/api/thumbnails/{capture_id}", get(read_thumbnail))
        .route("/api/media/{capture_id}/{artifact_id}", get(read_media))
        .route("/api/key-images/{capture_id}", get(read_key_images))
        .route(
            "/api/key-images/{capture_id}/{artifact_id}",
            get(read_key_image),
        )
        .layer(
            CompressionLayer::new().compress_when(
                DefaultPredicate::new()
                    .and(NotForContentType::const_new("video/"))
                    .and(NotForContentType::const_new("font/")),
            ),
        )
        .layer(middleware::from_fn_with_state(address.port(), guard)))
}

/// Refuse les requêtes d'un autre compte ou d'une autre page web, puis pose les en-têtes communs.
async fn guard(
    State(port): State<u16>,
    ConnectInfo(caller): ConnectInfo<Caller>,
    request: Request,
    next: Next,
) -> Response {
    match caller {
        Caller::Owner => {}
        Caller::Stranger => return (StatusCode::FORBIDDEN, OTHER_ACCOUNT).into_response(),
    }
    if !is_allowed(request.headers(), request.method(), port) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    for (name, value) in [
        (header::CONTENT_SECURITY_POLICY, CONTENT_SECURITY_POLICY),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "no-referrer"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    headers.insert(
        "cross-origin-resource-policy",
        HeaderValue::from_static("same-origin"),
    );
    response
}

/// Une écriture doit prouver son origine ; une lecture ne doit pas en avoir d'autre.
fn is_allowed(headers: &HeaderMap, method: &Method, port: u16) -> bool {
    let hosts = [format!("localhost:{port}"), format!("127.0.0.1:{port}")];
    let is_local = |value: &str| hosts.iter().any(|host| host == value);
    let value = |name| headers.get(name).map(HeaderValue::to_str);
    let known_host = matches!(value(header::HOST), Some(Ok(host)) if is_local(host));
    let known_origin = match value(header::ORIGIN) {
        Some(Ok(origin)) => origin.strip_prefix("http://").is_some_and(is_local),
        Some(Err(_)) => false,
        None => matches!(*method, Method::GET | Method::HEAD),
    };
    known_host && known_origin
}

/// Réponse revalidée à chaque lecture : vide si le navigateur a déjà ce contenu.
fn cached(headers: &HeaderMap, mime: &'static str, content: Vec<u8>) -> Response {
    let tag = format!("W/\"{}\"", sha256_bytes(&content));
    let known = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value == tag);
    let caching = [
        (header::ETAG, tag),
        (header::CACHE_CONTROL, "no-cache".to_string()),
    ];
    if known {
        return (StatusCode::NOT_MODIFIED, caching).into_response();
    }
    (caching, [(header::CONTENT_TYPE, mime)], content).into_response()
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> std::result::Result<T, ApiError> {
    Ok(tokio::task::spawn_blocking(work)
        .await
        .context("running a local server task")??)
}

async fn read_library(headers: HeaderMap) -> ApiResult {
    let content = blocking(|| {
        serde_json::to_vec(&json!({
            "themes": crate::remote_derive::THEMES,
            "entries": entries::entries()?,
        }))
        .context("serializing the Library")
    })
    .await?;
    Ok(cached(&headers, "application/json", content))
}

/// Sur le PC, une note est écrite au clavier.
const fn written<'a>(note: Option<&'a str>, theme: Option<&'a str>) -> Change<'a> {
    Change {
        title: None,
        theme,
        note,
        wording: Wording::Written,
    }
}

async fn annotate(Path(entry_id): Path<String>, Json(change): Json<AnnotationChange>) -> ApiResult {
    blocking(move || {
        let change = written(change.note.as_deref(), change.theme.as_deref());
        entries::annotate(&entry_id, &change)
    })
    .await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn remove_entry(Path(entry_id): Path<String>) -> ApiResult {
    blocking(move || removals::remove(&entry_id)).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn restore_entry(Path(entry_id): Path<String>) -> ApiResult {
    blocking(move || removals::restore(&entry_id)).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn reread_entry(Path(entry_id): Path<String>) -> ApiResult {
    blocking(move || sends::read_again(&entry_id)).await?;
    Ok(StatusCode::ACCEPTED.into_response())
}

async fn read_sends(headers: HeaderMap) -> ApiResult {
    let content = blocking(|| {
        serde_json::to_vec(&json!({
            "sends": sends::shown()?,
            "details": sends::pending_details()?,
        }))
        .context("serializing Sends")
    })
    .await?;
    Ok(cached(&headers, "application/json", content))
}

async fn write_detail(Path(capture_id): Path<String>) -> ApiResult {
    blocking(move || sends::detail(&capture_id)).await?;
    Ok(StatusCode::ACCEPTED.into_response())
}

async fn create_send(Json(send): Json<NewSend>) -> ApiResult {
    let known = blocking(move || {
        let known = match sends::start(&send.url)? {
            Started::Known(entry_id) => Some(entry_id),
            Started::InProgress(_) => None,
        };
        if (send.note.is_some() || send.theme.is_some())
            && let Some(entry_id) = known
                .clone()
                .or_else(|| entries::entry_id_for_url(&send.url))
        {
            let change = written(send.note.as_deref(), send.theme.as_deref());
            entries::annotate_send(&entry_id, &change, None)?;
        }
        Ok(known)
    })
    .await?;
    Ok((StatusCode::ACCEPTED, Json(json!({"known_entry_id": known}))).into_response())
}

#[derive(Deserialize)]
struct Drop {
    id: String,
}

async fn add_dropped_files(Json(drop): Json<Drop>) -> ApiResult {
    let files = blocking(move || dropped_files::add(&drop.id)).await?;
    Ok((StatusCode::ACCEPTED, Json(json!({"files": files}))).into_response())
}

async fn forget_send(Path((job_id, position)): Path<(String, usize)>) -> ApiResult {
    blocking(move || sends::forget(&job_id, position)).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// Ce que l'app prépare toute seule, les appareils reliés et les réglages de ce PC.
async fn read_setup(State(download): State<Arc<Download>>, headers: HeaderMap) -> ApiResult {
    let content = blocking(move || {
        let devices = devices::overview()?;
        serde_json::to_vec(&json!({"setup": {
            "model": download.status()?,
            "relay": account::overview()?,
            "ai": own_ai::overview()?,
            "devices": devices.devices,
            "here": devices.here,
            "opens_with_session": autostart::opens_window()?,
        }}))
        .context("serializing the setup")
    })
    .await?;
    Ok(cached(&headers, "application/json", content))
}

#[derive(Deserialize)]
struct Startup {
    opens_with_session: bool,
}

async fn change_startup(Json(startup): Json<Startup>) -> ApiResult {
    blocking(move || autostart::open_window(startup.opens_with_session)).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// Les Agents à brancher, et leurs sessions.
async fn read_assistants(headers: HeaderMap) -> ApiResult {
    let content = blocking(|| {
        serde_json::to_vec(&json!({"assistants": assistants::overview()?}))
            .context("serializing the assistants")
    })
    .await?;
    Ok(cached(&headers, "application/json", content))
}

async fn connect_assistant(Path(id): Path<String>) -> ApiResult {
    blocking(move || assistants::connect(&id)).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn disconnect_assistant(Path(id): Path<String>) -> ApiResult {
    blocking(move || assistants::disconnect(&id)).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// Joint le relais : l'app le demande à part, pour ne pas attendre le réseau.
async fn read_relay() -> ApiResult {
    let health = blocking(account::health).await?;
    Ok(Json(json!({"health": health})).into_response())
}

async fn check_relay(Json(request): Json<account::Request>) -> ApiResult {
    let url = blocking(move || account::check(&request)).await?;
    Ok(Json(json!({"url": url})).into_response())
}

async fn change_relay(Json(request): Json<account::Request>) -> ApiResult {
    let is_old_erased = blocking(move || account::change(&request)).await?;
    Ok(Json(json!({"is_old_erased": is_old_erased})).into_response())
}

async fn check_ai(Json(request): Json<own_ai::Request>) -> ApiResult {
    let trial = blocking(move || own_ai::check(request)).await?;
    Ok(Json(trial).into_response())
}

async fn connect_ai(Json(request): Json<own_ai::Request>) -> ApiResult {
    blocking(move || own_ai::connect(request)).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn send_documents(Json(documents): Json<own_ai::DocumentsChoice>) -> ApiResult {
    blocking(move || own_ai::send_documents(&documents)).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn describe_missing(Json(asked): Json<own_ai::ToDescribe>) -> ApiResult {
    blocking(move || own_ai::describe(asked)).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn unplug_ai() -> ApiResult {
    blocking(own_ai::unplug).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn restore_ai() -> ApiResult {
    blocking(own_ai::restore).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn read_local_models() -> ApiResult {
    Ok(Json(blocking(own_ai::local_models).await?).into_response())
}

async fn invite() -> ApiResult {
    let invitation = blocking(pairing::invite).await?;
    Ok((
        StatusCode::CREATED,
        [(header::CACHE_CONTROL, "no-store")],
        Json(invitation),
    )
        .into_response())
}

async fn revoke(Path(name): Path<String>) -> ApiResult {
    blocking(move || pairing::revoke(&name)).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

#[derive(Deserialize)]
struct Naming {
    name: String,
}

async fn rename_device(Path(id): Path<String>, Json(naming): Json<Naming>) -> ApiResult {
    blocking(move || devices::rename(&id, &naming.name)).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn read_thumbnail(Path(capture_id): Path<String>, request: Request) -> ApiResult {
    let path = blocking(move || entries::thumbnail(&capture_id)).await?;
    match path {
        Some(path) => file(path, None, request).await,
        None => Ok(StatusCode::NOT_FOUND.into_response()),
    }
}

async fn read_media(
    Path((capture_id, artifact_id)): Path<(String, String)>,
    request: Request,
) -> ApiResult {
    let media = blocking(move || entries::media_file(&capture_id, &artifact_id)).await?;
    match media {
        Some((path, mime)) => file(path, Some(mime), request).await,
        None => Ok(StatusCode::NOT_FOUND.into_response()),
    }
}

async fn read_key_images(Path(capture_id): Path<String>) -> ApiResult {
    let images = blocking(move || key_images::list(&capture_id)).await?;
    Ok(Json(json!({"images": images})).into_response())
}

async fn read_key_image(
    Path((capture_id, artifact_id)): Path<(String, String)>,
    request: Request,
) -> ApiResult {
    let path = blocking(move || entries::cover(&capture_id, &artifact_id)).await?;
    file(path, None, request).await
}

/// Sert un fichier immuable, par plages d'octets pour avancer dans une vidéo.
async fn file(path: PathBuf, mime: Option<String>, request: Request) -> ApiResult {
    let mut response = ServeFile::new(path)
        .oneshot(request)
        .await
        .context("reading a captured file")?
        .map(Body::new);
    let headers = response.headers_mut();
    if let Some(mime) = mime {
        headers.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_str(&mime).context("reading a captured file type")?,
        );
    }
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=31536000, immutable"),
    );
    Ok(response)
}
