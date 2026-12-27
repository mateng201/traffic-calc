use serde::{Deserialize, Serialize};

use crate::parser::{Platform, Track};

/// Exact full-precision OLS-fitted M3b coefficients from `validate_derived_formula.mjs` (N=360, R²=0.9307, Group CV R²=0.8988).
pub const M3B_BETAS: [f64; 16] = [
    -21.6451000769789,    // 0: Intercept
    -1.478153753290259,   // 1: isYouTube
    1.0186349574369191,   // 2: Knowledge
    0.575066870123932,    // 3: Lifestyle
    3.014751420874639,    // 4: Meme
    0.8255168944143755,   // 5: Niche
    -0.8888901499496527,  // 6: YT_x_Knowledge
    -1.4124790856476332,  // 7: YT_x_Lifestyle
    -3.642865640723392,   // 8: YT_x_Meme
    -0.1845620401929093,  // 9: YT_x_Niche
    0.819953437771778,    // 10: ln(F+10)
    -0.5487145571064834,  // 11: ln(Tenure+0.1)
    3.238376373341384,    // 12: ln(Purity+0.1)
    1.9273552117305175,   // 13: isPositiveTier
    0.10045798492003596,  // 14: ln(Duration+1)
    1.0659385726292077,   // 15: isViral
];

/// Empirical Bilibili viral saturation pool rates (% of U_p), from paper Table 3-9 & Section 4.4.
pub const VIRAL_SAT_LOW_PCT: f64 = 0.0295;
pub const VIRAL_SAT_MID_PCT: f64 = 0.0370;
pub const VIRAL_SAT_HIGH_PCT: f64 = 0.0446;

/// Empirical co-creation / joint-upload multiplier bounds from ChinaBOY OOF backtest (Table 5-4).
pub const COLLAB_MULT_LOW: f64 = 3.7;
pub const COLLAB_MULT_MID: f64 = 4.8;
pub const COLLAB_MULT_HIGH: f64 = 6.7;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoStats {
    pub views: Option<f64>,
    pub likes: Option<f64>,
    pub coins: Option<f64>,
    pub favorites: Option<f64>,
    pub shares: Option<f64>,
    pub comments: Option<f64>,
    pub danmaku: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalysisInput {
    pub platform: Platform,
    pub track: Track,
    pub followers: f64,
    /// Normalized tenure in [0, 1] (Bilibili: (level-1)/5; YouTube: min(1, age_years/18))
    pub tenure_norm: f64,
    /// Original human-readable tenure note (e.g., "LV6" or "2014-06-16 (12.5年)")
    pub tenure_label: String,
    /// Vertical purity ρ in [0.05, 1.0]
    pub vertical_purity: f64,
    /// Packaging / production quality cold-start tier (0 = negative/raw, 1 = polished/positive)
    pub is_positive_tier: bool,
    /// Duration in seconds
    pub duration_sec: f64,
    /// Viral gate V ∈ {0, 1}
    pub is_viral: bool,
    /// Joint-upload / cross-IP collaboration toggle
    pub is_collab: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TermContribution {
    pub key: String,
    pub label: String,
    pub formula: String,
    pub x_val: f64,
    pub beta: f64,
    pub contribution: f64,
    pub multiplier: f64,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalcStep {
    pub step_no: u8,
    pub title: String,
    pub summary: String,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngagementCheckup {
    pub like_rate_pct: Option<f64>,
    pub coin_rate_pct: Option<f64>,
    pub fav_rate_pct: Option<f64>,
    pub comment_rate_pct: Option<f64>,
    pub share_rate_pct: Option<f64>,
    pub insights: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActualComparison {
    pub actual_views: f64,
    pub reference_predicted_views: f64,
    pub ratio: f64,
    pub log_residual: f64,
    pub verdict: String,
    pub verdict_level: String, // "above" | "normal" | "below"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalculationResult {
    pub model_name: String,
    pub platform_mau: f64,
    pub ln_reach: f64,
    pub predicted_reach_pct: f64,
    pub predicted_views_base: f64,
    pub predicted_views_final: f64,
    pub confidence_low: f64,
    pub confidence_high: f64,
    pub viral_sat_low: Option<f64>,
    pub viral_sat_mid: Option<f64>,
    pub viral_sat_high: Option<f64>,
    pub collab_low: Option<f64>,
    pub collab_mid: Option<f64>,
    pub collab_high: Option<f64>,
    pub terms: Vec<TermContribution>,
    pub steps: Vec<CalcStep>,
    pub comparison: Option<ActualComparison>,
    pub engagement: Option<EngagementCheckup>,
}

pub fn tenure_from_bili_level(level: u8) -> (f64, String) {
    let clamped = level.clamp(1, 6);
    (((clamped as f64) - 1.0) / 5.0, format!("LV{clamped}"))
}

pub fn tenure_from_years(years: f64) -> (f64, String) {
    let y = years.max(0.1);
    ((y / 18.0).min(1.0), format!("{y:.1}年"))
}

fn fmt_views(v: f64) -> String {
    if v >= 100_000_000.0 {
        format!("{:.2}亿", v / 100_000_000.0)
    } else if v >= 10_000.0 {
        format!("{:.1}万", v / 10_000.0)
    } else {
        format!("{}", v.round() as i64)
    }
}

pub fn calculate(input: &AnalysisInput, stats: Option<&VideoStats>) -> CalculationResult {
    let mau = input.platform.mau();
    let is_yt = if input.platform.is_global_model_baseline() { 1.0 } else { 0.0 };

    let d_know = if input.track == Track::KnowledgeTech { 1.0 } else { 0.0 };
    let d_life = if input.track == Track::Lifestyle { 1.0 } else { 0.0 };
    let d_meme = if input.track == Track::Meme { 1.0 } else { 0.0 };
    let d_niche = if input.track == Track::Niche { 1.0 } else { 0.0 };

    let f_clean = input.followers.max(0.0);
    let tenure_clean = input.tenure_norm.clamp(0.0, 1.0);
    let purity_clean = input.vertical_purity.clamp(0.01, 1.0);
    let dur_clean = input.duration_sec.max(1.0);
    let is_pos = if input.is_positive_tier { 1.0 } else { 0.0 };
    let is_vir = if input.is_viral { 1.0 } else { 0.0 };

    let x: [f64; 16] = [
        1.0,
        is_yt,
        d_know,
        d_life,
        d_meme,
        d_niche,
        is_yt * d_know,
        is_yt * d_life,
        is_yt * d_meme,
        is_yt * d_niche,
        (f_clean + 10.0).ln(),
        (tenure_clean + 0.1).ln(),
        (purity_clean + 0.1).ln(),
        is_pos,
        (dur_clean + 1.0).ln(),
        is_vir,
    ];

    let specs: [(&str, &str, String); 16] = [
        ("Intercept", "基准截距 (B站游戏区)", "1".to_string()),
        ("isYouTube", "平台固定效应 (全球大盘基准)", format!("isGlobal = {is_yt:.0}")),
        ("Knowledge", "赛道固定效应 (泛知识科技)", format!("I_know = {d_know:.0}")),
        ("Lifestyle", "赛道固定效应 (生活 Vlog)", format!("I_life = {d_life:.0}")),
        ("Meme", "赛道固定效应 (二创鬼畜 Meme)", format!("I_meme = {d_meme:.0}")),
        ("Niche", "赛道固定效应 (小众垂类)", format!("I_niche = {d_niche:.0}")),
        ("YT_x_Knowledge", "交互项 (全球×泛知识)", format!("{is_yt:.0}×{d_know:.0}")),
        ("YT_x_Lifestyle", "交互项 (全球×生活)", format!("{is_yt:.0}×{d_life:.0}")),
        ("YT_x_Meme", "交互项 (全球×鬼畜)", format!("{is_yt:.0}×{d_meme:.0}")),
        ("YT_x_Niche", "交互项 (全球×小众)", format!("{is_yt:.0}×{d_niche:.0}")),
        ("ln(F+10)", "有效粉丝权威 ln(F+10)", format!("ln({f_clean:.0}+10)")),
        ("ln(Tenure+0.1)", "资历等级 ln(Tenure+0.1)", format!("ln({tenure_clean:.2}+0.1)")),
        ("ln(Purity+0.1)", "垂直纯正度 ln(ρ+0.1)", format!("ln({purity_clean:.2}+0.1)")),
        ("isPositiveTier", "制作包装/冷启动达标层级", format!("isPos = {is_pos:.0}")),
        ("ln(Duration+1)", "时长修正 ln(Duration+1)", format!("ln({dur_clean:.0}+1)")),
        ("isViral", "M3b 乘性出圈修正项", format!("V = {is_vir:.0}")),
    ];

    let mut terms = Vec::with_capacity(16);
    let mut ln_reach_no_viral = 0.0;
    let mut ln_reach = 0.0;

    for i in 0..16 {
        let contrib = M3B_BETAS[i] * x[i];
        ln_reach += contrib;
        if i < 15 {
            ln_reach_no_viral += contrib;
        }
        terms.push(TermContribution {
            key: specs[i].0.to_string(),
            label: specs[i].1.to_string(),
            formula: specs[i].2.clone(),
            x_val: x[i],
            beta: M3B_BETAS[i],
            contribution: contrib,
            multiplier: contrib.exp(),
            active: x[i].abs() > 1e-12,
        });
    }

    let reach_base = ln_reach_no_viral.exp();
    let views_base = (reach_base * mau).round();

    let reach_m3b = ln_reach.exp();
    let views_m3b = (reach_m3b * mau).round();

    // Optional extensions per paper Section 4.4 & 5.3
    let (viral_sat_low, viral_sat_mid, viral_sat_high) = if input.is_viral {
        if input.platform.is_global_model_baseline() {
            // Global multi-language addressable pool is much broader; keep M3b multiplier + reference note
            (
                Some(views_m3b),
                Some((views_base + mau * 0.015).round()),
                Some((views_base + mau * 0.030).round()),
            )
        } else {
            (
                Some((views_base + mau * VIRAL_SAT_LOW_PCT).round()),
                Some((views_base + mau * VIRAL_SAT_MID_PCT).round()),
                Some((views_base + mau * VIRAL_SAT_HIGH_PCT).round()),
            )
        }
    } else {
        (None, None, None)
    };

    let base_for_final = if input.is_viral && !input.platform.is_global_model_baseline() {
        viral_sat_mid.unwrap_or(views_m3b)
    } else {
        views_m3b
    };

    let (collab_low, collab_mid, collab_high) = if input.is_collab {
        (
            Some((views_base * COLLAB_MULT_LOW).round()),
            Some((views_base * COLLAB_MULT_MID).round()),
            Some((views_base * COLLAB_MULT_HIGH).round()),
        )
    } else {
        (None, None, None)
    };

    let predicted_views_final = if input.is_collab && !input.is_viral {
        collab_mid.unwrap_or(base_for_final)
    } else {
        base_for_final
    };

    // Group CV empirical median error band is ~3.0x-3.1x (Section 5.1)
    let confidence_low = (predicted_views_final / 3.0).round();
    let confidence_high = (predicted_views_final * 3.0).round();

    // Engagement checkup
    let engagement = stats.and_then(|s| {
        let v = s.views?;
        if v <= 0.0 {
            return None;
        }
        let like_rate_pct = s.likes.map(|n| (n / v) * 100.0);
        let coin_rate_pct = s.coins.map(|n| (n / v) * 100.0);
        let fav_rate_pct = s.favorites.map(|n| (n / v) * 100.0);
        let comment_rate_pct = s.comments.map(|n| (n / v) * 100.0);
        let share_rate_pct = s.shares.map(|n| (n / v) * 100.0);

        let mut insights = Vec::new();
        if let Some(lr) = like_rate_pct {
            if lr >= 8.0 && v < 10_000.0 {
                insights.push(format!(
                    "触发“点赞率假象”提醒：点赞率达 {lr:.2}%，但总播放仅 {}，论文实证表明小流量池高赞不直接撬动破圈池，需提升投币/收藏/完播与封面点击。",
                    fmt_views(v)
                ));
            } else if lr < 3.0 && v >= 1_000_000.0 {
                insights.push(format!(
                    "典型破圈稀释特征：大流量池路人涌入导致点赞率回落至 {lr:.2}%，属于健康出圈信号。"
                ));
            }
        }
        if let Some(cr) = coin_rate_pct {
            if cr >= 1.5 {
                insights.push(format!("高投币背书（{cr:.2}%）：论文中投币率与超额粉播比相关性最强（r=+0.449）。"));
            }
        }
        if let Some(fr) = fav_rate_pct {
            if fr >= 2.0 {
                insights.push(format!("长效收藏价值突出（{fr:.2}%）：有利于持续获得搜索与推荐长尾流量。"));
            }
        }
        if let Some(sr) = share_rate_pct {
            if sr >= 0.5 {
                insights.push(format!("高转发裂变潜质（{sr:.2}%）：已接近出圈传播核心特征（如《还有谁要讲故事？》0.70%）。"));
            }
        }
        if let Some(cmr) = comment_rate_pct {
            if cmr >= 0.25 {
                insights.push(format!("深度评论活跃（{cmr:.3}%）：全样本回归中评论率弹性 β=+0.3100（t=3.04）。"));
            }
        }
        if insights.is_empty() {
            insights.push("互动结构处于常规区间，建议结合完播率与封面 CTR 综合复盘。".to_string());
        }

        Some(EngagementCheckup {
            like_rate_pct,
            coin_rate_pct,
            fav_rate_pct,
            comment_rate_pct,
            share_rate_pct,
            insights,
        })
    });

    // Actual vs predicted comparison
    let comparison = stats.and_then(|s| {
        let actual = s.views?;
        if actual <= 0.0 || predicted_views_final <= 0.0 {
            return None;
        }
        let ratio = actual / predicted_views_final;
        let log_residual = ratio.ln();
        let (verdict, verdict_level) = if ratio >= 3.0 {
            ("显著超预期（破圈 / 强选题 / 联动红利）".to_string(), "above".to_string())
        } else if ratio >= 0.33 {
            ("符合模型稳态预期（3倍误差带内）".to_string(), "normal".to_string())
        } else {
            ("低于模型预期（冷启动未过门槛 / 死粉折损 / 连载衰减）".to_string(), "below".to_string())
        };
        Some(ActualComparison {
            actual_views: actual,
            reference_predicted_views: predicted_views_final,
            ratio,
            log_residual,
            verdict,
            verdict_level,
        })
    });

    // Step-by-step calculation breakdown
    let mut step3_lines = Vec::new();
    for t in &terms {
        if t.active {
            step3_lines.push(format!(
                "{:<16} | {} = {:.4} × β({:+.4}) = {:+.4}  (等效乘数 {:.3}×)",
                t.key, t.formula, t.x_val, t.beta, t.contribution, t.multiplier
            ));
        }
    }

    let mut step5_lines = Vec::new();
    if input.is_viral {
        if let Some(mid) = viral_sat_mid {
            step5_lines.push(format!(
                "已开启出圈门控 (V=1)：叠加平台饱和池中值后约为 {}（区间 {} – {}）",
                fmt_views(mid),
                fmt_views(viral_sat_low.unwrap_or(mid)),
                fmt_views(viral_sat_high.unwrap_or(mid))
            ));
        }
    } else {
        step5_lines.push("未触发出圈门控 (V=0)：保持常规基本盘触达率。".to_string());
    }
    if input.is_collab {
        if let Some(mid) = collab_mid {
            step5_lines.push(format!(
                "已开启联合投稿乘数 (C_collab)：按中国BOY实证中位 4.8×（3.7×–6.7×）估算约为 {}（区间 {} – {}）",
                fmt_views(mid),
                fmt_views(collab_low.unwrap_or(mid)),
                fmt_views(collab_high.unwrap_or(mid))
            ));
        }
    }
    if let Some(ref cmp) = comparison {
        step5_lines.push(format!(
            "实际 vs 预期：实际 {} ÷ 预测 {} = {:.2}×（对数残差 {:+.3}）→ {}",
            fmt_views(cmp.actual_views),
            fmt_views(cmp.reference_predicted_views),
            cmp.ratio,
            cmp.log_residual,
            cmp.verdict
        ));
    }

    let steps = vec![
        CalcStep {
            step_no: 1,
            title: "平台大盘与输入特征读取".to_string(),
            summary: format!("{} · {}", input.platform.display_name(), input.track.display_name()),
            lines: vec![
                format!("平台活跃用户基数 U_p = {} ({:.0})", fmt_views(mau), mau),
                format!("赛道宏观盘子参考系数 R_rel = {:.3}（泛知识=1.000）", input.track.macro_r_rel()),
                format!("有效粉丝数 F = {} ({:.0})", fmt_views(f_clean), f_clean),
                format!("账号资历 Tenure = {:.2}（{}）", tenure_clean, input.tenure_label),
                format!("垂直纯正度 ρ = {:.2}（{:.0}%）", purity_clean, purity_clean * 100.0),
                format!("制作包装层级 isPositiveTier = {}（{}）", is_pos as i32, if input.is_positive_tier { "达标/头部风格" } else { "原始/未过冷启动" }),
                format!("视频时长 Duration = {:.0} 秒（{:.1} 分钟）", dur_clean, dur_clean / 60.0),
            ],
        },
        CalcStep {
            step_no: 2,
            title: "对数变换与固定效应虚拟变量编码".to_string(),
            summary: "将乘性幂律公式两端取自然对数 ln，转化为线性加总".to_string(),
            lines: vec![
                format!("ln(F + 10) = ln({:.0}) = {:.4}", f_clean + 10.0, (f_clean + 10.0).ln()),
                format!("ln(Tenure + 0.1) = ln({:.2}) = {:.4}", tenure_clean + 0.1, (tenure_clean + 0.1).ln()),
                format!("ln(ρ + 0.1) = ln({:.2}) = {:.4}", purity_clean + 0.1, (purity_clean + 0.1).ln()),
                format!("ln(Duration + 1) = ln({:.0}) = {:.4}", dur_clean + 1.0, (dur_clean + 1.0).ln()),
                format!("激活固定效应：isGlobal={is_yt:.0}, Know={d_know:.0}, Life={d_life:.0}, Meme={d_meme:.0}, Niche={d_niche:.0}"),
            ],
        },
        CalcStep {
            step_no: 3,
            title: "逐项代入 M3b 对数方程（加法贡献明细）".to_string(),
            summary: format!("仅展示当前激活项（x ≠ 0），对数总和 Σβx = {ln_reach:+.4}"),
            lines: step3_lines,
        },
        CalcStep {
            step_no: 4,
            title: "指数还原触达率并乘上平台大盘 U_p".to_string(),
            summary: format!("常规触达率 {:.5}% → 常规预测播放 {}", reach_base * 100.0, fmt_views(views_base)),
            lines: vec![
                format!("不含出圈项 Σβx_base = {ln_reach_no_viral:+.4}"),
                format!("常规触达率 Reach_base = exp({ln_reach_no_viral:+.4}) = {:.6}（{:.5}%）", reach_base, reach_base * 100.0),
                format!("常规预测播放 = Reach_base × U_p = {:.6} × {:.0} ≈ {}", reach_base, mau, fmt_views(views_base)),
                format!("M3b 原式含 V 预测 = exp({ln_reach:+.4}) × U_p ≈ {}", fmt_views(views_m3b)),
                format!("按 Group CV 3× 误差带估算：{} – {}", fmt_views(confidence_low), fmt_views(confidence_high)),
            ],
        },
        CalcStep {
            step_no: 5,
            title: "出圈饱和上限 / 联合投稿修正与实际诊断".to_string(),
            summary: format!("最终参考输出：{}", fmt_views(predicted_views_final)),
            lines: step5_lines,
        },
    ];

    CalculationResult {
        model_name: "M3b (Fixed Effects + Interaction, N=360, R²=0.9307)".to_string(),
        platform_mau: mau,
        ln_reach,
        predicted_reach_pct: (predicted_views_final / mau) * 100.0,
        predicted_views_base: views_base,
        predicted_views_final,
        confidence_low,
        confidence_high,
        viral_sat_low,
        viral_sat_mid,
        viral_sat_high,
        collab_low,
        collab_mid,
        collab_high,
        terms,
        steps,
        comparison,
        engagement,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_matches_paper_chinaboy_solo_gaming() {
        // Paper Table 5-4: 千万别让蛋糕掉了！ (10,787,728 followers, LV6, 01:14:42 = 4482s, ρ=0.75) => 821,131
        let input = AnalysisInput {
            platform: Platform::Bilibili,
            track: Track::Gaming,
            followers: 10_787_728.0,
            tenure_norm: 1.0,
            tenure_label: "LV6".to_string(),
            vertical_purity: 0.75,
            is_positive_tier: true,
            duration_sec: 4482.0,
            is_viral: false,
            is_collab: false,
        };
        let res = calculate(&input, None);
        let diff = (res.predicted_views_base - 821_131.0).abs();
        assert!(diff <= 10.0, "expected ~821131, got {}", res.predicted_views_base);
    }

    #[test]
    fn test_matches_paper_chinaboy_solo_lifestyle() {
        // Paper Table 5-4: 我每天都在干嘛 (07:07 = 427s, ρ=0.60) => 614,636
        let input = AnalysisInput {
            platform: Platform::Bilibili,
            track: Track::Lifestyle,
            followers: 10_787_728.0,
            tenure_norm: 1.0,
            tenure_label: "LV6".to_string(),
            vertical_purity: 0.60,
            is_positive_tier: true,
            duration_sec: 427.0,
            is_viral: false,
            is_collab: false,
        };
        let res = calculate(&input, None);
        let diff = (res.predicted_views_base - 614_636.0).abs();
        assert!(diff <= 10.0, "expected ~614636, got {}", res.predicted_views_base);
    }

    #[test]
    fn test_viral_and_collab_extensions_and_boundaries() {
        let zero = AnalysisInput {
            platform: Platform::Bilibili,
            track: Track::Niche,
            followers: 0.0,
            tenure_norm: 0.0,
            tenure_label: "LV1".to_string(),
            vertical_purity: 0.05,
            is_positive_tier: false,
            duration_sec: 60.0,
            is_viral: false,
            is_collab: false,
        };
        let zres = calculate(&zero, None);
        assert!(zres.predicted_views_base >= 0.0);
        assert!(zres.predicted_views_base.is_finite());

        let viral = AnalysisInput {
            platform: Platform::Bilibili,
            track: Track::Meme,
            followers: 346_140.0,
            tenure_norm: 1.0,
            tenure_label: "LV6".to_string(),
            vertical_purity: 0.95,
            is_positive_tier: true,
            duration_sec: 33.0,
            is_viral: true,
            is_collab: false,
        };
        let vres = calculate(&viral, None);
        assert!(vres.viral_sat_mid.unwrap() > 14_000_000.0);
        assert!(vres.viral_sat_mid.unwrap() < 22_000_000.0);
    }
}
