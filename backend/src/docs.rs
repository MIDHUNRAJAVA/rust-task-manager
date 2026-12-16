//! Swagger UI at `/docs`, generated from the handlers. Development only.

use axum::{Json, Router, response::Html, routing::get};
use utoipa::{
    OpenApi,
    openapi::security::{Http, HttpAuthScheme, SecurityScheme},
};

use crate::{auth::AuthApi, state::AppState, tasks::TasksApi};

#[derive(OpenApi)]
#[openapi(info(title = "Task Manager API"))]
struct ApiDoc;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/docs", get(|| async { Html(SWAGGER_PAGE) }))
        .route("/openapi.json", get(|| async { Json(openapi()) }))
}

fn openapi() -> utoipa::openapi::OpenApi {
    let mut api = ApiDoc::openapi();
    api.merge(AuthApi::openapi());
    api.merge(TasksApi::openapi());
    let bearer = SecurityScheme::Http(Http::new(HttpAuthScheme::Bearer));
    api.components
        .get_or_insert_default()
        .add_security_scheme("bearer", bearer);
    api
}

/// The Swagger UI files come from a CDN, so this page needs internet access.
const SWAGGER_PAGE: &str = r##"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <title>Task Manager API</title>
  <link rel="stylesheet" href="https://unpkg.com/swagger-ui-dist@5/swagger-ui.css">
</head>
<body>
  <div id="ui"></div>
  <script src="https://unpkg.com/swagger-ui-dist@5/swagger-ui-bundle.js"></script>
  <script>
    SwaggerUIBundle({ url: "/openapi.json", dom_id: "#ui", persistAuthorization: true })
  </script>
</body>
</html>"##;
