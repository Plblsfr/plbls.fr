const RAYON_TERRE_M: f64 = 6_371_008.8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub lat: f64,
    pub lon: f64,
}

impl Point {
    pub fn new(lat: f64, lon: f64) -> Self {
        Self { lat, lon }
    }
}

pub fn distance_m(a: Point, b: Point) -> f64 {
    let (p1, p2) = (a.lat.to_radians(), b.lat.to_radians());
    let dp = p2 - p1;
    let dl = (b.lon - a.lon).to_radians();
    let h = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * RAYON_TERRE_M * h.sqrt().min(1.0).asin()
}

pub fn cap(a: Point, b: Point) -> f64 {
    let (x, y) = plan(a, b);
    x.atan2(y).to_degrees().rem_euclid(360.0)
}

pub fn decaler(p: Point, cap: f64, m: f64) -> Point {
    let k = RAYON_TERRE_M * std::f64::consts::PI / 180.0;
    let (sin, cos) = cap.to_radians().sin_cos();
    Point::new(
        p.lat + m * cos / k,
        p.lon + m * sin / (k * p.lat.to_radians().cos()),
    )
}

pub fn depuis_lambert93(x: f64, y: f64) -> Point {
    const N: f64 = 0.725_607_765_053_267;
    const C: f64 = 11_754_255.426_096;
    const YS: f64 = 12_655_612.049_876;
    const E: f64 = 0.081_819_191_042_816;
    let (dx, dy) = (x - 700_000.0, YS - y);
    let isometrique = -(dx.hypot(dy) / C).ln() / N;
    let mut lat = 0.0f64;
    for _ in 0..8 {
        lat = (isometrique + E * (E * lat.sin()).atanh()).tanh().asin();
    }
    Point::new(lat.to_degrees(), 3.0 + (dx.atan2(dy) / N).to_degrees())
}

pub fn en_france(p: Point) -> bool {
    (41.0..=51.5).contains(&p.lat) && (-5.8..=9.9).contains(&p.lon)
}

pub fn decoder_polyline6(s: &str) -> Option<Vec<Point>> {
    let octets = s.as_bytes();
    let (mut i, mut lat, mut lon) = (0usize, 0i64, 0i64);
    let mut points = Vec::new();
    let valeur = |i: &mut usize| -> Option<i64> {
        let (mut resultat, mut decalage) = (0i64, 0u32);
        loop {
            let b = i64::from(*octets.get(*i)?) - 63;
            *i += 1;
            if !(0..64).contains(&b) || decalage > 60 {
                return None;
            }
            resultat |= (b & 0x1f) << decalage;
            decalage += 5;
            if b < 0x20 {
                break;
            }
        }
        Some(if resultat & 1 == 1 {
            !(resultat >> 1)
        } else {
            resultat >> 1
        })
    };
    while i < octets.len() {
        lat += valeur(&mut i)?;
        lon += valeur(&mut i)?;
        points.push(Point::new(lat as f64 / 1e6, lon as f64 / 1e6));
    }
    Some(points)
}

pub fn encoder_polyline6(points: &[Point]) -> String {
    let mut sortie = String::new();
    let (mut plat, mut plon) = (0i64, 0i64);
    let mut ecrire = |v: i64| {
        let mut v = if v < 0 { !(v << 1) } else { v << 1 };
        while v >= 0x20 {
            sortie.push(char::from((0x20 | (v & 0x1f)) as u8 + 63));
            v >>= 5;
        }
        sortie.push(char::from(v as u8 + 63));
    };
    for p in points {
        let (lat, lon) = ((p.lat * 1e6).round() as i64, (p.lon * 1e6).round() as i64);
        ecrire(lat - plat);
        ecrire(lon - plon);
        (plat, plon) = (lat, lon);
    }
    sortie
}

fn plan(origine: Point, p: Point) -> (f64, f64) {
    let k = RAYON_TERRE_M * std::f64::consts::PI / 180.0;
    (
        (p.lon - origine.lon) * k * origine.lat.to_radians().cos(),
        (p.lat - origine.lat) * k,
    )
}

fn ecart_segment(origine: Point, a: Point, b: Point, p: Point) -> (f64, f64) {
    let (ax, ay) = plan(origine, a);
    let (bx, by) = plan(origine, b);
    let (px, py) = plan(origine, p);
    let (dx, dy) = (bx - ax, by - ay);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 {
        (((px - ax) * dx + (py - ay) * dy) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (qx, qy) = (ax + t * dx, ay + t * dy);
    (t, ((px - qx).powi(2) + (py - qy).powi(2)).sqrt())
}

pub fn simplifier(points: &[Point], tolerance_m: f64) -> Vec<Point> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut garder = vec![false; points.len()];
    garder[0] = true;
    garder[points.len() - 1] = true;
    let mut pile = vec![(0usize, points.len() - 1)];
    while let Some((debut, fin)) = pile.pop() {
        if fin <= debut + 1 {
            continue;
        }
        let (mut max, mut indice) = (0.0, debut);
        for (i, p) in points.iter().enumerate().take(fin).skip(debut + 1) {
            let (_, e) = ecart_segment(points[debut], points[debut], points[fin], *p);
            if e > max {
                (max, indice) = (e, i);
            }
        }
        if max > tolerance_m {
            garder[indice] = true;
            pile.push((debut, indice));
            pile.push((indice, fin));
        }
    }
    points
        .iter()
        .zip(garder)
        .filter_map(|(p, g)| g.then_some(*p))
        .collect()
}

pub fn simplifier_au_plus(points: &[Point], max: usize) -> Vec<Point> {
    let mut tolerance = 50.0;
    let mut s = simplifier(points, tolerance);
    while s.len() > max && tolerance < 1e7 {
        tolerance *= 2.0;
        s = simplifier(points, tolerance);
    }
    s
}

#[derive(Clone, Debug)]
pub struct Trace {
    pub points: Vec<Point>,
    pub cumul_m: Vec<f64>,
}

impl Trace {
    pub fn new(points: Vec<Point>) -> Self {
        let mut cumul_m = Vec::with_capacity(points.len());
        let mut total = 0.0;
        for (i, p) in points.iter().enumerate() {
            if i > 0 {
                total += distance_m(points[i - 1], *p);
            }
            cumul_m.push(total);
        }
        Self { points, cumul_m }
    }

    pub fn longueur_m(&self) -> f64 {
        self.cumul_m.last().copied().unwrap_or(0.0)
    }

    fn segment_de(&self, m: f64) -> usize {
        let i = self.cumul_m.partition_point(|c| *c <= m);
        i.clamp(1, self.points.len().max(2) - 1)
    }

    pub fn point_a(&self, m: f64) -> Point {
        match self.points.len() {
            0 => Point::new(0.0, 0.0),
            1 => self.points[0],
            _ => {
                let m = m.clamp(0.0, self.longueur_m());
                let i = self.segment_de(m);
                let (c0, c1) = (self.cumul_m[i - 1], self.cumul_m[i]);
                let t = if c1 > c0 { (m - c0) / (c1 - c0) } else { 0.0 };
                let (a, b) = (self.points[i - 1], self.points[i]);
                Point::new(a.lat + (b.lat - a.lat) * t, a.lon + (b.lon - a.lon) * t)
            }
        }
    }

    pub fn projeter(&self, p: Point) -> (f64, f64) {
        match self.points.len() {
            0 => (0.0, f64::INFINITY),
            1 => (0.0, distance_m(self.points[0], p)),
            _ => {
                let mut meilleur = (0.0, f64::INFINITY);
                for i in 1..self.points.len() {
                    let (a, b) = (self.points[i - 1], self.points[i]);
                    let (t, e) = ecart_segment(p, a, b, p);
                    if e < meilleur.1 {
                        let c0 = self.cumul_m[i - 1];
                        meilleur = (c0 + t * (self.cumul_m[i] - c0), e);
                    }
                }
                meilleur
            }
        }
    }

    pub fn distance_au_trace(&self, p: Point) -> f64 {
        self.projeter(p).1
    }

    pub fn couper(&self, debut_m: f64, fin_m: f64) -> Vec<Point> {
        if self.points.len() < 2 {
            return self.points.clone();
        }
        let (debut_m, fin_m) = (
            debut_m.clamp(0.0, self.longueur_m()),
            fin_m.clamp(0.0, self.longueur_m()),
        );
        let mut sortie = vec![self.point_a(debut_m)];
        for (p, c) in self.points.iter().zip(&self.cumul_m) {
            if *c > debut_m && *c < fin_m {
                sortie.push(*p);
            }
        }
        sortie.push(self.point_a(fin_m.max(debut_m)));
        sortie
    }

    pub fn bbox(&self, marge_m: f64) -> (Point, Point) {
        let mut so = Point::new(f64::INFINITY, f64::INFINITY);
        let mut ne = Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for p in &self.points {
            so = Point::new(so.lat.min(p.lat), so.lon.min(p.lon));
            ne = Point::new(ne.lat.max(p.lat), ne.lon.max(p.lon));
        }
        let dlat = marge_m / 111_195.0;
        let cos = so.lat.abs().max(ne.lat.abs()).to_radians().cos().max(0.01);
        let dlon = dlat / cos;
        (
            Point::new(so.lat - dlat, so.lon - dlon),
            Point::new(ne.lat + dlat, ne.lon + dlon),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polyline6_aller_retour() {
        let points = vec![
            Point::new(47.32, 5.04),
            Point::new(47.0, 4.84),
            Point::new(-1.5, -179.999999),
        ];
        let code = encoder_polyline6(&points);
        let lus = decoder_polyline6(&code).unwrap();
        assert_eq!(lus.len(), 3);
        for (a, b) in points.iter().zip(&lus) {
            assert!((a.lat - b.lat).abs() < 1e-6 && (a.lon - b.lon).abs() < 1e-6);
        }
        assert!(decoder_polyline6("_izlhA").is_none());
        assert!(decoder_polyline6("").unwrap().is_empty());
    }

    #[test]
    fn distances_et_trace() {
        let paris = Point::new(48.8566, 2.3522);
        let lyon = Point::new(45.764, 4.8357);
        let d = distance_m(paris, lyon);
        assert!((d - 391_500.0).abs() < 2_000.0, "{d}");
        let t = Trace::new(vec![
            Point::new(46.0, 3.0),
            Point::new(46.0, 3.1),
            Point::new(46.0, 3.2),
        ]);
        let l = t.longueur_m();
        assert!((l - 15_450.0).abs() < 100.0, "{l}");
        let milieu = t.point_a(l / 2.0);
        assert!((milieu.lon - 3.1).abs() < 1e-6);
        let (m, e) = t.projeter(Point::new(46.01, 3.05));
        assert!((m - l / 4.0).abs() < 50.0, "{m}");
        assert!((e - 1_112.0).abs() < 20.0, "{e}");
        let c = t.couper(l / 4.0, l * 0.75);
        assert_eq!(c.len(), 3);
        assert!((c[0].lon - 3.05).abs() < 1e-6 && (c[2].lon - 3.15).abs() < 1e-6);
        let (so, ne) = t.bbox(1_000.0);
        assert!(so.lat < 46.0 && ne.lat > 46.0 && so.lon < 3.0 && ne.lon > 3.2);
        assert!(en_france(paris) && !en_france(Point::new(40.4, -3.7)));
    }

    #[test]
    fn lambert93() {
        let origine = depuis_lambert93(700_000.0, 6_600_000.0);
        assert!(distance_m(origine, Point::new(46.5, 3.0)) < 0.1);
        let paris = depuis_lambert93(652_469.02, 6_862_035.26);
        assert!(
            distance_m(paris, Point::new(48.8566, 2.3522)) < 30.0,
            "{paris:?}"
        );
    }

    #[test]
    fn simplification() {
        let points: Vec<Point> = (0..=100)
            .map(|i| Point::new(46.0 + f64::from(i) * 0.001, 3.0))
            .collect();
        assert_eq!(simplifier(&points, 5.0).len(), 2);
        let mut coude = points.clone();
        coude.push(Point::new(46.1, 3.1));
        assert_eq!(simplifier(&coude, 5.0).len(), 3);
        assert!(simplifier_au_plus(&coude, 2).len() <= 2);
    }
}
