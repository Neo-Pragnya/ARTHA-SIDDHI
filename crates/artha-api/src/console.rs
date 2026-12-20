//! The console: `web/dist` embedded with rust-embed (feature `console`), served with an SPA fallback
//! and cache headers. Without the feature, or before the console is built, a plain page says so.

use crate::error::ApiError;
#[cfg(feature = "console")]
use axum::http::StatusCode;
use axum::http::{HeaderValue, Uri, header};
use axum::response::{Html, IntoResponse, Response};

/// The page served when there is no built console.
pub const NOT_BUILT: &str = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>ARTHA SIDDHI</title></head>\
<body><h1>ARTHA SIDDHI</h1><p>Console not built. Build it with <code>npm run build</code> in <code>web/</code> \
and rebuild the server, or use the API at <a href=\"/api/v1/meta\">/api/v1/meta</a>. \
All data is from a synthetic market.</p></body></html>";

#[cfg(feature = "console")]
#[derive(rust_embed::RustEmbed)]
#[folder = "../../web/dist/"]
#[allow_missing = true]
struct Assets;

/// Fallback handler: static files of the console, `index.html` for client routes, 404 under `/api`.
pub async fn serve(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    if path.starts_with("api/") || path == "api" {
        return ApiError::not_found(format!("no endpoint {}", uri.path())).into_response();
    }
    #[cfg(feature = "console")]
    if let Some(r) = embedded(path) {
        return r;
    }
    not_built()
}

/// True when the console was embedded in this build.
pub fn is_built() -> bool {
    #[cfg(feature = "console")]
    {
        Assets::get("index.html").is_some()
    }
    #[cfg(not(feature = "console"))]
    {
        false
    }
}

fn not_built() -> Response {
    let mut r = Html(NOT_BUILT).into_response();
    r.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    r
}

#[cfg(feature = "console")]
fn embedded(path: &str) -> Option<Response> {
    let path = if path.is_empty() { "index.html" } else { path };
    if let Some(f) = Assets::get(path) {
        return Some(file(path, &f));
    }
    let last = path.rsplit('/').next().unwrap_or(path);
    if !last.contains('.') {
        return Assets::get("index.html").map(|f| file("index.html", &f));
    }
    None
}

#[cfg(feature = "console")]
fn file(path: &str, f: &rust_embed::EmbeddedFile) -> Response {
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    let cache = if path.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    let mut r = (StatusCode::OK, f.data.clone().into_owned()).into_response();
    let h = r.headers_mut();
    if let Ok(v) = HeaderValue::from_str(mime.as_ref()) {
        h.insert(header::CONTENT_TYPE, v);
    }
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    r
}
