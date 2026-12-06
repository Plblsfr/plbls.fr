use chrono::{
    DateTime, Datelike, Duration, FixedOffset, NaiveDate, TimeZone, Timelike, Utc, Weekday,
};

fn dernier_dimanche(annee: i32, mois: u32) -> NaiveDate {
    let mut j = NaiveDate::from_ymd_opt(annee, mois, 31).expect("date");
    while j.weekday() != Weekday::Sun {
        j = j.pred_opt().expect("date");
    }
    j
}

fn bascule(annee: i32, mois: u32) -> DateTime<Utc> {
    Utc.from_utc_datetime(
        &dernier_dimanche(annee, mois)
            .and_hms_opt(1, 0, 0)
            .expect("heure"),
    )
}

pub fn decalage_paris(utc: DateTime<Utc>) -> FixedOffset {
    let a = utc.year();
    let ete = utc >= bascule(a, 3) && utc < bascule(a, 10);
    FixedOffset::east_opt(if ete { 7200 } else { 3600 }).expect("décalage")
}

pub fn local(utc: DateTime<Utc>) -> DateTime<FixedOffset> {
    utc.with_timezone(&decalage_paris(utc))
}

pub fn minutes_locales(utc: DateTime<Utc>) -> u32 {
    let l = local(utc);
    l.hour() * 60 + l.minute()
}

pub fn date_locale(utc: DateTime<Utc>) -> NaiveDate {
    local(utc).date_naive()
}

pub fn instant_local(date: NaiveDate, minutes: u32) -> DateTime<Utc> {
    let naive = date.and_hms_opt(0, 0, 0).expect("minuit") + Duration::minutes(i64::from(minutes));
    let hiver = Utc.from_utc_datetime(&naive) - Duration::hours(1);
    if decalage_paris(hiver).local_minus_utc() == 7200 {
        let ete = Utc.from_utc_datetime(&naive) - Duration::hours(2);
        if decalage_paris(ete).local_minus_utc() == 7200 {
            return ete;
        }
    }
    hiver
}

pub fn hhmm(minutes: u32) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

pub fn lire_hhmm(s: &str) -> Option<u32> {
    let (h, m) = s.split_once(':')?;
    if h.is_empty() || h.len() > 2 || m.len() != 2 {
        return None;
    }
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

pub fn rfc3339(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }

    #[test]
    fn changements_d_heure_2027() {
        assert_eq!(
            decalage_paris(t("2027-03-28T00:59:59Z")).local_minus_utc(),
            3600
        );
        assert_eq!(
            decalage_paris(t("2027-03-28T01:00:00Z")).local_minus_utc(),
            7200
        );
        assert_eq!(
            decalage_paris(t("2027-10-31T00:59:59Z")).local_minus_utc(),
            7200
        );
        assert_eq!(
            decalage_paris(t("2027-10-31T01:00:00Z")).local_minus_utc(),
            3600
        );
        assert_eq!(minutes_locales(t("2027-07-14T04:30:00Z")), 390);
        assert_eq!(minutes_locales(t("2027-01-14T04:30:00Z")), 330);
        let d = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
        assert_eq!(
            instant_local(d("2027-07-15"), 480),
            t("2027-07-15T06:00:00Z")
        );
        assert_eq!(
            instant_local(d("2027-12-15"), 480),
            t("2027-12-15T07:00:00Z")
        );
        assert_eq!(
            instant_local(d("2027-03-28"), 180),
            t("2027-03-28T01:00:00Z")
        );
        assert_eq!(
            instant_local(d("2027-10-31"), 120),
            t("2027-10-31T01:00:00Z")
        );
        assert_eq!(date_locale(t("2027-07-14T22:30:00Z")), d("2027-07-15"));
    }

    #[test]
    fn heures_textuelles() {
        assert_eq!(lire_hhmm("19:00"), Some(1140));
        assert_eq!(lire_hhmm("8:05"), Some(485));
        for mauvais in ["24:00", "19:60", "19", "1900", ":00", "a:00"] {
            assert_eq!(lire_hhmm(mauvais), None, "{mauvais}");
        }
        assert_eq!(hhmm(485), "08:05");
    }
}
