// [LAYER: DOMAIN]
//! Conventional statistical & ML feature extraction, cosine similarity, and deterministic
//! k-means++ style clustering for microsite themes (0% I/O, zero agent/LLM orchestration).

use serde::{Deserialize, Serialize};

use crate::domain::cms::themes::manifest::ThemeManifest;
use crate::domain::cms::themes::validation::{relative_luminance, validate_hex_color};

/// Observed behavioral conversion counts per theme for Empirical Bayes ranking.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeBehaviorStats {
    pub previews: u64,
    pub applies: u64,
    pub rollbacks: u64,
}

/// Deterministic 18-dimensional normalized visual & structural feature vector in [0.0, 1.0].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeFeatureVector {
    pub theme_id: String,
    pub features: [f64; 18],
}

/// Discovered visual-style cluster produced by deterministic k-means++ clustering.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeStyleCluster {
    pub cluster_id: usize,
    pub label: String,
    pub centroid_theme_id: String,
    pub member_theme_ids: Vec<String>,
    pub mean_luminance: f64,
}

fn rgb_to_hsl_warmth(rgb: (u8, u8, u8)) -> (f64, f64, f64, f64) {
    let r = f64::from(rgb.0) / 255.0;
    let g = f64::from(rgb.1) / 255.0;
    let b = f64::from(rgb.2) / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    let s = if d == 0.0 {
        0.0
    } else {
        d / (1.0 - (2.0 * l - 1.0).abs())
    };
    let hue_deg = if d == 0.0 {
        0.0
    } else if (max - r).abs() < f64::EPSILON {
        60.0 * (((g - b) / d) % 6.0)
    } else if (max - g).abs() < f64::EPSILON {
        60.0 * (((b - r) / d) + 2.0)
    } else {
        60.0 * (((r - g) / d) + 4.0)
    };
    let hue_rad = hue_deg.to_radians();
    let warmth = ((r - b) + 1.0) / 2.0;
    (
        (hue_rad.cos() + 1.0) / 2.0,
        (hue_rad.sin() + 1.0) / 2.0,
        s.clamp(0.0, 1.0),
        warmth.clamp(0.0, 1.0),
    )
}

/// Extracts an 18-D normalized design vector from a `ThemeManifest`.
pub fn extract_theme_features(manifest: &ThemeManifest) -> ThemeFeatureVector {
    let bg_rgb = validate_hex_color("bg", &manifest.palette.bg).unwrap_or((15, 23, 42));
    let txt_rgb = validate_hex_color("text", &manifest.palette.text).unwrap_or((248, 250, 252));
    let acc_rgb = validate_hex_color("accent", &manifest.palette.accent).unwrap_or((79, 70, 229));

    let bg_lum = relative_luminance(bg_rgb);
    let txt_lum = relative_luminance(txt_rgb);
    let (hi, lo) = if bg_lum >= txt_lum {
        (bg_lum, txt_lum)
    } else {
        (txt_lum, bg_lum)
    };
    let contrast_norm = (((hi + 0.05) / (lo + 0.05)) / 21.0).clamp(0.0, 1.0);
    let (hue_cos, hue_sin, sat, warmth) = rgb_to_hsl_warmth(acc_rgb);

    let is_serif_heading = if manifest
        .typography
        .heading_font
        .to_ascii_lowercase()
        .contains("serif")
    {
        1.0
    } else {
        0.0
    };
    let is_serif_body = if manifest
        .typography
        .body_font
        .to_ascii_lowercase()
        .contains("serif")
    {
        1.0
    } else {
        0.0
    };
    let is_mono_accent = if manifest.typography.font_preset == "mono" {
        1.0
    } else {
        0.0
    };
    let scale_norm =
        ((f64::from(manifest.typography.scale_ratio_milli) - 1100.0) / 400.0).clamp(0.0, 1.0);
    let density_norm = match manifest.visual.density.as_str() {
        "compact" => 0.1,
        "airy" => 0.95,
        _ => 0.5,
    };
    let radius_norm = (f64::from(manifest.visual.radius_card_px) / 24.0).clamp(0.0, 1.0);
    let border_norm = (f64::from(manifest.visual.border_width_px) / 3.0).clamp(0.0, 1.0);

    let layout = manifest.visual.layout_mode.as_str();
    let l_editorial = if matches!(layout, "editorial" | "magazine" | "split_hero") {
        1.0
    } else {
        0.0
    };
    let l_docs = if matches!(layout, "docs" | "garden") {
        1.0
    } else {
        0.0
    };
    let l_bento = if matches!(layout, "showcase" | "studio_bento") {
        1.0
    } else {
        0.0
    };
    let l_commerce = if layout == "storefront_grid" {
        1.0
    } else {
        0.0
    };
    let comp_richness = (manifest.components.len() as f64 / 6.0).clamp(0.0, 1.0);

    ThemeFeatureVector {
        theme_id: manifest.theme_id.clone(),
        features: [
            bg_lum,
            contrast_norm,
            hue_cos,
            hue_sin,
            sat,
            warmth,
            is_serif_heading,
            is_serif_body,
            is_mono_accent,
            scale_norm,
            density_norm,
            radius_norm,
            border_norm,
            l_editorial,
            l_docs,
            l_bento,
            l_commerce,
            comp_richness,
        ],
    }
}

pub fn cosine_similarity(a: &[f64; 18], b: &[f64; 18]) -> f64 {
    let mut dot = 0.0;
    let mut norm_a = 0.0;
    let mut norm_b = 0.0;
    for i in 0..18 {
        dot += a[i] * b[i];
        norm_a += a[i] * a[i];
        norm_b += b[i] * b[i];
    }
    let denom = norm_a.sqrt() * norm_b.sqrt();
    if denom <= f64::EPSILON {
        0.0
    } else {
        (dot / denom).clamp(0.0, 1.0)
    }
}

fn cosine_dist(a: &[f64; 18], b: &[f64; 18]) -> f64 {
    (1.0 - cosine_similarity(a, b)).max(0.0)
}

/// Deterministic farthest-first (k-means++) seeded Lloyd clustering using cosine distance,
/// returning `(clusters, mean_silhouette)`.
pub fn cluster_themes_kmeans(
    themes: &[ThemeManifest],
    requested_k: usize,
) -> (Vec<ThemeStyleCluster>, f64) {
    if themes.is_empty() {
        return (vec![], 0.0);
    }
    let vecs: Vec<ThemeFeatureVector> = themes.iter().map(extract_theme_features).collect();
    let k = requested_k.clamp(1, vecs.len());

    // Deterministic farthest-point seeding (index 0 first, then max min cosine distance).
    let mut centroids: Vec<[f64; 18]> = Vec::with_capacity(k);
    centroids.push(vecs[0].features);
    while centroids.len() < k {
        let mut best_idx = 0usize;
        let mut best_d = -1.0;
        for (i, v) in vecs.iter().enumerate() {
            let min_d = centroids
                .iter()
                .map(|c| cosine_dist(&v.features, c))
                .fold(f64::INFINITY, f64::min);
            if min_d > best_d {
                best_d = min_d;
                best_idx = i;
            }
        }
        centroids.push(vecs[best_idx].features);
    }

    let mut assignments = vec![0usize; vecs.len()];
    for _iter in 0..16 {
        let mut changed = false;
        for (i, v) in vecs.iter().enumerate() {
            let mut best_c = 0usize;
            let mut best_d = f64::INFINITY;
            for (c_idx, c) in centroids.iter().enumerate() {
                let d = cosine_dist(&v.features, c);
                if d < best_d {
                    best_d = d;
                    best_c = c_idx;
                }
            }
            if assignments[i] != best_c {
                assignments[i] = best_c;
                changed = true;
            }
        }
        if !changed {
            break;
        }
        let mut sums = vec![[0.0; 18]; k];
        let mut counts = vec![0usize; k];
        for (i, v) in vecs.iter().enumerate() {
            let c = assignments[i];
            counts[c] += 1;
            for d in 0..18 {
                sums[c][d] += v.features[d];
            }
        }
        for c in 0..k {
            if counts[c] > 0 {
                let n = counts[c] as f64;
                for d in 0..18 {
                    centroids[c][d] = sums[c][d] / n;
                }
            }
        }
    }

    let silhouette = compute_mean_silhouette(&vecs, &assignments, k);
    let mut clusters = Vec::new();
    for (c_idx, centroid) in centroids.iter().enumerate() {
        let mut members = Vec::new();
        let mut best_rep = None;
        let mut best_rep_dist = f64::INFINITY;
        let mut lum_sum = 0.0;
        for (i, v) in vecs.iter().enumerate() {
            if assignments[i] == c_idx {
                members.push(v.theme_id.clone());
                lum_sum += v.features[0];
                let d = cosine_dist(&v.features, centroid);
                if d < best_rep_dist {
                    best_rep_dist = d;
                    best_rep = Some(v.theme_id.clone());
                }
            }
        }
        if !members.is_empty() {
            let mean_lum = lum_sum / (members.len() as f64);
            let label = cluster_label_for_centroid(centroid, mean_lum);
            clusters.push(ThemeStyleCluster {
                cluster_id: c_idx,
                label,
                centroid_theme_id: best_rep.unwrap_or_else(|| members[0].clone()),
                member_theme_ids: members,
                mean_luminance: (mean_lum * 1000.0).round() / 1000.0,
            });
        }
    }
    (clusters, (silhouette * 1000.0).round() / 1000.0)
}

fn cluster_label_for_centroid(c: &[f64; 18], mean_lum: f64) -> String {
    let tone = if mean_lum < 0.2 {
        "Noir & High-Contrast"
    } else if c[5] > 0.55 {
        "Warm Archival & Tactile"
    } else {
        "Crisp Light & Structured"
    };
    let form = if c[6] > 0.5 {
        "Editorial Serif"
    } else if c[14] > 0.4 {
        "Knowledge & Matrix"
    } else {
        "Modern Showcase"
    };
    format!("{tone} · {form}")
}

fn compute_mean_silhouette(vecs: &[ThemeFeatureVector], assign: &[usize], k: usize) -> f64 {
    if k <= 1 || vecs.len() <= k {
        return 0.0;
    }
    let mut total = 0.0;
    let mut counted = 0usize;
    for i in 0..vecs.len() {
        let my_c = assign[i];
        let mut intra_sum = 0.0;
        let mut intra_n = 0usize;
        let mut cluster_sums = vec![0.0; k];
        let mut cluster_counts = vec![0usize; k];
        for j in 0..vecs.len() {
            if i == j {
                continue;
            }
            let d = cosine_dist(&vecs[i].features, &vecs[j].features);
            if assign[j] == my_c {
                intra_sum += d;
                intra_n += 1;
            } else {
                cluster_sums[assign[j]] += d;
                cluster_counts[assign[j]] += 1;
            }
        }
        if intra_n == 0 {
            continue;
        }
        let a = intra_sum / (intra_n as f64);
        let mut b = f64::INFINITY;
        for c in 0..k {
            if c != my_c && cluster_counts[c] > 0 {
                let mean_d = cluster_sums[c] / (cluster_counts[c] as f64);
                if mean_d < b {
                    b = mean_d;
                }
            }
        }
        if b.is_finite() {
            let denom = a.max(b);
            if denom > f64::EPSILON {
                total += (b - a) / denom;
                counted += 1;
            }
        }
    }
    if counted == 0 {
        0.0
    } else {
        total / (counted as f64)
    }
}
