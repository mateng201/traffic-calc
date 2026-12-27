use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Platform {
    Bilibili,
    YouTube,
    Douyin,
    Xiaohongshu,
    TikTok,
    Unknown,
}

impl Platform {
    pub fn display_name(&self) -> &'static str {
        match self {
            Platform::Bilibili => "Bilibili (B站)",
            Platform::YouTube => "YouTube",
            Platform::Douyin => "抖音 (Douyin)",
            Platform::Xiaohongshu => "小红书",
            Platform::TikTok => "TikTok",
            Platform::Unknown => "未知平台",
        }
    }

    pub fn mau(&self) -> f64 {
        match self {
            Platform::Bilibili => 394_000_000.0,
            Platform::YouTube => 2_650_000_000.0,
            Platform::Douyin => 1_009_000_000.0,
            Platform::Xiaohongshu => 350_000_000.0,
            Platform::TikTok => 2_020_000_000.0,
            Platform::Unknown => 394_000_000.0,
        }
    }

    /// M3b uses isYouTube=0 as community-concentrated domestic baseline and isYouTube=1 as global baseline
    pub fn is_global_model_baseline(&self) -> bool {
        matches!(self, Platform::YouTube | Platform::TikTok)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Track {
    Gaming,
    KnowledgeTech,
    Lifestyle,
    Meme,
    Niche,
}

impl Track {
    pub fn display_name(&self) -> &'static str {
        match self {
            Track::Gaming => "游戏区 (Gaming)",
            Track::KnowledgeTech => "泛知识科技 (Knowledge & Tech)",
            Track::Lifestyle => "生活 Vlog (Lifestyle)",
            Track::Meme => "二创鬼畜 Meme",
            Track::Niche => "小众垂类 (Niche Craft)",
        }
    }

    pub fn macro_r_rel(&self) -> f64 {
        match self {
            Track::KnowledgeTech => 1.000,
            Track::Gaming => 0.923,
            Track::Lifestyle => 0.695,
            Track::Meme => 0.169,
            Track::Niche => 0.066,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedLink {
    pub raw_input: String,
    pub cleaned_url: String,
    pub platform: Platform,
    pub video_id: Option<String>,
    pub is_short_link: bool,
    pub manual_only: bool,
}

/// Extract the first HTTP(S) URL from pasted share text (handles Bilibili/Douyin share copy).
pub fn extract_first_url(input: &str) -> Option<String> {
    let trimmed = input.trim();
    for marker in ["https://", "http://"] {
        if let Some(idx) = trimmed.find(marker) {
            let slice = &trimmed[idx..];
            let end = slice
                .find(|c: char| c.is_whitespace() || matches!(c, ']' | ')' | '】' | '）' | '"' | '\'' | '<' | '>' | ',' | '，' | '。' | '；' | ';'))
                .unwrap_or(slice.len());
            return Some(slice[..end].to_string());
        }
    }
    None
}

fn is_valid_bvid(s: &str) -> bool {
    s.starts_with("BV1") && s.len() >= 10 && s.chars().all(|c| c.is_ascii_alphanumeric())
}

fn extract_bvid_from_str(s: &str) -> Option<String> {
    let mut start = 0;
    while let Some(pos) = s[start..].find("BV1") {
        let abs = start + pos;
        let candidate: String = s[abs..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect();
        if candidate.len() >= 12 {
            return Some(candidate[..12].to_string());
        } else if candidate.len() >= 10 {
            return Some(candidate);
        }
        start = abs + 3;
    }
    None
}

fn extract_aid_from_str(s: &str) -> Option<String> {
    let lower = s.to_ascii_lowercase();
    let mut start = 0;
    while let Some(pos) = lower[start..].find("/av") {
        let abs = start + pos + 1;
        let digits: String = s[abs + 2..]
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if !digits.is_empty() {
            return Some(format!("av{digits}"));
        }
        start = abs + 2;
    }
    if lower.starts_with("av") {
        let digits: String = s[2..].chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            return Some(format!("av{digits}"));
        }
    }
    None
}

pub fn parse_video_link(input: &str) -> ParsedLink {
    let trimmed = input.trim();
    if is_valid_bvid(trimmed) {
        return ParsedLink {
            raw_input: trimmed.to_string(),
            cleaned_url: format!("https://www.bilibili.com/video/{trimmed}"),
            platform: Platform::Bilibili,
            video_id: Some(trimmed.to_string()),
            is_short_link: false,
            manual_only: false,
        };
    }
    if let Some(av) = extract_aid_from_str(trimmed) {
        if trimmed.len() == av.len() {
            return ParsedLink {
                raw_input: trimmed.to_string(),
                cleaned_url: format!("https://www.bilibili.com/video/{av}"),
                platform: Platform::Bilibili,
                video_id: Some(av),
                is_short_link: false,
                manual_only: false,
            };
        }
    }

    let cleaned_url = extract_first_url(trimmed).unwrap_or_else(|| trimmed.to_string());
    let parsed_url = Url::parse(&cleaned_url).ok();

    if let Some(url) = parsed_url {
        let host = url.host_str().unwrap_or("").to_ascii_lowercase();
        let path = url.path();

        // Bilibili
        if host.contains("b23.tv") {
            return ParsedLink {
                raw_input: trimmed.to_string(),
                cleaned_url,
                platform: Platform::Bilibili,
                video_id: None,
                is_short_link: true,
                manual_only: false,
            };
        }
        if host.contains("bilibili.com") {
            let vid = extract_bvid_from_str(path)
                .or_else(|| extract_bvid_from_str(&cleaned_url))
                .or_else(|| extract_aid_from_str(path));
            return ParsedLink {
                raw_input: trimmed.to_string(),
                cleaned_url: match &vid {
                    Some(v) => format!("https://www.bilibili.com/video/{v}"),
                    None => cleaned_url,
                },
                platform: Platform::Bilibili,
                video_id: vid,
                is_short_link: false,
                manual_only: false,
            };
        }

        // YouTube
        if host == "youtu.be" || host.ends_with(".youtu.be") {
            let seg = path.trim_start_matches('/').split('/').next().unwrap_or("");
            let vid = if !seg.is_empty() {
                Some(seg.to_string())
            } else {
                None
            };
            return ParsedLink {
                raw_input: trimmed.to_string(),
                cleaned_url: match &vid {
                    Some(v) => format!("https://www.youtube.com/watch?v={v}"),
                    None => cleaned_url,
                },
                platform: Platform::YouTube,
                video_id: vid,
                is_short_link: false,
                manual_only: false,
            };
        }
        if host.contains("youtube.com") {
            let mut vid = url
                .query_pairs()
                .find(|(k, _)| k == "v")
                .map(|(_, v)| v.to_string());
            if vid.is_none() {
                for prefix in ["/shorts/", "/embed/", "/live/"] {
                    if let Some(rest) = path.strip_prefix(prefix) {
                        let seg = rest.split('/').next().unwrap_or("");
                        if !seg.is_empty() {
                            vid = Some(seg.to_string());
                            break;
                        }
                    }
                }
            }
            return ParsedLink {
                raw_input: trimmed.to_string(),
                cleaned_url: match &vid {
                    Some(v) => format!("https://www.youtube.com/watch?v={v}"),
                    None => cleaned_url,
                },
                platform: Platform::YouTube,
                video_id: vid,
                is_short_link: false,
                manual_only: false,
            };
        }

        // Cross-genre manual-only platforms
        if host.contains("douyin.com") || host.contains("iesdouyin.com") {
            return ParsedLink {
                raw_input: trimmed.to_string(),
                cleaned_url,
                platform: Platform::Douyin,
                video_id: None,
                is_short_link: host.contains("v.douyin.com"),
                manual_only: true,
            };
        }
        if host.contains("xiaohongshu.com") || host.contains("xhslink.com") {
            return ParsedLink {
                raw_input: trimmed.to_string(),
                cleaned_url,
                platform: Platform::Xiaohongshu,
                video_id: None,
                is_short_link: host.contains("xhslink.com"),
                manual_only: true,
            };
        }
        if host.contains("tiktok.com") {
            return ParsedLink {
                raw_input: trimmed.to_string(),
                cleaned_url,
                platform: Platform::TikTok,
                video_id: None,
                is_short_link: host.contains("vm.tiktok.com") || host.contains("vt.tiktok.com"),
                manual_only: true,
            };
        }
    }

    ParsedLink {
        raw_input: trimmed.to_string(),
        cleaned_url,
        platform: Platform::Unknown,
        video_id: None,
        is_short_link: false,
        manual_only: true,
    }
}

/// Map Bilibili `tname` (sub-category) to one of the 5 empirical tracks.
/// Returns (Track, confidence_matched).
pub fn map_bilibili_tname(tname: &str) -> (Track, bool) {
    let t = tname.trim();
    if [
        "鬼畜", "音MAD", "人力VOCALOID", "MAD", "AMV", "MMD", "手书", "综合二创", "同人", "鬼畜调教",
    ]
    .iter()
    .any(|k| t.contains(k))
    {
        return (Track::Meme, true);
    }
    if [
        "手工", "绘画", "模型", "机械", "钟表", "演奏", "木工", "手作", "折纸", "国风", "非遗",
    ]
    .iter()
    .any(|k| t.contains(k))
    {
        return (Track::Niche, true);
    }
    if [
        "游戏", "单机", "电子竞技", "网游", "桌游", "手游", "Mugen", "音游",
    ]
    .iter()
    .any(|k| t.contains(k))
    {
        return (Track::Gaming, true);
    }
    if [
        "科学", "科普", "社科", "法律", "心理", "人文", "历史", "财经", "商业", "校园", "野生技术",
        "数码", "科技", "计算机", "人工智能", "AI", "软件", "硬件", "极客", "汽车", "知识", "设计",
        "影视", "影评", "摄影", "评测",
    ]
    .iter()
    .any(|k| t.contains(k))
    {
        return (Track::KnowledgeTech, true);
    }
    if [
        "日常", "美食", "搞笑", "出行", "旅游", "三农", "家居", "萌宠", "动物", "亲子", "生活",
        "vlog", "Vlog", "VLOG", "运动", "时尚", "美妆", "穿搭", "娱乐", "舞蹈", "音乐",
    ]
    .iter()
    .any(|k| t.contains(k))
    {
        return (Track::Lifestyle, true);
    }
    (Track::Lifestyle, false)
}

/// Map YouTube `category` string to one of the 5 empirical tracks.
pub fn map_youtube_category(category: &str) -> (Track, bool) {
    let c = category.to_ascii_lowercase();
    if c.contains("gaming") {
        (Track::Gaming, true)
    } else if c.contains("science") || c.contains("tech") || c.contains("education") {
        (Track::KnowledgeTech, true)
    } else if c.contains("comedy") || c.contains("animation") || c.contains("film") {
        (Track::Meme, true)
    } else if c.contains("howto") {
        (Track::Niche, true)
    } else if c.contains("people")
        || c.contains("blog")
        || c.contains("travel")
        || c.contains("entertainment")
        || c.contains("lifestyle")
        || c.contains("pets")
        || c.contains("sports")
    {
        (Track::Lifestyle, true)
    } else {
        (Track::Lifestyle, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_bilibili_variants() {
        let p1 = parse_video_link("https://www.bilibili.com/video/BV1yUSEYdEc9/?spm_id_from=333");
        assert_eq!(p1.platform, Platform::Bilibili);
        assert_eq!(p1.video_id.as_deref(), Some("BV1yUSEYdEc9"));
        assert!(!p1.manual_only);

        let p2 = parse_video_link("【还有谁要讲故事？】 https://b23.tv/abc123XYZ 快来看");
        assert_eq!(p2.platform, Platform::Bilibili);
        assert!(p2.is_short_link);
        assert_eq!(p2.cleaned_url, "https://b23.tv/abc123XYZ");

        let p3 = parse_video_link("BV16Vap6yEGP");
        assert_eq!(p3.platform, Platform::Bilibili);
        assert_eq!(p3.video_id.as_deref(), Some("BV16Vap6yEGP"));

        let p4 = parse_video_link("https://www.bilibili.com/video/av170001/");
        assert_eq!(p4.platform, Platform::Bilibili);
        assert_eq!(p4.video_id.as_deref(), Some("av170001"));
    }

    #[test]
    fn test_parse_youtube_and_manual_platforms() {
        let y1 = parse_video_link("https://www.youtube.com/watch?v=nM21hVqvhmk&t=12s");
        assert_eq!(y1.platform, Platform::YouTube);
        assert_eq!(y1.video_id.as_deref(), Some("nM21hVqvhmk"));

        let y2 = parse_video_link("https://youtu.be/QyuKlGEKtY0");
        assert_eq!(y2.platform, Platform::YouTube);
        assert_eq!(y2.video_id.as_deref(), Some("QyuKlGEKtY0"));

        let y3 = parse_video_link("https://www.youtube.com/shorts/abcdef12345");
        assert_eq!(y3.platform, Platform::YouTube);
        assert_eq!(y3.video_id.as_deref(), Some("abcdef12345"));

        let d1 = parse_video_link("https://v.douyin.com/iRNBxyz/");
        assert_eq!(d1.platform, Platform::Douyin);
        assert!(d1.manual_only);

        let x1 = parse_video_link("https://www.xiaohongshu.com/explore/123456");
        assert_eq!(x1.platform, Platform::Xiaohongshu);
        assert!(x1.manual_only);
    }

    #[test]
    fn test_category_mapping() {
        assert_eq!(map_bilibili_tname("鬼畜调教"), (Track::Meme, true));
        assert_eq!(map_bilibili_tname("数码"), (Track::KnowledgeTech, true));
        assert_eq!(map_bilibili_tname("单机游戏"), (Track::Gaming, true));
        assert_eq!(map_bilibili_tname("手工"), (Track::Niche, true));
        assert_eq!(map_bilibili_tname("日常"), (Track::Lifestyle, true));
        assert_eq!(map_youtube_category("Science & Technology"), (Track::KnowledgeTech, true));
        assert_eq!(map_youtube_category("Gaming"), (Track::Gaming, true));
    }
}
