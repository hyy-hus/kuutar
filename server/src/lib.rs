pub mod config;
pub mod domains;
pub mod errors;
pub mod openapi;
pub mod seed;
pub mod utils;

use axum::http::{Method, header};
use axum::{Json, Router, response::IntoResponse, routing::get};
use config::Config;
use domains::{
    audit,
    auth::{self, AuthState},
    calendar, collections, contracts, email_log, email_templates, feedback, groups, news,
    outlook_sync, people, privacy, reservable_blocks, reservations, resources, restrictions,
    rounds, settings, stats,
};
use openapi::ApiDoc;
use serde::Serialize;
use sqlx::PgPool;
use tower_http::cors::{Any, CorsLayer};
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use crate::domains::users;

pub fn app(pool: PgPool, config: Config) -> Router {
    let auth_state = AuthState {
        pool: pool.clone(),
        config: config.clone(),
    };

    let swagger_router: Router = SwaggerUi::new("/swagger-ui")
        .url("/api-docs/openapi.json", ApiDoc::openapi())
        .into();

    let cors = CorsLayer::new()
        .allow_origin(Any) // Or restrict to "https://kuutar-staging.s3-website.fr-par.scw.cloud".parse::<HeaderValue>().uanwrap()
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE, header::ACCEPT])
        // The client is on another origin and needs it to say how long a rate limit lasts
        .expose_headers([header::RETRY_AFTER]);

    Router::new()
        .merge(swagger_router)
        .route(
            "/health",
            get({
                let app_name = config.app_name.clone();
                move || health_check(app_name)
            }),
        )
        .nest("/audit", audit::router(auth_state.clone()))
        .nest("/auth", auth::router(auth_state.clone()))
        .nest("/users", users::router(auth_state.clone()))
        .nest("/groups", groups::router(auth_state.clone()))
        .nest("/calendar", calendar::router(auth_state.clone()))
        .nest("/collections", collections::router(auth_state.clone()))
        .nest("/news", news::router(auth_state.clone()))
        .nest("/feedback", feedback::router(auth_state.clone()))
        .nest("/people", people::router(auth_state.clone()))
        .nest("/privacy", privacy::router(auth_state.clone()))
        .nest("/reservations", reservations::router(auth_state.clone()))
        .nest("/contracts", contracts::router(auth_state.clone()))
        .nest(
            "/email-templates",
            email_templates::router(auth_state.clone()),
        )
        .nest("/resources", resources::router(auth_state.clone()))
        .nest("/restrictions", restrictions::router(auth_state.clone()))
        .nest(
            "/reservable-blocks",
            reservable_blocks::router(auth_state.clone()),
        )
        .nest("/rounds", rounds::router(auth_state.clone()))
        .nest("/settings", settings::router(auth_state.clone()))
        .nest("/outlook-sync", outlook_sync::router(auth_state.clone()))
        .nest("/email", email_log::router(auth_state.clone()))
        .nest("/stats", stats::router(auth_state.clone()))
        // After routing, so the audit log sees the matched route pattern
        .route_layer(axum::middleware::from_fn_with_state(
            auth_state,
            audit::middleware::record,
        ))
        .layer(cors)
}

#[derive(Serialize, utoipa::ToSchema)]
pub struct HealthStatus {
    pub status: &'static str,
    pub version: &'static str,
    /// Instance name (`APP_NAME`), so one built client can serve every instance.
    pub app_name: String,
}

#[utoipa::path(
    get,
    path = "/health",
    tag = "Health",
    responses(
        (status = 200, description = "Service is up", body = HealthStatus)
    )
)]
pub async fn health_check(app_name: String) -> impl IntoResponse {
    Json(HealthStatus {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
        app_name,
    })
}
