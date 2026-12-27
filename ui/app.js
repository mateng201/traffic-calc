const $ = (id) => document.getElementById(id);

let currentMeta = null;
let currentInput = null;
let currentStats = null;

function fmtViews(v) {
  if (v === null || v === undefined || Number.isNaN(v)) return '—';
  if (v >= 1e8) return (v / 1e8).toFixed(2) + '亿';
  if (v >= 1e4) return (v / 1e4).toFixed(1) + '万';
  return Math.round(v).toLocaleString('en-US');
}

function fmtPct(v, digits = 2) {
  if (v === null || v === undefined || Number.isNaN(v)) return '—';
  return v.toFixed(digits) + '%';
}

function setBanner(text, isError = false) {
  const el = $('statusBanner');
  if (!text) {
    el.classList.add('hidden');
    return;
  }
  el.textContent = text;
  el.classList.toggle('error', isError);
  el.classList.remove('hidden');
}

function renderWarnings(warnings) {
  const box = $('warningsBox');
  if (!warnings || warnings.length === 0) {
    box.classList.add('hidden');
    return;
  }
  box.innerHTML = '<strong>提示与口径说明</strong><ul>' + warnings.map(w => `<li>${escapeHtml(w)}</li>`).join('') + '</ul>';
  box.classList.remove('hidden');
}

function escapeHtml(s) {
  return String(s ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

function syncOverrideForm(input, stats) {
  $('ovPlatform').value = input.platform;
  $('ovTrack').value = input.track;
  $('ovFollowers').value = Math.round(input.followers);
  $('ovDuration').value = Math.round(input.duration_sec);
  $('ovTenure').value = input.tenure_norm.toFixed(2);
  $('ovPurity').value = input.vertical_purity.toFixed(2);
  $('ovPurityText').textContent = input.vertical_purity.toFixed(2);
  $('ovPositive').checked = !!input.is_positive_tier;
  $('ovViral').checked = !!input.is_viral;
  $('ovCollab').checked = !!input.is_collab;
  $('ovActualViews').value = stats && stats.views ? Math.round(stats.views) : '';
}

function renderResult(meta, input, result) {
  $('resultSection').classList.remove('hidden');

  const cover = $('coverImg');
  if (meta && meta.cover_url) {
    cover.src = meta.cover_url;
    cover.classList.remove('hidden');
  } else {
    cover.classList.add('hidden');
  }

  $('platformBadge').textContent = input.platform;
  $('trackBadge').textContent = trackLabel(input.track);
  const tierBadge = $('tierBadge');
  tierBadge.textContent = input.is_positive_tier ? '制作达标层级 (isPos=1)' : '原始/冷启动层级 (isPos=0)';
  tierBadge.className = 'tag ' + (input.is_positive_tier ? 'tag-green' : 'tag-amber');
  $('collabBadge').classList.toggle('hidden', !input.is_collab);
  $('viralBadge').classList.toggle('hidden', !input.is_viral);

  $('videoTitle').textContent = (meta && meta.title) ? meta.title : '手动模拟测算情景';
  const authorParts = [];
  if (meta && meta.author) authorParts.push(`作者：${meta.author}`);
  authorParts.push(`粉丝：${fmtViews(input.followers)}`);
  authorParts.push(`资历：${input.tenure_label || input.tenure_norm.toFixed(2)}`);
  authorParts.push(`纯正度 ρ：${(input.vertical_purity * 100).toFixed(0)}%`);
  authorParts.push(`时长：${Math.round(input.duration_sec)}s`);
  if (meta && meta.category_raw) authorParts.push(`原分区：${meta.category_raw}`);
  $('videoAuthor').textContent = authorParts.join(' · ');

  $('predFinal').textContent = fmtViews(result.predicted_views_final);
  $('predReach').textContent = `占平台 MAU ${result.predicted_reach_pct.toFixed(4)}%`;
  $('predBand').textContent = `${fmtViews(result.confidence_low)} – ${fmtViews(result.confidence_high)}`;
  $('predBase').textContent = fmtViews(result.predicted_views_base);

  if (result.viral_sat_mid) {
    $('extNote').textContent = `含出圈饱和池 ${fmtViews(result.viral_sat_low)} – ${fmtViews(result.viral_sat_high)}`;
  } else if (result.collab_mid) {
    $('extNote').textContent = `含联合投稿估算 ${fmtViews(result.collab_low)} – ${fmtViews(result.collab_high)}`;
  } else {
    $('extNote').textContent = '常规稳态预测（未加出圈/联动）';
  }

  if (result.comparison) {
    const cmp = result.comparison;
    $('actualViews').textContent = fmtViews(cmp.actual_views);
    $('actualRatio').textContent = `实际/预测 = ${cmp.ratio.toFixed(2)}×（残差 ${cmp.log_residual >= 0 ? '+' : ''}${cmp.log_residual.toFixed(2)}）`;
  } else {
    $('actualViews').textContent = '—';
    $('actualRatio').textContent = '未提供实际播放量';
  }

  // Verdict & engagement
  const vc = $('verdictCard');
  if (result.comparison || result.engagement) {
    vc.classList.remove('hidden');
    const pill = $('verdictPill');
    if (result.comparison) {
      pill.textContent = result.comparison.verdict;
      pill.className = 'pill pill-' + result.comparison.verdict_level;
      pill.classList.remove('hidden');
    } else {
      pill.classList.add('hidden');
    }
    const eg = $('engagementMetrics');
    if (result.engagement) {
      const e = result.engagement;
      eg.innerHTML = [
        ['点赞率', fmtPct(e.like_rate_pct)],
        ['投币率', fmtPct(e.coin_rate_pct)],
        ['收藏率', fmtPct(e.fav_rate_pct)],
        ['评论率', fmtPct(e.comment_rate_pct, 3)],
        ['转发率', fmtPct(e.share_rate_pct)],
      ].map(([k, v]) => `<div class="eng-item"><div class="eng-k">${k}</div><div class="eng-v">${v}</div></div>`).join('');
      $('insightsList').innerHTML = e.insights.map(s => `<li>${escapeHtml(s)}</li>`).join('');
    } else {
      eg.innerHTML = '';
      $('insightsList').innerHTML = '';
    }
  } else {
    vc.classList.add('hidden');
  }

  // Render contribution chart & steps
  const activeTerms = result.terms.filter(t => t.active && t.key !== 'Intercept');
  const maxAbs = Math.max(1, ...activeTerms.map(t => Math.abs(t.contribution)));
  $('contribChart').innerHTML =
    '<div style="font-size:12px;color:#6b7280;margin-bottom:8px;">各激活因子对数贡献（绿色正向推升，红色负向压制；基准截距 β₀ = −21.6451）：</div>' +
    activeTerms.map(t => {
      const w = Math.max(2, (Math.abs(t.contribution) / maxAbs) * 100);
      const cls = t.contribution >= 0 ? 'pos' : 'neg';
      const sign = t.contribution >= 0 ? '+' : '';
      return `<div class="contrib-row">
        <div class="contrib-label" title="${escapeHtml(t.label)}">${escapeHtml(t.label)}</div>
        <div class="contrib-track"><div class="contrib-bar ${cls}" style="width:${w.toFixed(1)}%"></div></div>
        <div class="contrib-val">${sign}${t.contribution.toFixed(3)}</div>
      </div>`;
    }).join('');

  $('stepsList').innerHTML = result.steps.map(st => `
    <div class="step-item">
      <div class="step-head">
        <span class="step-num">Step ${st.step_no}</span>
        <span class="step-title">${escapeHtml(st.title)}</span>
        <span class="step-summary">${escapeHtml(st.summary)}</span>
      </div>
      <pre class="step-lines">${escapeHtml(st.lines.join('\n'))}</pre>
    </div>
  `).join('');

  syncOverrideForm(input, currentStats);
}

function trackLabel(t) {
  return {
    Gaming: '游戏区 (Gaming)',
    KnowledgeTech: '泛知识科技',
    Lifestyle: '生活 Vlog',
    Meme: '二创鬼畜 Meme',
    Niche: '小众垂类',
  }[t] || t;
}

async function runAnalyze(url) {
  const btn = $('analyzeBtn');
  btn.disabled = true;
  btn.textContent = '分析中…';
  setBanner('正在解析链接并拉取公开元数据…');
  try {
    const resp = await fetch('/api/analyze', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ url }),
    });
    const data = await resp.json();
    currentMeta = data.meta;
    currentInput = data.input_used;
    currentStats = data.meta.stats;
    renderWarnings(data.meta.warnings);
    renderResult(currentMeta, currentInput, data.result);
    setBanner('');
  } catch (err) {
    setBanner('请求失败：' + err.message, true);
  } finally {
    btn.disabled = false;
    btn.textContent = '一键分析';
  }
}

async function runRecalculate() {
  const actualRaw = $('ovActualViews').value.trim();
  const actualViews = actualRaw === '' ? null : Number(actualRaw);
  const input = {
    platform: $('ovPlatform').value,
    track: $('ovTrack').value,
    followers: Math.max(0, Number($('ovFollowers').value) || 0),
    tenure_norm: Math.min(1, Math.max(0, Number($('ovTenure').value) || 0)),
    tenure_label: `归一化 ${Number($('ovTenure').value || 0).toFixed(2)}`,
    vertical_purity: Math.min(1, Math.max(0.01, Number($('ovPurity').value) || 0.85)),
    is_positive_tier: $('ovPositive').checked,
    duration_sec: Math.max(1, Number($('ovDuration').value) || 300),
    is_viral: $('ovViral').checked,
    is_collab: $('ovCollab').checked,
  };
  const stats = currentStats ? { ...currentStats, views: actualViews } : (actualViews !== null ? { views: actualViews } : null);
  currentInput = input;
  currentStats = stats;

  try {
    const resp = await fetch('/api/calculate', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ input, stats }),
    });
    const data = await resp.json();
    renderResult(currentMeta, input, data.result);
  } catch (err) {
    setBanner('重算失败：' + err.message, true);
  }
}

$('analyzeForm').addEventListener('submit', (e) => {
  e.preventDefault();
  const url = $('urlInput').value.trim();
  if (!url) {
    setBanner('请先粘贴视频链接或 BV 号，或点击“纯手动模拟计算”。', true);
    return;
  }
  runAnalyze(url);
});

document.querySelectorAll('.chip[data-url]').forEach((btn) => {
  btn.addEventListener('click', () => {
    $('urlInput').value = btn.dataset.url;
    runAnalyze(btn.dataset.url);
  });
});

$('manualModeBtn').addEventListener('click', () => {
  currentMeta = { title: '手动模拟测算情景', author: null, cover_url: null, category_raw: null, warnings: [] };
  currentStats = null;
  currentInput = {
    platform: 'Bilibili',
    track: 'Gaming',
    followers: 100000,
    tenure_norm: 0.8,
    tenure_label: 'LV5 (模拟)',
    vertical_purity: 0.9,
    is_positive_tier: true,
    duration_sec: 900,
    is_viral: false,
    is_collab: false,
  };
  renderWarnings([]);
  $('overridePanel').classList.remove('hidden');
  syncOverrideForm(currentInput, null);
  runRecalculate();
});

$('showStepsToggle').addEventListener('change', (e) => {
  $('stepsPanel').classList.toggle('hidden', !e.target.checked);
});

$('toggleOverrideBtn').addEventListener('click', () => {
  const hidden = $('overridePanel').classList.toggle('hidden');
  $('toggleOverrideBtn').textContent = hidden ? '展开参数微调 / What-If 模拟' : '收起参数微调面板';
});

$('ovPurity').addEventListener('input', (e) => {
  $('ovPurityText').textContent = Number(e.target.value).toFixed(2);
});

$('recalcBtn').addEventListener('click', runRecalculate);
