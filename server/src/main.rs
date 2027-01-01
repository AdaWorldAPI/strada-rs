//! Serves the page, and keeps songs for whoever has the key.
//!
//! - `PORT`: where to listen, 8080 without it.
//! - `STRADA_PAGE`: the page, `dist/strada.html` without it.
//! - `STRADA_KEEP`: a folder that outlives the process, on Railway the volume. Without it
//!   nothing is kept.
//! - `STRADA_KEY`: who knows it may list, read and save. Without it nobody may.

mod keep;

use axum::Router;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use keep::{Keeper, ROW, ROWS};
use std::sync::Arc;

struct House {
    page: Bytes,
    packed: Option<Bytes>,
    keeper: Option<Keeper>,
    key: Option<String>,
}

type Here = State<Arc<House>>;

/// Equal, in a time that does not tell where they differ.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

/// The store, for somebody who may use it.
fn store<'a>(house: &'a House, headers: &HeaderMap) -> Result<&'a Keeper, Response> {
    let (Some(keeper), Some(key)) = (&house.keeper, &house.key) else {
        return Err((StatusCode::SERVICE_UNAVAILABLE, "Nothing is kept here.").into_response());
    };
    let given = headers.get(header::AUTHORIZATION).and_then(|h| h.to_str().ok()?.strip_prefix("Bearer "));
    match given {
        Some(given) if same(given.as_bytes(), key.as_bytes()) => Ok(keeper),
        _ => Err((StatusCode::UNAUTHORIZED, "That is not the key.").into_response()),
    }
}

async fn page(State(house): Here, headers: HeaderMap) -> Response {
    let zipped = headers.get(header::ACCEPT_ENCODING).and_then(|h| h.to_str().ok()).is_some_and(|h| h.contains("gzip"));
    let kind = [(header::CONTENT_TYPE, "text/html; charset=utf-8"), (header::CACHE_CONTROL, "no-cache")];
    match &house.packed {
        Some(p) if zipped => (kind, [(header::CONTENT_ENCODING, "gzip")], p.clone()).into_response(),
        _ => (kind, house.page.clone()).into_response(),
    }
}

/// The first rows of all songs, one after the other: 512 bytes each, as they are kept.
/// Title and number of notes are in them or, for the count, behind: `id notes saved` as
/// three little endian words in front of every row.
async fn songs(State(house): Here, headers: HeaderMap) -> Result<Vec<u8>, Response> {
    let songs = store(&house, &headers)?.songs().await.map_err(wrong)?;
    let words = |s: &keep::Song| [s.id, s.notes as u32, s.saved as u32].map(u32::to_le_bytes).concat();
    Ok(songs.iter().flat_map(|s| [words(s), s.first.clone()].concat()).collect())
}

async fn read(State(house): Here, headers: HeaderMap, Path(id): Path<u32>) -> Result<Vec<u8>, Response> {
    store(&house, &headers)?.read(id).await.map_err(|e| (StatusCode::NOT_FOUND, e).into_response())
}

async fn save(State(house): Here, headers: HeaderMap, rows: Bytes) -> Result<String, Response> {
    let keeper = store(&house, &headers)?;
    keep::id_of(&rows).map_err(|e| (StatusCode::UNPROCESSABLE_ENTITY, e).into_response())?;
    let song = keeper.save(rows.to_vec()).await.map_err(wrong)?;
    Ok(format!(
        "{} notes, saved {}",
        song.notes,
        if song.saved == 1 { "once".into() } else { format!("{} times", song.saved) }
    ))
}

fn wrong(e: String) -> Response {
    eprintln!("{e}");
    (StatusCode::INTERNAL_SERVER_ERROR, e).into_response()
}

fn app(house: House) -> Router {
    Router::new()
        .route("/", get(page))
        .route("/health", get(|| async { "ok" }))
        .route("/songs", get(songs).post(save))
        .route("/songs/{id}", get(read))
        .layer(DefaultBodyLimit::max(ROWS * ROW))
        .with_state(Arc::new(house))
}

#[tokio::main]
async fn main() {
    let set = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let path = set("STRADA_PAGE").unwrap_or("dist/strada.html".into());
    let page = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let packed = std::fs::read(format!("{path}.gz")).ok().map(Bytes::from);
    let keeper = match set("STRADA_KEEP") {
        None => None,
        // the page is worth more than the store: it is served in any case
        Some(dir) => Keeper::open(format!("{dir}/songs.lance")).await.inspect_err(|e| eprintln!("{e}")).ok(),
    };
    let key = set("STRADA_KEY");
    println!("songs are {}", if keeper.is_some() && key.is_some() { "kept" } else { "not kept" });
    let port = set("PORT").and_then(|p| p.parse().ok()).unwrap_or(8080);
    // IPv6 takes IPv4 along, but not every machine has it
    let listener = match tokio::net::TcpListener::bind((std::net::Ipv6Addr::UNSPECIFIED, port)).await {
        Ok(l) => l,
        Err(_) => {
            tokio::net::TcpListener::bind((std::net::Ipv4Addr::UNSPECIFIED, port)).await.expect("the port is free")
        }
    };
    let end = async {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("signals");
        tokio::select! { _ = term.recv() => {}, _ = tokio::signal::ctrl_c() => {} }
    };
    let house = House { page: page.into(), packed, keeper, key };
    axum::serve(listener, app(house)).with_graceful_shutdown(end).await.expect("serving");
}
