use std::sync::Arc;

use axum::extract::State;
use axum::http::{header, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use reqwest::Client;
use rust_embed::RustEmbed;
use serde::{Deserialize, Serialize};

use crate::fetcher::{fetch_metadata, FetchedMetadata};
use crate::model::{calculate, tenure_from_bili_level, tenure_from_years, AnalysisInput, CalculationResult, VideoStats};
use crate::parser::{parse_video_link, Platform, Track};

#[derive(RustEmbed)]
#[folder = "ui/"]
struct Assets;

#[derive(Clone)]
pub struct AppState {
    pub client: Arc<Client>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ManualOverrides {
    pub platform: Option<Platform>,
    pub track: Option<Track>,
    pub followers: Option<f64>,
    pub bili_level: Option<u8>,
    pub yt_age_years: Option<f64>,
    pub vertical_purity: Option<f64>,
    pub is_positive_tier: Option<bool>,
    pub duration_sec: Option<f64>,
    pub is_viral: Option<bool>,
    pub is_collab: Option<bool>,
    pub actual_views: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct AnalyzeRequest {
    pub url: String,
    #[serde(default)]
    pub overrides: Option<ManualOverrides>,
}

#[derive(Debug, Deserialize)]
pub struct CalculateRequest {
    pub input: AnalysisInput,
    #[serde(default)]
    pub stats: Option<VideoStats>,
}

#[derive(Debug, Serialize)]
pub struct AnalyzeResponse {
    pub ok: bool,
    pub meta: FetchedMetadata,
    pub input_used: AnalysisInput,
    pub result: CalculationResult,
}

#[derive(Debug, Serialize)]
pub struct CalculateResponse {
    pub ok: bool,
    pub result: CalculationResult,
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/analyze", post(analyze_handler))
        .route("/api/calculate", post(calculate_handler))
        .fallback(static_handler)
        .with_state(state)
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "ok": true,
        "service": "traffic-calc",
        "model": "M3b",
        "version": env!("CARGO_PKG_VERSION")
    }))
}

async fn analyze_handler(
    State(state): State<AppState>,
    Json(req): Json<AnalyzeRequest>,
) -> Json<AnalyzeResponse> {
    let parsed = parse_video_link(&req.url);
    let mut meta = fetch_metadata(&state.client, &parsed).await;
    let ov = req.overrides.unwrap_or_default();

    let platform = ov.platform.unwrap_or(meta.platform);
    let track = ov.track.unwrap_or(meta.inferred_track);
    let followers = ov.followers.or(meta.followers).unwrap_or(1_000.0);
    let (tenure_norm, tenure_label) = if let Some(lv) = ov.bili_level {
        tenure_from_bili_level(lv)
    } else if let Some(yrs) = ov.yt_age_years {
        tenure_from_years(yrs)
    } else {
        (meta.tenure_norm, meta.level_or_join.clone().unwrap_or_else(|| "默认".to_string()))
    };
    let vertical_purity = ov.vertical_purity.unwrap_or(0.85).clamp(0.01, 1.0);
    let duration_sec = ov.duration_sec.or(meta.duration_sec).unwrap_or(300.0);

    if let Some(av) = ov.actual_views {
        meta.stats.views = Some(av);
    }

    let is_positive_tier = ov.is_positive_tier.unwrap_or(followers >= 10_000.0);
    let share_rate = match (meta.stats.shares, meta.stats.views) {
        (Some(sh), Some(vw)) if vw > 0.0 => sh / vw,
        _ => 0.0,
    };
    let auto_viral = match meta.stats.views {
        Some(v) => (v >= 10_000_000.0 && v >= 10.0 * followers.max(1.0)) || (share_rate >= 0.006 && v >= 5_000_000.0),
        None => false,
    };
    let is_viral = ov.is_viral.unwrap_or(auto_viral);
    let is_collab = ov.is_collab.unwrap_or(meta.is_collab_detected);

    let input_used = AnalysisInput {
        platform,
        track,
        followers,
        tenure_norm,
        tenure_label,
        vertical_purity,
        is_positive_tier,
        duration_sec,
        is_viral,
        is_collab,
    };

    let result = calculate(&input_used, Some(&meta.stats));

    Json(AnalyzeResponse {
        ok: true,
        meta,
        input_used,
        result,
    })
}

async fn calculate_handler(Json(req): Json<CalculateRequest>) -> Json<CalculateResponse> {
    let result = calculate(&req.input, req.stats.as_ref());
    Json(CalculateResponse { ok: true, result })
}

async fn static_handler(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let asset_path = if path.is_empty() { "index.html" } else { path };

    match Assets::get(asset_path) {
        Some(content) => {
            let mime = match asset_path.rsplit('.').next().unwrap_or("") {
                "html" => "text/html; charset=utf-8",
                "css" => "text/css; charset=utf-8",
                "js" => "application/javascript; charset=utf-8",
                "svg" => "image/svg+xml",
                "png" => "image/png",
                "json" => "application/json; charset=utf-8",
                _ => "application/octet-stream",
            };
            ([(header::CONTENT_TYPE, mime)], content.data).into_response()
        }
        None => (StatusCode::NOT_FOUND, "Not Found").into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;

    #[tokio::test]
    async fn test_health_and_calculate_endpoints() {
        let app = router(AppState {
            client: Arc::new(Client::new()),
        });

        let res = app
            .clone()
            .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);

        let body = serde_json::json!({
            "input": {
                "platform": "Bilibili",
                "track": "Gaming",
                "followers": 100000.0,
                "tenure_norm": 1.0,
                "tenure_label": "LV6",
                "vertical_purity": 0.9,
                "is_positive_tier": true,
                "duration_sec": 900.0,
                "is_viral": false,
                "is_collab": false
            }
        });
        let res2 = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/calculate")
                    .header("content-type", "application/json")
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res2.status(), StatusCode::OK);
    }
}
