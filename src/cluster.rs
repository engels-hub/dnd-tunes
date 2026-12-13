//! Layer 3: vector similarity and k-means over audio embeddings (or ReccoBeats features as fallback).
use rusqlite::Connection;

pub struct Space {
    pub name: &'static str,
    pub uris: Vec<String>,
    pub dim: usize,
    pub data: Vec<f32>, // row-major, n * dim, already normalised for Euclidean distance
}

impl Space {
    pub fn row(&self, i: usize) -> &[f32] {
        &self.data[i * self.dim..(i + 1) * self.dim]
    }
    pub fn index_of(&self, uri: &str) -> Option<usize> {
        self.uris.iter().position(|u| u == uri)
    }
}

fn l2norm(v: &mut [f32]) {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if n > 0.0 { v.iter_mut().for_each(|x| *x /= n); }
}

/// Embeddings from the audio analyzer, L2-normalised (so Euclidean ~ cosine).
pub fn audio_space(db: &Connection) -> Result<Space, String> {
    let mut st = db.prepare("SELECT uri, emb FROM audio WHERE ok=1 AND emb IS NOT NULL ORDER BY uri").map_err(|e| e.to_string())?;
    let (mut uris, mut data, mut dim) = (vec![], vec![], 0usize);
    let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?))).map_err(|e| e.to_string())?;
    for row in rows.flatten() {
        let mut v: Vec<f32> = row.1.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        if dim == 0 { dim = v.len(); }
        if v.len() != dim || dim == 0 { continue; }
        l2norm(&mut v);
        uris.push(row.0);
        data.extend(v);
    }
    Ok(Space { name: "audio", uris, dim, data })
}

/// ReccoBeats features, z-scored per dimension.
pub fn feature_space(db: &Connection) -> Result<Space, String> {
    let mut st = db.prepare("SELECT uri, energy, valence, danceability, acousticness, instrumentalness, speechiness, min(tempo,200)/200.0 FROM features WHERE found=1 ORDER BY uri").map_err(|e| e.to_string())?;
    const D: usize = 7;
    let (mut uris, mut data) = (vec![], vec![]);
    let rows = st.query_map([], |r| {
        let mut v = [0f32; D];
        for (i, x) in v.iter_mut().enumerate() { *x = r.get::<_, f64>(i + 1)? as f32; }
        Ok((r.get::<_, String>(0)?, v))
    }).map_err(|e| e.to_string())?;
    for (u, v) in rows.flatten() { uris.push(u); data.extend_from_slice(&v); }
    let n = uris.len();
    if n > 1 {
        for d in 0..D {
            let mean = (0..n).map(|i| data[i * D + d]).sum::<f32>() / n as f32;
            let sd = ((0..n).map(|i| (data[i * D + d] - mean).powi(2)).sum::<f32>() / n as f32).sqrt().max(1e-6);
            for i in 0..n { data[i * D + d] = (data[i * D + d] - mean) / sd; }
        }
    }
    Ok(Space { name: "features", uris, dim: D, data })
}

/// Picks audio if at least 2 tracks have embeddings, else features.
pub fn best_space(db: &Connection, want: Option<&str>) -> Result<Space, String> {
    match want {
        Some("audio") => audio_space(db),
        Some("features") => feature_space(db),
        _ => {
            let a = audio_space(db)?;
            if a.uris.len() >= 2 { Ok(a) } else { feature_space(db) }
        }
    }
}

#[inline]
pub fn dist2(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum()
}

/// k-means++ with a fixed seed (deterministic results), Lloyd iterations.
/// Returns (assignment per row, distance to centroid per row, centroids).
pub fn kmeans(s: &Space, k: usize, iters: usize) -> (Vec<usize>, Vec<f32>, Vec<f32>) {
    let (n, d) = (s.uris.len(), s.dim);
    let k = k.clamp(1, n.max(1));
    let mut rng: u64 = 0x9E3779B97F4A7C15;
    let mut rnd = || { rng ^= rng << 13; rng ^= rng >> 7; rng ^= rng << 17; (rng >> 11) as f64 / (1u64 << 53) as f64 };
    let mut cent: Vec<f32> = Vec::with_capacity(k * d);
    cent.extend_from_slice(s.row((rnd() * n as f64) as usize % n));
    let mut best = vec![f32::MAX; n];
    while cent.len() < k * d {
        let c = cent.len() / d - 1;
        for i in 0..n { best[i] = best[i].min(dist2(s.row(i), &cent[c * d..(c + 1) * d])); }
        let total: f64 = best.iter().map(|&x| x as f64).sum();
        let mut target = rnd() * total;
        let mut pick = n - 1;
        for (i, &b) in best.iter().enumerate() { target -= b as f64; if target <= 0.0 { pick = i; break; } }
        cent.extend_from_slice(s.row(pick));
    }
    let mut asg = vec![0usize; n];
    let mut dist = vec![0f32; n];
    for _ in 0..iters {
        let mut changed = false;
        for i in 0..n {
            let (mut bc, mut bd) = (0, f32::MAX);
            for c in 0..k {
                let dd = dist2(s.row(i), &cent[c * d..(c + 1) * d]);
                if dd < bd { bd = dd; bc = c; }
            }
            if asg[i] != bc { changed = true; }
            asg[i] = bc;
            dist[i] = bd;
        }
        let mut sum = vec![0f32; k * d];
        let mut cnt = vec![0usize; k];
        for i in 0..n {
            cnt[asg[i]] += 1;
            for (j, x) in s.row(i).iter().enumerate() { sum[asg[i] * d + j] += x; }
        }
        for c in 0..k {
            if cnt[c] > 0 { for j in 0..d { cent[c * d + j] = sum[c * d + j] / cnt[c] as f32; } }
        }
        if !changed { break; }
    }
    (asg, dist.iter().map(|x| x.sqrt()).collect(), cent)
}
