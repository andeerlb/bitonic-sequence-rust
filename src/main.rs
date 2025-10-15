use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{delete, get},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;

use redis::AsyncCommands;
use redis::aio::MultiplexedConnection;

// lib
use bitonic_sequence_rust::get_bitonic_sequence;

#[derive(Deserialize, Serialize)]
struct Params {
    n: usize,
    l: i32,
    r: i32,
}

//Store the response?
#[derive(Serialize)]
struct BitonicResponse {
    input: Params,
    result: Vec<i32>,
}

#[derive(Clone)]
struct AppState {
    redis: MultiplexedConnection,
    cache_ttl_seconds: Option<usize>,
}

//return function
async fn bitonic_handler(
    State(state): State<AppState>,
    Query(params): Query<Params>,
) -> impl IntoResponse {
    // Create a unique cache key for the parameters
    let key = format!("bitonic:{}:{}:{}", params.n, params.l, params.r);

    // Use a clone of the connection manager per request (cheap, internally shared)
    let mut conn = state.redis.clone();

    // Try cache first
    match conn.get::<_, Option<String>>(&key).await {
        Ok(Some(cached)) => {
            let result: Vec<i32> = match serde_json::from_str(&cached) {
                Ok(val) => val,
                Err(err) => {
                    eprintln!("Cache decode error for key {key}: {err}");
                    // Fall back to recompute
                    get_bitonic_sequence(params.n, params.l, params.r)
                }
            };
            return (StatusCode::OK, Json(BitonicResponse { input: params, result }));
        }
        Ok(None) => {
            // Cache miss; continue
        }
        Err(err) => {
            eprintln!("Redis GET error: {err}");
            // Continue without cache
        }
    }

    // Compute on miss or error
    let result = get_bitonic_sequence(params.n, params.l, params.r);

    // Best-effort cache set (with optional TTL)
    if let Ok(payload) = serde_json::to_string(&result) {
        if let Some(ttl) = state.cache_ttl_seconds {
            if let Err(err) = conn.set_ex::<_, _, ()>(&key, payload.clone(), ttl as u64).await {
                eprintln!("Redis SETEX error: {err}");
            }
        } else if let Err(err) = conn.set::<_, _, ()>(&key, payload).await {
            eprintln!("Redis SET error: {err}");
        }
    }

    (StatusCode::OK, Json(BitonicResponse { input: params, result }))
}

/// List all cached results using SCAN to avoid blocking Redis
async fn cache_list_handler(State(state): State<AppState>) -> impl IntoResponse {
    let mut conn = state.redis.clone();
    let mut results = Vec::new();
    
    // Use SCAN instead of KEYS to avoid blocking on large keysets
    let mut cursor = 0u64;
    loop {
        match redis::cmd("SCAN")
            .arg(cursor)
            .arg("MATCH")
            .arg("bitonic:*")
            .arg("COUNT")
            .arg(100)
            .query_async::<(u64, Vec<String>)>(&mut conn)
            .await
        {
            Ok((next_cursor, keys)) => {
                for key in keys {
                    match conn.get::<_, Option<String>>(&key).await {
                        Ok(value) => results.push((key, value)),
                        Err(err) => {
                            eprintln!("Redis GET error while listing cache: {err}");
                            results.push((key, None));
                        }
                    }
                }
                cursor = next_cursor;
                if cursor == 0 {
                    break;
                }
            }
            Err(err) => {
                eprintln!("Redis SCAN error: {err}");
                return (StatusCode::INTERNAL_SERVER_ERROR, Json(results));
            }
        }
    }

    (StatusCode::OK, Json(results))
}

/// Purge all cached bitonic results
async fn cache_purge_handler(State(state): State<AppState>) -> impl IntoResponse {
    let mut conn = state.redis.clone();
    let mut deleted_count = 0usize;
    
    // Use SCAN + DEL pattern to avoid blocking
    let mut cursor = 0u64;
    loop {
        match redis::cmd("SCAN")
            .arg(cursor)
            .arg("MATCH")
            .arg("bitonic:*")
            .arg("COUNT")
            .arg(100)
            .query_async::<(u64, Vec<String>)>(&mut conn)
            .await
        {
            Ok((next_cursor, keys)) => {
                if !keys.is_empty() {
                    match conn.del::<_, usize>(&keys).await {
                        Ok(count) => deleted_count += count,
                        Err(err) => {
                            eprintln!("Redis DEL error: {err}");
                            return (
                                StatusCode::INTERNAL_SERVER_ERROR,
                                Json(serde_json::json!({
                                    "deleted": deleted_count,
                                    "error": "Failed to delete some keys"
                                }))
                            );
                        }
                    }
                }
                cursor = next_cursor;
                if cursor == 0 {
                    break;
                }
            }
            Err(err) => {
                eprintln!("Redis SCAN error during purge: {err}");
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({
                        "deleted": deleted_count,
                        "error": "SCAN failed"
                    }))
                );
            }
        }
    }

    (
        StatusCode::OK,
        Json(serde_json::json!({
            "deleted": deleted_count,
            "message": "Cache purged successfully"
        }))
    )
}

#[tokio::main]
async fn main() {
    // Config via env with sensible defaults
    let redis_url = std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379/".to_string());
    let cache_ttl_seconds = std::env::var("CACHE_TTL_SECONDS").ok().and_then(|v| v.parse::<usize>().ok());

    // Create a single shared, multiplexed connection to Redis
    let client = redis::Client::open(redis_url).expect("invalid REDIS_URL");
    let redis_conn = client
        .get_multiplexed_async_connection()
        .await
        .expect("failed to connect to Redis");

    let state = AppState { redis: redis_conn, cache_ttl_seconds };

    let app = Router::new()
        .route("/bitonic", get(bitonic_handler))
        .route("/bitonic/cache", get(cache_list_handler))
        .route("/bitonic/cache", delete(cache_purge_handler))
        .with_state(state);

    let addr = SocketAddr::from(([127, 0, 0, 1], 3000));
    println!("Server running at http://{}/bitonic", addr);
    axum::serve(tokio::net::TcpListener::bind(addr).await.unwrap(), app)
        .await
        .unwrap();
}
