use crate::CommandError;
use std::path::Path;

pub(crate) struct LoadSampleInfo {
    pub(crate) raw_1m: f64,
    pub(crate) sample: u32,
}

pub(crate) struct MemSampleInfo {
    pub(crate) total_kib: u64,
    pub(crate) used_kib: u64,
    pub(crate) pct: u32,
}

pub(crate) fn read_proc_text(path: &Path) -> Result<String, CommandError> {
    let raw = std::fs::read_to_string(path)
        .map_err(|err| CommandError::new(1, format!("failed to read {}: {err}", path.display())))?;
    Ok(raw.trim_end().to_string())
}

pub(crate) fn read_linux_load_sample(path: &Path) -> Result<LoadSampleInfo, String> {
    let raw = std::fs::read_to_string(path)
        .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
    let first = raw
        .split_whitespace()
        .next()
        .ok_or_else(|| format!("empty {}", path.display()))?;
    let load_1m: f64 = first
        .parse()
        .map_err(|err| format!("invalid loadavg value '{first}': {err}"))?;

    if !load_1m.is_finite() || load_1m < 0.0 {
        return Err(format!("unexpected loadavg value: {load_1m}"));
    }

    let scaled = (load_1m * 100.0).round();
    let sample = if scaled >= u32::MAX as f64 {
        u32::MAX
    } else {
        scaled as u32
    };
    Ok(LoadSampleInfo {
        raw_1m: load_1m,
        sample,
    })
}

pub(crate) fn read_linux_mem_usage_pct(path: &Path) -> Result<MemSampleInfo, String> {
    let raw = std::fs::read_to_string(path)
        .map_err(|err| format!("failed to read {}: {err}", path.display()))?;

    let mut mem_total_kib: Option<u64> = None;
    let mut mem_available_kib: Option<u64> = None;

    for line in raw.lines() {
        let mut parts = line.split_whitespace();
        let Some(key) = parts.next() else {
            continue;
        };

        match key {
            "MemTotal:" => {
                let val_str = parts
                    .next()
                    .ok_or_else(|| "missing value for MemTotal in /proc/meminfo".to_string())?;
                mem_total_kib = Some(
                    val_str
                        .parse::<u64>()
                        .map_err(|err| format!("invalid MemTotal '{val_str}': {err}"))?,
                );
            }
            "MemAvailable:" => {
                let val_str = parts
                    .next()
                    .ok_or_else(|| "missing value for MemAvailable in /proc/meminfo".to_string())?;
                mem_available_kib = Some(
                    val_str
                        .parse::<u64>()
                        .map_err(|err| format!("invalid MemAvailable '{val_str}': {err}"))?,
                );
            }
            _ => {}
        }

        if mem_total_kib.is_some() && mem_available_kib.is_some() {
            break;
        }
    }

    let total = mem_total_kib.ok_or_else(|| "MemTotal not found in /proc/meminfo".to_string())?;
    let available =
        mem_available_kib.ok_or_else(|| "MemAvailable not found in /proc/meminfo".to_string())?;

    if total == 0 {
        return Err("MemTotal is zero in /proc/meminfo".to_string());
    }

    let used = total.saturating_sub(available);
    let pct = (((used as u128 * 100) + (total as u128 / 2)) / (total as u128)).min(100) as u32;
    Ok(MemSampleInfo {
        total_kib: total,
        used_kib: used,
        pct,
    })
}
