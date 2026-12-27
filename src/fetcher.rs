use std::time::Duration;

use reqwest::header::{ACCEPT, ACCEPT_ENCODING, ACCEPT_LANGUAGE, REFERER, USER_AGENT};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::model::{tenure_from_bili_level, tenure_from_years, VideoStats};
use crate::parser::{map_bilibili_tname, map_youtube_category, parse_video_link, ParsedLink, Platform, Track};

const DEFAULT_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FetchedMetadata {
    pub platform: Platform,
    pub video_id: Option<String>,
    pub canonical_url: String,
    pub title: Option<String>,
    pub author: Option<String>,
    pub author_url: Option<String>,
    pub cover_url: Option<String>,
    pub category_raw: Option<String>,
    pub inferred_track: Track,
    pub track_high_confidence: bool,
    pub followers: Option<f64>,
    pub level_or_join: Option<String>,
    pub tenure_norm: f64,
    pub duration_sec: Option<f64>,
    pub is_collab_detected: bool,
    pub stats: VideoStats,
    pub warnings: Vec<String>,
}

pub fn build_client() -> Client {
    Client::builder()
        .timeout(Duration::from_secs(12))
        .redirect(reqwest::redirect::Policy::limited(6))
        .build()
        .unwrap_or_else(|_| Client::new())
}

pub async fn fetch_metadata(client: &Client, parsed: &ParsedLink) -> FetchedMetadata {
    match parsed.platform {
        Platform::Bilibili => fetch_bilibili(client, parsed).await,
        Platform::YouTube => fetch_youtube(client, parsed).await,
        _ => FetchedMetadata {
            platform: parsed.platform,
            video_id: parsed.video_id.clone(),
            canonical_url: parsed.cleaned_url.clone(),
            title: None,
            author: None,
            author_url: None,
            cover_url: None,
            category_raw: None,
            inferred_track: Track::Lifestyle,
            track_high_confidence: false,
            followers: None,
            level_or_join: None,
            tenure_norm: 0.5,
            duration_sec: None,
            is_collab_detected: false,
            stats: VideoStats::default(),
            warnings: vec![format!(
                "{} 存在未登录风控限制，暂不支持自动抓取；已为你切换到该平台的用户大盘基准（{}），请在下方手动填入粉丝数、时长与赛道后点击重算。",
                parsed.platform.display_name(),
                if parsed.platform.mau() >= 1e8 {
                    format!("{:.2}亿", parsed.platform.mau() / 1e8)
                } else {
                    format!("{:.0}", parsed.platform.mau())
                }
            )],
        },
    }
}

async fn resolve_bilibili_short_link(client: &Client, short_url: &str) -> Result<ParsedLink, String> {
    let resp = client
        .get(short_url)
        .header(USER_AGENT, DEFAULT_UA)
        .header(ACCEPT_ENCODING, "identity")
        .send()
        .await
        .map_err(|e| format!("短链展开失败：{e}"))?;
    let final_url = resp.url().to_string();
    Ok(parse_video_link(&final_url))
}

async fn fetch_bilibili(client: &Client, initial: &ParsedLink) -> FetchedMetadata {
    let mut warnings = Vec::new();
    let parsed = if initial.is_short_link {
        match resolve_bilibili_short_link(client, &initial.cleaned_url).await {
            Ok(p) => p,
            Err(e) => {
                warnings.push(e);
                initial.clone()
            }
        }
    } else {
        initial.clone()
    };

    let mut meta = FetchedMetadata {
        platform: Platform::Bilibili,
        video_id: parsed.video_id.clone(),
        canonical_url: parsed.cleaned_url.clone(),
        title: None,
        author: None,
        author_url: None,
        cover_url: None,
        category_raw: None,
        inferred_track: Track::Lifestyle,
        track_high_confidence: false,
        followers: None,
        level_or_join: None,
        tenure_norm: 0.8,
        duration_sec: None,
        is_collab_detected: false,
        stats: VideoStats::default(),
        warnings,
    };

    let Some(vid) = parsed.video_id.as_deref() else {
        meta.warnings.push("未能从 B站链接中识别出 BV 号或 av 号，请粘贴完整视频链接或直接输入 BV 号。".to_string());
        return meta;
    };

    let view_url = if let Some(digits) = vid.strip_prefix("av") {
        format!("https://api.bilibili.com/x/web-interface/view?aid={digits}")
    } else {
        format!("https://api.bilibili.com/x/web-interface/view?bvid={vid}")
    };

    let view_resp = client
        .get(&view_url)
        .header(USER_AGENT, DEFAULT_UA)
        .header(REFERER, "https://www.bilibili.com/")
        .header(ACCEPT, "application/json")
        .header(ACCEPT_ENCODING, "identity")
        .send()
        .await;

    let view_json: Value = match view_resp {
        Ok(resp) => match resp.json::<Value>().await {
            Ok(v) => v,
            Err(e) => {
                meta.warnings.push(format!("解析 B站公开视频接口响应失败：{e}。可手动补全参数计算。"));
                return meta;
            }
        },
        Err(e) => {
            meta.warnings.push(format!("无法连接到 B站公开接口：{e}。可手动补全参数计算。"));
            return meta;
        }
    };

    if view_json.get("code").and_then(|v| v.as_i64()) != Some(0) {
        let msg = view_json
            .get("message")
            .and_then(|v| v.as_str())
            .unwrap_or("未知错误");
        meta.warnings.push(format!("B站接口返回异常：{msg}。请检查视频是否公开或手动填入参数。"));
        return meta;
    }

    let data = &view_json["data"];
    meta.title = data.get("title").and_then(|v| v.as_str()).map(|s| s.to_string());
    meta.cover_url = data.get("pic").and_then(|v| v.as_str()).map(|s| {
        if s.starts_with("//") { format!("https:{s}") } else { s.to_string() }
    });
    meta.duration_sec = data.get("duration").and_then(|v| v.as_f64());

    let raw_tname = data
        .get("tname")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            data.get("tname_v2")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
        });
    if let Some(tname) = raw_tname {
        meta.category_raw = Some(tname.to_string());
        let (tr, conf) = map_bilibili_tname(tname);
        meta.inferred_track = tr;
        meta.track_high_confidence = conf;
        if !conf {
            meta.warnings.push(format!("分区“{tname}”未精确命中预设词库，默认映射为生活 Vlog，建议按实际核对。"));
        }
    } else {
        meta.warnings.push("B站接口未返回分区名称，默认映射为生活 Vlog，建议在参数面板核对赛道。".to_string());
    }

    if let Some(staff) = data.get("staff").and_then(|v| v.as_array()) {
        if staff.len() > 1 {
            meta.is_collab_detected = true;
        }
    }

    let stat = &data["stat"];
    meta.stats = VideoStats {
        views: stat.get("view").and_then(|v| v.as_f64()),
        likes: stat.get("like").and_then(|v| v.as_f64()),
        coins: stat.get("coin").and_then(|v| v.as_f64()),
        favorites: stat.get("favorite").and_then(|v| v.as_f64()),
        shares: stat.get("share").and_then(|v| v.as_f64()),
        comments: stat.get("reply").and_then(|v| v.as_f64()),
        danmaku: stat.get("danmaku").and_then(|v| v.as_f64()),
    };

    let mid = data["owner"].get("mid").and_then(|v| v.as_i64());
    meta.author = data["owner"].get("name").and_then(|v| v.as_str()).map(|s| s.to_string());
    if let Some(uid) = mid {
        meta.author_url = Some(format!("https://space.bilibili.com/{uid}"));
        let card_url = format!("https://api.bilibili.com/x/web-interface/card?mid={uid}");
        if let Ok(resp) = client
            .get(&card_url)
            .header(USER_AGENT, DEFAULT_UA)
            .header(REFERER, "https://www.bilibili.com/")
            .header(ACCEPT, "application/json")
            .header(ACCEPT_ENCODING, "identity")
            .send()
            .await
        {
            if let Ok(card_json) = resp.json::<Value>().await {
                if card_json.get("code").and_then(|v| v.as_i64()) == Some(0) {
                    let card = &card_json["data"]["card"];
                    meta.followers = card.get("fans").and_then(|v| v.as_f64())
                        .or_else(|| card_json["data"].get("follower").and_then(|v| v.as_f64()));
                    if let Some(lv) = card["level_info"].get("current_level").and_then(|v| v.as_u64()) {
                        let (tn, lbl) = tenure_from_bili_level(lv as u8);
                        meta.tenure_norm = tn;
                        meta.level_or_join = Some(lbl);
                    }
                }
            }
        }
    }

    if meta.followers.is_none() {
        meta.warnings.push("未能读取到 UP主粉丝数，已暂用默认值，建议在参数面板手动填入。".to_string());
    }
    meta.warnings.push("垂直纯正度 ρ 因免登录接口不返回近期历史分区占比，默认设为 0.85，你可在下方滑块按该 UP主近 12 篇同赛道比例微调。".to_string());
    meta
}

fn find_json_string_field(html: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\":\"");
    let pos = html.find(&needle)?;
    let rest = &html[pos + needle.len()..];
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(esc) = chars.next() {
                match esc {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    'n' => out.push(' '),
                    'u' => {
                        let hex: String = chars.by_ref().take(4).collect();
                        if let Ok(code) = u32::from_str_radix(&hex, 16) {
                            if let Some(ch) = char::from_u32(code) {
                                out.push(ch);
                            }
                        }
                    }
                    other => out.push(other),
                }
            }
        } else if c == '"' {
            return Some(out);
        } else {
            out.push(c);
        }
    }
    None
}

fn parse_compact_count(raw: &str) -> Option<f64> {
    let s = raw.trim().replace(',', "").replace("subscribers", "").replace("subscriber", "").replace("位订阅者", "").replace("views", "").replace("次观看", "").trim().to_string();
    if s.is_empty() {
        return None;
    }
    let mult = if let Some(num) = s.strip_suffix('B').or_else(|| s.strip_suffix('b')).or_else(|| s.strip_suffix('亿')) {
        return num.trim().parse::<f64>().ok().map(|x| x * 1e8_f64 * if s.ends_with('亿') { 1.0 } else { 10.0 });
    } else if s.ends_with('M') || s.ends_with('m') {
        1_000_000.0
    } else if s.ends_with('万') {
        10_000.0
    } else if s.ends_with('K') || s.ends_with('k') {
        1_000.0
    } else if s.ends_with('千') {
        1_000.0
    } else {
        1.0
    };
    let clean: String = s.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    clean.parse::<f64>().ok().map(|x| x * mult)
}

async fn fetch_youtube(client: &Client, parsed: &ParsedLink) -> FetchedMetadata {
    let mut meta = FetchedMetadata {
        platform: Platform::YouTube,
        video_id: parsed.video_id.clone(),
        canonical_url: parsed.cleaned_url.clone(),
        title: None,
        author: None,
        author_url: None,
        cover_url: None,
        category_raw: None,
        inferred_track: Track::Lifestyle,
        track_high_confidence: false,
        followers: None,
        level_or_join: Some("约 6 年 (默认)".to_string()),
        tenure_norm: tenure_from_years(6.0).0,
        duration_sec: None,
        is_collab_detected: false,
        stats: VideoStats::default(),
        warnings: Vec::new(),
    };

    let Some(vid) = parsed.video_id.as_deref() else {
        meta.warnings.push("未能从 YouTube 链接识别视频 ID，请检查链接格式。".to_string());
        return meta;
    };

    let watch_url = format!("https://www.youtube.com/watch?v={vid}&hl=en");
    let html = match client
        .get(&watch_url)
        .header(USER_AGENT, DEFAULT_UA)
        .header(ACCEPT_LANGUAGE, "en-US,en;q=0.9")
        .header(ACCEPT_ENCODING, "identity")
        .send()
        .await
    {
        Ok(resp) => match resp.text().await {
            Ok(t) => t,
            Err(e) => {
                meta.warnings.push(format!("读取 YouTube 页面内容失败：{e}。已保留 YouTube 基准，请手动填入参数。"));
                return meta;
            }
        },
        Err(e) => {
            meta.warnings.push(format!("无法连接 YouTube（当前网络可能需要代理）：{e}。已切换到 YouTube 手动参数模式，请填入订阅数/赛道/时长后重算。"));
            return meta;
        }
    };

    // Scope player response if present
    let player_slice = html
        .find("ytInitialPlayerResponse")
        .map(|i| &html[i..])
        .unwrap_or(&html);

    meta.title = find_json_string_field(player_slice, "title");
    meta.author = find_json_string_field(player_slice, "author");
    meta.duration_sec = find_json_string_field(player_slice, "lengthSeconds")
        .and_then(|s| s.parse::<f64>().ok());
    meta.stats.views = find_json_string_field(player_slice, "viewCount")
        .and_then(|s| s.parse::<f64>().ok());
    meta.stats.likes = find_json_string_field(&html, "likeCount")
        .and_then(|s| s.parse::<f64>().ok());

    if let Some(cid) = find_json_string_field(player_slice, "channelId") {
        meta.author_url = Some(format!("https://www.youtube.com/channel/{cid}"));
    }
    if let Some(cat) = find_json_string_field(player_slice, "category") {
        meta.category_raw = Some(cat.clone());
        let (tr, conf) = map_youtube_category(&cat);
        meta.inferred_track = tr;
        meta.track_high_confidence = conf;
    }
    if let Some(sub_txt) = find_json_string_field(&html, "subscriberCountText") {
        meta.followers = parse_compact_count(&sub_txt);
    } else if let Some(pos) = html.find("\"subscriberCountText\":{\"accessibility\"") {
        if let Some(lbl) = find_json_string_field(&html[pos..], "simpleText") {
            meta.followers = parse_compact_count(&lbl);
        }
    }
    meta.cover_url = Some(format!("https://i.ytimg.com/vi/{vid}/hqdefault.jpg"));

    if meta.stats.views.is_none() && meta.title.is_none() {
        meta.warnings.push("YouTube 页面未返回公开结构化元数据（可能受地区/登录限制），请在下方手动补全后重算。".to_string());
    } else {
        if meta.followers.is_none() {
            meta.warnings.push("未从视频页直接提取到订阅数，请在下方手动填入频道订阅数以提升准确度。".to_string());
        }
        meta.warnings.push("YouTube 垂直纯正度 ρ 与建号年限默认分别设为 0.85 / 6 年，可按频道实际调整。".to_string());
    }
    meta
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_compact_count() {
        assert_eq!(parse_compact_count("21.5M subscribers"), Some(21_500_000.0));
        assert_eq!(parse_compact_count("696K subscribers"), Some(696_000.0));
        assert_eq!(parse_compact_count("123.4万"), Some(1_234_000.0));
        assert_eq!(parse_compact_count("1,240"), Some(1240.0));
    }

    #[test]
    fn test_find_json_string_field() {
        let sample = r#"{"videoDetails":{"title":"Hello \"World\"","lengthSeconds":"123","viewCount":"45678"}}"#;
        assert_eq!(find_json_string_field(sample, "title").as_deref(), Some("Hello \"World\""));
        assert_eq!(find_json_string_field(sample, "lengthSeconds").as_deref(), Some("123"));
        assert_eq!(find_json_string_field(sample, "viewCount").as_deref(), Some("45678"));
    }
}
