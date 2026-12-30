use axum::{
    body::Body,
    extract::Request,
    http::{HeaderValue, Method, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};

#[derive(Debug)]
pub struct Error(pub StatusCode, pub &'static str);
pub type Result<T> = std::result::Result<T, Error>;
pub const UNAUTHORIZED: Error = Error(StatusCode::UNAUTHORIZED, "请重新登录");
pub const FORBIDDEN: Error = Error(StatusCode::FORBIDDEN, "没有操作权限");
pub const CONFLICT: Error = Error(StatusCode::CONFLICT, "内容已变更，请刷新后重试");
pub const MISSING: Error = Error(StatusCode::NOT_FOUND, "内容不存在");

pub fn invalid(message: &'static str) -> Error {
    Error(StatusCode::UNPROCESSABLE_ENTITY, message)
}

pub fn internal(e: impl std::fmt::Display) -> Error {
    eprintln!("AsterBlog: {e}");
    Error(StatusCode::INTERNAL_SERVER_ERROR, "服务暂时不可用")
}

impl From<sea_orm::DbErr> for Error {
    fn from(e: sea_orm::DbErr) -> Self {
        internal(e)
    }
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        (self.0, self.1).into_response()
    }
}

pub async fn secure(req: Request<Body>, next: Next) -> Response {
    // No CORS. A cross-origin browser cannot attach this header without preflight.
    let blocked = req
        .extensions()
        .get::<axum::extract::MatchedPath>()
        .is_some()
        && req.method() == Method::POST
        && (req.headers().get("x-aster").is_none_or(|v| v != "1")
            || req
                .headers()
                .get("sec-fetch-site")
                .is_some_and(|v| v != "same-origin" && v != "none"));
    let mut response = if blocked {
        FORBIDDEN.into_response()
    } else {
        next.run(req).await
    };
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(
        "default-src 'none'; font-src 'self'; base-uri 'none'; script-src 'self'; style-src 'self'; img-src 'self' https:; connect-src 'self'; frame-ancestors 'none'; form-action 'self'"));
    response
}
