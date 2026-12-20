use axum::http::{HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "../../web/dist"]
struct WebAssets;

pub async fn static_handler(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    if path.is_empty() {
        return serve_file("index.html");
    }
    if WebAssets::get(path).is_some() {
        return serve_file(path);
    }
    // SPA fallback for client routes
    serve_file("index.html")
}

fn serve_file(path: &str) -> Response {
    match WebAssets::get(path) {
        Some(content) => {
            let mime = mime_guess::from_path(path).first_or_octet_stream();
            let mut res = (StatusCode::OK, content.data.into_owned()).into_response();
            if let Ok(val) = HeaderValue::from_str(mime.as_ref()) {
                res.headers_mut().insert(header::CONTENT_TYPE, val);
            }
            res
        }
        None => (StatusCode::NOT_FOUND, "Not found").into_response(),
    }
}
