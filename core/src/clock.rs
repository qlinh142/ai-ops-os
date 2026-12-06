//! Thời gian dạng TEXT ISO-8601 UTC, đúng quy ước của DATABASE_SCHEMA.md.

use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;

pub fn to_iso(t: OffsetDateTime) -> String {
    t.replace_nanosecond(0)
        .expect("0 ns luôn hợp lệ")
        .format(&Rfc3339)
        .expect("định dạng RFC 3339 luôn được")
}

pub fn now_iso() -> String {
    to_iso(OffsetDateTime::now_utc())
}

pub fn parse_iso(s: &str) -> Option<OffsetDateTime> {
    OffsetDateTime::parse(s, &Rfc3339).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_is_utc_without_fraction() {
        let s = to_iso(time::macros::datetime!(2026-12-06 08:00:00.123 UTC));
        assert_eq!(s, "2026-12-06T08:00:00Z");
        assert_eq!(
            parse_iso(&s).map(to_iso).as_deref(),
            Some("2026-12-06T08:00:00Z")
        );
    }
}
