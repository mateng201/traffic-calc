mod api;
mod fetcher;
mod model;
mod parser;

use std::net::SocketAddr;
use std::sync::Arc;

use clap::Parser;
use tokio::net::TcpListener;

use crate::api::{router, AppState};
use crate::fetcher::{build_client, fetch_metadata};
use crate::model::{calculate, AnalysisInput};
use crate::parser::parse_video_link;

#[derive(Parser, Debug)]
#[command(name = "traffic-calc", about = "基于论文 M3b 公式的一键视频流量分析工具")]
struct Args {
    /// 指定本地 Web 服务端口（默认优先 3847，冲突自动切换）
    #[arg(short, long)]
    port: Option<u16>,

    /// 启动后不自动打开浏览器
    #[arg(long)]
    no_open: bool,

    /// 命令行一键分析模式（直接传入视频链接或 BV 号）
    #[arg(long)]
    cli: Option<String>,

    /// 命令行模式下展示分步计算过程
    #[arg(long)]
    steps: bool,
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

#[tokio::main]
async fn main() {
    let args = Args::parse();
    let client = Arc::new(build_client());

    if let Some(url) = args.cli {
        let parsed = parse_video_link(&url);
        let meta = fetch_metadata(&client, &parsed).await;
        let followers = meta.followers.unwrap_or(1_000.0);
        let share_rate = match (meta.stats.shares, meta.stats.views) {
            (Some(sh), Some(vw)) if vw > 0.0 => sh / vw,
            _ => 0.0,
        };
        let auto_viral = meta
            .stats
            .views
            .map(|v| (v >= 10_000_000.0 && v >= 10.0 * followers.max(1.0)) || (share_rate >= 0.006 && v >= 5_000_000.0))
            .unwrap_or(false);

        let input = AnalysisInput {
            platform: meta.platform,
            track: meta.inferred_track,
            followers,
            tenure_norm: meta.tenure_norm,
            tenure_label: meta.level_or_join.clone().unwrap_or_else(|| "默认".to_string()),
            vertical_purity: 0.85,
            is_positive_tier: followers >= 10_000.0,
            duration_sec: meta.duration_sec.unwrap_or(300.0),
            is_viral: auto_viral,
            is_collab: meta.is_collab_detected,
        };
        let res = calculate(&input, Some(&meta.stats));

        println!("========================================");
        println!("流量公式分析结果 ({})", res.model_name);
        println!("========================================");
        println!("平台: {} | 赛道: {}", input.platform.display_name(), input.track.display_name());
        if let Some(t) = &meta.title {
            println!("标题: {t}");
        }
        if let Some(a) = &meta.author {
            println!("作者: {a} | 粉丝: {} | 资历: {}", fmt_views(followers), input.tenure_label);
        }
        println!("常规预测播放: {}（触达率 {:.5}%）", fmt_views(res.predicted_views_base), res.predicted_reach_pct);
        println!("最终参考预测: {}（3× 误差带: {} – {}）", fmt_views(res.predicted_views_final), fmt_views(res.confidence_low), fmt_views(res.confidence_high));
        if let Some(cmp) = &res.comparison {
            println!("实际播放量  : {} | 表现倍率: {:.2}× | 结论: {}", fmt_views(cmp.actual_views), cmp.ratio, cmp.verdict);
        }
        if !meta.warnings.is_empty() {
            println!("提示:");
            for w in &meta.warnings {
                println!("  - {w}");
            }
        }
        if args.steps {
            println!("\n--- 详细计算过程 ---");
            for st in &res.steps {
                println!("\n[Step {}] {} — {}", st.step_no, st.title, st.summary);
                for line in &st.lines {
                    println!("  {line}");
                }
            }
        }
        return;
    }

    let listener = match args.port {
        Some(p) => TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], p)))
            .await
            .expect("指定端口绑定失败"),
        None => match TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 3847))).await {
            Ok(l) => l,
            Err(_) => TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
                .await
                .expect("本地端口绑定失败"),
        },
    };

    let addr = listener.local_addr().expect("获取监听地址失败");
    let url = format!("http://{addr}");
    println!("traffic-calc 已启动：{url}");
    println!("模型：M3b (N=360, R²=0.9307, Group CV R²=0.8988) · 按 Ctrl+C 退出");

    if !args.no_open {
        let _ = open::that(&url);
    }

    let app = router(AppState { client });
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .expect("Web 服务异常退出");
}
