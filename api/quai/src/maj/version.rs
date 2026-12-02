use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version(pub u64, pub u64, pub u64);

impl Version {
    pub fn lire(v: &str) -> Option<Self> {
        let mut p = v.split('.');
        let mut n = || -> Option<u64> {
            let t = p.next()?;
            if t.is_empty() || t.len() > 9 || !t.bytes().all(|c| c.is_ascii_digit()) {
                return None;
            }
            t.parse().ok()
        };
        let v = Self(n()?, n()?, n()?);
        p.next().is_none().then_some(v)
    }

    pub fn du_tag(tag: &str) -> Option<Self> {
        tag.strip_prefix("quai-v").and_then(Self::lire)
    }

    pub fn courante() -> Self {
        Self::lire(env!("CARGO_PKG_VERSION")).expect("version du paquet X.Y.Z")
    }

    pub fn tag(self) -> String {
        format!("quai-v{self}")
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lecture_et_ordre() {
        assert_eq!(Version::lire("1.2.3"), Some(Version(1, 2, 3)));
        assert_eq!(Version::du_tag("quai-v0.10.0"), Some(Version(0, 10, 0)));
        for faux in [
            "",
            "1.2",
            "1.2.3.4",
            "1.2.x",
            "v1.2.3",
            "1..3",
            "+1.2.3",
            "1.2.3-rc1",
            " 1.2.3",
        ] {
            assert_eq!(Version::lire(faux), None, "{faux}");
        }
        assert_eq!(Version::du_tag("estompe-app-v1.2.3"), None);
        assert!(Version(0, 10, 0) > Version(0, 9, 9));
        assert!(Version(1, 0, 0) > Version(0, 99, 99));
        assert_eq!(Version(0, 2, 0).tag(), "quai-v0.2.0");
        assert_eq!(Version::courante().to_string(), env!("CARGO_PKG_VERSION"));
    }
}
