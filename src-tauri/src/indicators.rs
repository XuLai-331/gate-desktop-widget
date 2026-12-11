use crate::models::{AssetDirection, Candle, TimeframeSignal};

pub fn calc_ema_series(values: &[f64], period: usize) -> Vec<f64> {
    if values.is_empty() || period == 0 {
        return Vec::new();
    }
    let k = 2.0 / (period as f64 + 1.0);
    let mut out = Vec::with_capacity(values.len());
    let mut ema = values[0];
    out.push(ema);
    for &v in &values[1..] {
        ema = v * k + ema * (1.0 - k);
        out.push(ema);
    }
    out
}

pub fn calc_rsi(closes: &[f64], period: usize) -> f64 {
    if closes.len() <= period {
        return 50.0;
    }
    let mut gains = 0.0;
    let mut losses = 0.0;
    for i in 1..=period {
        let diff = closes[i] - closes[i - 1];
        if diff >= 0.0 {
            gains += diff;
        } else {
            losses -= diff;
        }
    }
    let mut avg_gain = gains / period as f64;
    let mut avg_loss = losses / period as f64;

    for i in (period + 1)..closes.len() {
        let diff = closes[i] - closes[i - 1];
        let g = if diff > 0.0 { diff } else { 0.0 };
        let l = if diff < 0.0 { -diff } else { 0.0 };
        avg_gain = (avg_gain * (period as f64 - 1.0) + g) / period as f64;
        avg_loss = (avg_loss * (period as f64 - 1.0) + l) / period as f64;
    }

    if avg_loss == 0.0 {
        return 100.0;
    }
    let rs = avg_gain / avg_loss;
    100.0 - (100.0 / (1.0 + rs))
}

pub fn calc_bollinger(closes: &[f64], period: usize, mult: f64) -> (f64, f64, f64) {
    if closes.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    let slice = if closes.len() >= period {
        &closes[closes.len() - period..]
    } else {
        closes
    };
    let n = slice.len() as f64;
    let mean = slice.iter().sum::<f64>() / n;
    let variance = slice.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n;
    let std = variance.sqrt();
    (mean + mult * std, mean, mean - mult * std)
}

pub fn calc_atr_and_adx(candles: &[Candle], period: usize) -> (f64, f64) {
    if candles.len() <= period + 1 {
        return (0.0, 0.0);
    }
    let mut trs = Vec::with_capacity(candles.len() - 1);
    let mut plus_dms = Vec::with_capacity(candles.len() - 1);
    let mut minus_dms = Vec::with_capacity(candles.len() - 1);

    for i in 1..candles.len() {
        let c = &candles[i];
        let p = &candles[i - 1];
        let tr = (c.high - c.low)
            .max((c.high - p.close).abs())
            .max((c.low - p.close).abs());
        let up_move = c.high - p.high;
        let down_move = p.low - c.low;
        let plus_dm = if up_move > down_move && up_move > 0.0 {
            up_move
        } else {
            0.0
        };
        let minus_dm = if down_move > up_move && down_move > 0.0 {
            down_move
        } else {
            0.0
        };
        trs.push(tr);
        plus_dms.push(plus_dm);
        minus_dms.push(minus_dm);
    }

    let mut sm_tr: f64 = trs[..period].iter().sum();
    let mut sm_plus: f64 = plus_dms[..period].iter().sum();
    let mut sm_minus: f64 = minus_dms[..period].iter().sum();

    let mut dxs = Vec::new();
    for i in period..trs.len() {
        sm_tr = sm_tr - (sm_tr / period as f64) + trs[i];
        sm_plus = sm_plus - (sm_plus / period as f64) + plus_dms[i];
        sm_minus = sm_minus - (sm_minus / period as f64) + minus_dms[i];
        if sm_tr > 0.0 {
            let plus_di = 100.0 * sm_plus / sm_tr;
            let minus_di = 100.0 * sm_minus / sm_tr;
            let sum_di = plus_di + minus_di;
            if sum_di > 0.0 {
                dxs.push(100.0 * (plus_di - minus_di).abs() / sum_di);
            }
        }
    }

    let atr = sm_tr / period as f64;
    let adx = if dxs.is_empty() {
        0.0
    } else if dxs.len() <= period {
        dxs.iter().sum::<f64>() / dxs.len() as f64
    } else {
        let mut adx_val = dxs[..period].iter().sum::<f64>() / period as f64;
        for &dx in &dxs[period..] {
            adx_val = (adx_val * (period as f64 - 1.0) + dx) / period as f64;
        }
        adx_val
    };

    (atr, adx)
}

pub fn calc_vwap(candles: &[Candle]) -> Option<f64> {
    let mut pv = 0.0;
    let mut vol = 0.0;
    for c in candles {
        let typical = (c.high + c.low + c.close) / 3.0;
        pv += typical * c.volume;
        vol += c.volume;
    }
    if vol > 0.0 {
        Some(pv / vol)
    } else {
        None
    }
}

pub fn evaluate_timeframe(interval: &str, label: &str, candles: &[Candle]) -> TimeframeSignal {
    let closes: Vec<f64> = candles.iter().map(|c| c.close).collect();
    let last_close = *closes.last().unwrap_or(&0.0);

    let ema12_s = calc_ema_series(&closes, 12);
    let ema26_s = calc_ema_series(&closes, 26);
    let ema12 = *ema12_s.last().unwrap_or(&last_close);
    let ema26 = *ema26_s.last().unwrap_or(&last_close);

    let dif_s: Vec<f64> = ema12_s
        .iter()
        .zip(ema26_s.iter())
        .map(|(a, b)| a - b)
        .collect();
    let dea_s = calc_ema_series(&dif_s, 9);
    let macd_dif = *dif_s.last().unwrap_or(&0.0);
    let macd_dea = *dea_s.last().unwrap_or(&0.0);
    let macd_hist = macd_dif - macd_dea;

    let rsi14 = calc_rsi(&closes, 14);
    let (bb_upper, bb_mid, bb_lower) = calc_bollinger(&closes, 20, 2.0);
    let (atr14, adx14) = calc_atr_and_adx(candles, 14);

    let rel_volume = if candles.len() >= 21 {
        let avg_vol: f64 = candles[candles.len() - 21..candles.len() - 1]
            .iter()
            .map(|c| c.volume)
            .sum::<f64>()
            / 20.0;
        if avg_vol > 0.0 {
            candles.last().map(|c| c.volume / avg_vol).unwrap_or(1.0)
        } else {
            1.0
        }
    } else {
        1.0
    };

    let mut score: i32 = 0;
    let mut reasons = Vec::new();

    if ema12 > ema26 {
        score += 1;
        reasons.push("EMA12 > EMA26（短均线多头排列）".to_string());
    } else if ema12 < ema26 {
        score -= 1;
        reasons.push("EMA12 < EMA26（短均线空头排列）".to_string());
    }

    if macd_hist > 0.0 {
        score += 1;
        reasons.push("MACD 柱体为正（多头动能）".to_string());
    } else if macd_hist < 0.0 {
        score -= 1;
        reasons.push("MACD 柱体为负（空头动能）".to_string());
    }

    if rsi14 >= 55.0 && rsi14 <= 75.0 {
        score += 1;
        reasons.push(format!("RSI14={rsi14:.1} 处于强势多头区间"));
    } else if rsi14 <= 45.0 && rsi14 >= 25.0 {
        score -= 1;
        reasons.push(format!("RSI14={rsi14:.1} 处于弱势空头区间"));
    } else if rsi14 > 75.0 {
        reasons.push(format!("RSI14={rsi14:.1} 偏超买，警惕回撤"));
    } else if rsi14 < 25.0 {
        reasons.push(format!("RSI14={rsi14:.1} 偏超卖，警惕反弹"));
    }

    if last_close > bb_mid {
        score += 1;
        reasons.push("收盘位于布林中轨上方".to_string());
    } else if last_close < bb_mid {
        score -= 1;
        reasons.push("收盘位于布林中轨下方".to_string());
    }

    if adx14 >= 20.0 {
        reasons.push(format!("ADX14={adx14:.1} 趋势强度有效"));
    } else {
        reasons.push(format!("ADX14={adx14:.1} 偏震荡"));
    }

    let bias = if score >= 2 {
        "多".to_string()
    } else if score <= -2 {
        "空".to_string()
    } else {
        "观望".to_string()
    };

    TimeframeSignal {
        interval: interval.to_string(),
        label: label.to_string(),
        bias,
        score,
        rsi14,
        ema12,
        ema26,
        macd_dif,
        macd_dea,
        macd_hist,
        bb_upper,
        bb_mid,
        bb_lower,
        adx14,
        atr14,
        rel_volume,
        reasons,
    }
}

pub fn synthesize_direction(symbol: &str, timeframes: Vec<TimeframeSignal>) -> AssetDirection {
    let bull = timeframes.iter().filter(|t| t.bias == "多").count();
    let bear = timeframes.iter().filter(|t| t.bias == "空").count();
    let stale = timeframes.len() < 4;

    let (overall, aligned_count, summary) = if stale {
        (
            "观望".to_string(),
            0,
            "部分周期 K 线暂缺，暂缓形成方向".to_string(),
        )
    } else if bull >= 3 {
        let labels: Vec<&str> = timeframes
            .iter()
            .filter(|t| t.bias == "多")
            .map(|t| t.label.as_str())
            .collect();
        (
            "适合做多".to_string(),
            bull,
            format!("{} 个周期共振偏多（{}）", bull, labels.join("/")),
        )
    } else if bear >= 3 {
        let labels: Vec<&str> = timeframes
            .iter()
            .filter(|t| t.bias == "空")
            .map(|t| t.label.as_str())
            .collect();
        (
            "适合做空".to_string(),
            bear,
            format!("{} 个周期共振偏空（{}）", bear, labels.join("/")),
        )
    } else {
        (
            "观望".to_string(),
            bull.max(bear),
            format!("多空分歧（多 {bull} / 空 {bear}），建议观望"),
        )
    };

    AssetDirection {
        symbol: symbol.to_string(),
        overall,
        aligned_count,
        summary,
        timeframes,
        stale,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_candles(trend: f64) -> Vec<Candle> {
        (0..60)
            .map(|i| {
                let base = 50000.0 + (i as f64) * trend;
                Candle {
                    ts: 1700000000 + i * 300,
                    open: base - 20.0,
                    high: base + 50.0,
                    low: base - 50.0,
                    close: base,
                    volume: 100.0 + (i % 5) as f64 * 10.0,
                }
            })
            .collect()
    }

    #[test]
    fn uptrend_yields_bullish_signal() {
        let candles = sample_candles(120.0);
        let sig = evaluate_timeframe("15m", "15分钟", &candles);
        assert_eq!(sig.bias, "多");
        assert!(sig.rsi14 > 60.0);
        assert!(sig.ema12 > sig.ema26);
    }

    #[test]
    fn downtrend_yields_bearish_signal() {
        let candles = sample_candles(-120.0);
        let sig = evaluate_timeframe("15m", "15分钟", &candles);
        assert_eq!(sig.bias, "空");
        assert!(sig.rsi14 < 40.0);
        assert!(sig.ema12 < sig.ema26);
    }

    #[test]
    fn vwap_computes_weighted_average() {
        let candles = vec![
            Candle {
                ts: 1,
                open: 100.0,
                high: 110.0,
                low: 90.0,
                close: 100.0,
                volume: 10.0,
            },
            Candle {
                ts: 2,
                open: 200.0,
                high: 210.0,
                low: 190.0,
                close: 200.0,
                volume: 30.0,
            },
        ];
        let vwap = calc_vwap(&candles).unwrap();
        assert!((vwap - 175.0).abs() < 1e-6);
    }
}
