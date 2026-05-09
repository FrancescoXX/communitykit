use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::get,
    Json, Router,
};
use chrono::{DateTime, Utc};
use jsonwebtoken::{decode, DecodingKey, Validation};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::PgPool;
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};
use uuid::Uuid;

#[derive(Clone)]
struct AppState {
    decoding_keys: Arc<Vec<DecodingKey>>,
    db: PgPool,
}

#[derive(Deserialize)]
struct Jwks {
    keys: Vec<Jwk>,
}

#[derive(Deserialize)]
struct Jwk {
    n: String,
    e: String,
}

#[derive(Deserialize)]
struct Claims {
    sub: String,
}

#[derive(Serialize, sqlx::FromRow)]
struct User {
    id: Uuid,
    clerk_user_id: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

async fn health() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}

async fn public_api() -> Json<Value> {
    Json(json!({ "message": "Public API works" }))
}

async fn me(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> (StatusCode, Json<Value>) {
    let token = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));

    let token = match token {
        Some(t) => t,
        None => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({ "error": "missing token" })),
            )
        }
    };

    let mut validation = Validation::new(jsonwebtoken::Algorithm::RS256);
    validation.validate_aud = false;

    let clerk_user_id = {
        let mut found = None;
        for key in state.decoding_keys.iter() {
            if let Ok(data) = decode::<Claims>(token, key, &validation) {
                found = Some(data.claims.sub);
                break;
            }
        }
        match found {
            Some(id) => id,
            None => {
                return (
                    StatusCode::UNAUTHORIZED,
                    Json(json!({ "error": "invalid token" })),
                )
            }
        }
    };

    let result = sqlx::query_as::<_, User>(
        r#"
        INSERT INTO users (id, clerk_user_id, created_at, updated_at)
        VALUES (gen_random_uuid(), $1, NOW(), NOW())
        ON CONFLICT (clerk_user_id) DO UPDATE
        SET updated_at = NOW()
        RETURNING id, clerk_user_id, created_at, updated_at
        "#,
    )
    .bind(&clerk_user_id)
    .fetch_one(&state.db)
    .await;

    match result {
        Ok(user) => (
            StatusCode::OK,
            Json(json!({
                "authenticated": true,
                "user": {
                    "id": user.id,
                    "clerk_user_id": user.clerk_user_id,
                    "created_at": user.created_at,
                    "updated_at": user.updated_at,
                }
            })),
        ),
        Err(e) => {
            eprintln!("DB error on upsert: {e}");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "database error" })),
            )
        }
    }
}

#[tokio::main]
async fn main() {
    let jwks_url = std::env::var("CLERK_JWKS_URL").expect("CLERK_JWKS_URL must be set");
    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");

    let jwks: Jwks = reqwest::get(&jwks_url)
        .await
        .expect("failed to fetch JWKS")
        .json()
        .await
        .expect("failed to parse JWKS");

    let decoding_keys: Vec<DecodingKey> = jwks
        .keys
        .iter()
        .map(|k| DecodingKey::from_rsa_components(&k.n, &k.e).expect("invalid RSA key"))
        .collect();

    let db = PgPool::connect(&database_url)
        .await
        .expect("failed to connect to database");

    sqlx::migrate!("./migrations")
        .run(&db)
        .await
        .expect("failed to run migrations");

    println!("Migrations applied.");

    let state = AppState {
        decoding_keys: Arc::new(decoding_keys),
        db,
    };

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let app = Router::new()
        .route("/health", get(health))
        .route("/api/public", get(public_api))
        .route("/api/me", get(me))
        .with_state(state)
        .layer(cors);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:8080").await.unwrap();
    println!("CommunityKit API listening on 0.0.0.0:8080");
    axum::serve(listener, app).await.unwrap();
}
