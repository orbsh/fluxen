//! A date-time field (ADR 0085): a `picker` whose `kind` is `{type: datetime, lang?, range?,
//! precision?}`.
//!
//! The value is RFC 3339 text — one string for a point, a `[start, end]` array for a range. The
//! declaration is what makes it a date-time field; inside it the text is validated by a strict
//! RFC 3339 parser (a full date, or a full timestamp with an explicit offset), and anything that
//! does not parse is "no value yet" rather than a guessed date.
//!
//! The panel is a calendar with a four-arrow header (double-chevron previous year, single-chevron
//! previous month, then single-chevron next month and double-chevron next year; the arrows are
//! inline SVG strokes, independent of fonts), weekday labels, a six-week grid, and — when the
//! precision is finer than a day — a second-level time panel of scrollable single-choice wheels
//! (hour / minute / second). A range is two of these panels side by side.

use crate::Ctx;
use crate::class::{common_internal, component_class, external_classes};
use crate::hooks::{field_changed, locked, node_id, use_source_untracked, value_of};
use crate::rough;
use crate::top_layer::{next_anchor_name, top_layer_hide, top_layer_show};
use accrete::{DateTimeLang, DateTimePrecision, Emit, Picker};
use leptos::ev;
use leptos::html::*;
use leptos::leptos_dom::helpers::window_event_listener;
use leptos::prelude::*;
use serde_json::Value;
use std::sync::Arc;

/// One calendar moment, kept as written (its offset travels with it so editing a `+08:00` value
/// does not silently shift it into UTC).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    /// Minutes east of UTC: 0 is `Z`, 480 is `+08:00`.
    pub offset: i16,
}

impl Moment {
    fn date(year: i32, month: u8, day: u8) -> Self {
        Self {
            year,
            month,
            day,
            hour: 0,
            minute: 0,
            second: 0,
            offset: 0,
        }
    }
}

fn is_leap(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Days since 1970-01-01 (Howard Hinnant's civil calendar algorithm; pure arithmetic, no browser).
fn days_from_civil(year: i32, month: u8, day: u8) -> i64 {
    let y = year as i64 - i64::from(month <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = i64::from(month);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(days: i64) -> (i32, u8, u8) {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    (y as i32 + i32::from(m <= 2), m as u8, d as u8)
}

/// Sunday = 0 … Saturday = 6.
fn weekday(year: i32, month: u8, day: u8) -> u8 {
    ((days_from_civil(year, month, day) + 4).rem_euclid(7)) as u8
}

fn shift_month(year: i32, month: u8, delta: i32) -> (i32, u8) {
    let total = year * 12 + i32::from(month) - 1 + delta;
    let y = total.div_euclid(12);
    let m = (total.rem_euclid(12) + 1) as u8;
    (y.clamp(1, 9999), m)
}

fn digits(bytes: &[u8], range: std::ops::Range<usize>) -> Option<u32> {
    if bytes.len() < range.end {
        return None;
    }
    let mut n = 0u32;
    for &b in &bytes[range] {
        if !b.is_ascii_digit() {
            return None;
        }
        n = n * 10 + u32::from(b - b'0');
    }
    Some(n)
}

/// Strict RFC 3339 text: `YYYY-MM-DD` (a full date) or
/// `YYYY-MM-DDTHH:MM:SS(.fraction)?(Z|±HH:MM)`. A bare date reads as midnight UTC; the fraction is
/// accepted and dropped (the control's finest precision is a second).
pub fn parse_rfc3339(text: &str) -> Option<Moment> {
    let text = text.trim();
    let bytes = text.as_bytes();
    if bytes.len() < 10 {
        return None;
    }
    let year = digits(bytes, 0..4)? as i32;
    if bytes[4] != b'-' {
        return None;
    }
    let month = digits(bytes, 5..7)? as u8;
    if bytes[7] != b'-' {
        return None;
    }
    let day = digits(bytes, 8..10)? as u8;
    if !(1..=9999).contains(&year) || !(1..=12).contains(&month) {
        return None;
    }
    if day == 0 || day > days_in_month(year, month) {
        return None;
    }
    if bytes.len() == 10 {
        return Some(Moment::date(year, month, day));
    }
    if bytes[10] != b'T' && bytes[10] != b't' {
        return None;
    }
    if bytes.len() < 19 || bytes[13] != b':' || bytes[16] != b':' {
        return None;
    }
    let hour = digits(bytes, 11..13)? as u8;
    let minute = digits(bytes, 14..16)? as u8;
    let second = digits(bytes, 17..19)? as u8;
    if hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let mut at = 19;
    if at < bytes.len() && bytes[at] == b'.' {
        at += 1;
        let start = at;
        while at < bytes.len() && bytes[at].is_ascii_digit() {
            at += 1;
        }
        if at == start {
            return None;
        }
    }
    if at >= bytes.len() {
        return None;
    }
    let offset = match bytes[at] {
        b'Z' | b'z' if at + 1 == bytes.len() => 0,
        sign @ (b'+' | b'-') => {
            if at + 6 != bytes.len() || bytes[at + 3] != b':' {
                return None;
            }
            let oh = digits(bytes, at + 1..at + 3)? as i16;
            let om = digits(bytes, at + 4..at + 6)? as i16;
            if oh > 23 || om > 59 {
                return None;
            }
            let total = oh * 60 + om;
            if sign == b'-' { -total } else { total }
        }
        _ => return None,
    };
    Some(Moment {
        year,
        month,
        day,
        hour,
        minute,
        second,
        offset,
    })
}

/// What the field writes: the components below the precision become zero, and a day-precision
/// value is written as a full date (`YYYY-MM-DD`); finer precisions are full RFC 3339 timestamps
/// keeping the value's own offset.
pub fn format_value(mut m: Moment, precision: DateTimePrecision) -> String {
    match precision {
        DateTimePrecision::Date => {
            m.hour = 0;
            m.minute = 0;
            m.second = 0;
            format!("{:04}-{:02}-{:02}", m.year, m.month, m.day)
        }
        DateTimePrecision::Hour => {
            m.minute = 0;
            m.second = 0;
            format!(
                "{:04}-{:02}-{:02}T{:02}:00:00{}",
                m.year,
                m.month,
                m.day,
                m.hour,
                offset_text(m.offset)
            )
        }
        DateTimePrecision::Minute => {
            m.second = 0;
            format!(
                "{:04}-{:02}-{:02}T{:02}:{:02}:00{}",
                m.year,
                m.month,
                m.day,
                m.hour,
                m.minute,
                offset_text(m.offset)
            )
        }
        DateTimePrecision::Second => format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{}",
            m.year,
            m.month,
            m.day,
            m.hour,
            m.minute,
            m.second,
            offset_text(m.offset)
        ),
    }
}

fn offset_text(offset: i16) -> String {
    if offset == 0 {
        "Z".to_string()
    } else {
        let sign = if offset < 0 { '-' } else { '+' };
        let m = offset.abs();
        format!("{sign}{:02}:{:02}", m / 60, m % 60)
    }
}

/// Read the field's value: a string for a point, a two-string array for a range. A malformed value
/// is no value at all — the two ends of a range are read together or not at all.
pub fn parse_value(value: &Value, range: bool, _precision: DateTimePrecision) -> [Option<Moment>; 2] {
    if range {
        let Some(items) = value.as_array() else {
            return [None, None];
        };
        if items.len() != 2 {
            return [None, None];
        }
        let start = items[0].as_str().and_then(parse_rfc3339);
        let end = items[1].as_str().and_then(parse_rfc3339);
        match (start, end) {
            (Some(a), Some(b)) => [Some(a), Some(b)],
            _ => [None, None],
        }
    } else {
        [value.as_str().and_then(parse_rfc3339), None]
    }
}

/// What a selection packs into the value plane: a string for a point, `[start, end]` for a range.
pub fn pack_value(
    values: [Option<Moment>; 2],
    range: bool,
    precision: DateTimePrecision,
) -> Option<Value> {
    if range {
        match (values[0], values[1]) {
            (Some(a), Some(b)) => Some(Value::Array(vec![
                Value::String(format_value(a, precision)),
                Value::String(format_value(b, precision)),
            ])),
            _ => None,
        }
    } else {
        values[0].map(|m| Value::String(format_value(m, precision)))
    }
}

struct Words {
    placeholder: &'static str,
    placeholder_time: &'static str,
    range_start: &'static str,
    range_end: &'static str,
    weekdays_short: [&'static str; 7],
    weekdays_long: [&'static str; 7],
    months_long: [&'static str; 12],
    months_short: [&'static str; 12],
    hour: &'static str,
    minute: &'static str,
    second: &'static str,
}

fn words(lang: DateTimeLang) -> &'static Words {
    static ZH: std::sync::OnceLock<Words> = std::sync::OnceLock::new();
    static EN: std::sync::OnceLock<Words> = std::sync::OnceLock::new();
    match lang {
        DateTimeLang::Zh => ZH.get_or_init(|| Words {
            placeholder: "选择日期",
            placeholder_time: "选择日期时间",
            range_start: "开始",
            range_end: "结束",
            weekdays_short: ["日", "一", "二", "三", "四", "五", "六"],
            weekdays_long: [
                "星期日",
                "星期一",
                "星期二",
                "星期三",
                "星期四",
                "星期五",
                "星期六",
            ],
            months_long: [
                "1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月",
            ],
            months_short: [
                "1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月",
            ],
            hour: "时",
            minute: "分",
            second: "秒",
        }),
        DateTimeLang::En => EN.get_or_init(|| Words {
            placeholder: "Select date",
            placeholder_time: "Select date and time",
            range_start: "Start",
            range_end: "End",
            weekdays_short: ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"],
            weekdays_long: [
                "Sunday",
                "Monday",
                "Tuesday",
                "Wednesday",
                "Thursday",
                "Friday",
                "Saturday",
            ],
            months_long: [
                "January",
                "February",
                "March",
                "April",
                "May",
                "June",
                "July",
                "August",
                "September",
                "October",
                "November",
                "December",
            ],
            months_short: [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ],
            hour: "Hour",
            minute: "Min",
            second: "Sec",
        }),
    }
}

fn month_title(year: i32, month: u8, lang: DateTimeLang) -> String {
    match lang {
        DateTimeLang::Zh => format!("{year}年{}月", month),
        DateTimeLang::En => format!("{} {year}", words(lang).months_long[month as usize - 1]),
    }
}

fn date_words(m: Moment, lang: DateTimeLang) -> String {
    let w = words(lang);
    match lang {
        DateTimeLang::Zh => format!(
            "{}年{}月{}日 {}",
            m.year,
            m.month,
            m.day,
            w.weekdays_long[weekday(m.year, m.month, m.day) as usize]
        ),
        DateTimeLang::En => format!(
            "{}, {} {}, {}",
            w.weekdays_long[weekday(m.year, m.month, m.day) as usize],
            w.months_short[m.month as usize - 1],
            m.day,
            m.year
        ),
    }
}

fn display_value(m: Moment, precision: DateTimePrecision, lang: DateTimeLang) -> String {
    let w = words(lang);
    let date = match lang {
        DateTimeLang::Zh => format!("{}年{}月{}日", m.year, m.month, m.day),
        DateTimeLang::En => format!(
            "{} {}, {}",
            w.months_short[m.month as usize - 1],
            m.day,
            m.year
        ),
    };
    let time = match precision {
        DateTimePrecision::Date => String::new(),
        DateTimePrecision::Hour => match lang {
            DateTimeLang::Zh => format!(" {:02}时", m.hour),
            DateTimeLang::En => format!(" {:02}:00", m.hour),
        },
        DateTimePrecision::Minute => format!(" {:02}:{:02}", m.hour, m.minute),
        DateTimePrecision::Second => format!(" {:02}:{:02}:{:02}", m.hour, m.minute, m.second),
    };
    format!("{date}{time}")
}

fn now_local() -> Moment {
    let d = js_sys::Date::new_0();
    Moment {
        year: d.get_full_year() as i32,
        month: (d.get_month() + 1) as u8,
        day: d.get_date() as u8,
        hour: d.get_hours() as u8,
        minute: d.get_minutes() as u8,
        second: d.get_seconds() as u8,
        offset: 0,
    }
}

type WriteFn = Arc<dyn Fn(usize, Option<Moment>) + Send + Sync>;

/// One scrollable single-choice wheel: a label over a list of values, each a button whose
/// `.selected` class reads the field's current value (so a pick re-colours one row without
/// rebuilding the list and losing its scroll position).
fn wheel_col(
    label: &'static str,
    values: Vec<u8>,
    unit: u8,
    side: usize,
    picked: RwSignal<[Option<Moment>; 2]>,
    write: WriteFn,
) -> AnyView {
    let items: Vec<AnyView> = values
        .into_iter()
        .map(|v| {
            let write = write.clone();
            button()
                .r#type("button")
                .class("dt-wheel-item")
                .class((
                    "selected",
                    move || {
                        let cur = picked.get()[side].map(|m| match unit {
                            0 => m.hour,
                            1 => m.minute,
                            _ => m.second,
                        });
                        cur == Some(v)
                    },
                ))
                .attr("role", "option")
                .attr(
                    "aria-selected",
                    move || {
                        let cur = picked.get()[side].map(|m| match unit {
                            0 => m.hour,
                            1 => m.minute,
                            _ => m.second,
                        });
                        if cur == Some(v) { "true" } else { "false" }
                    },
                )
                .on(ev::click, move |ev: web_sys::MouseEvent| {
                    ev.stop_propagation();
                    if let Some(mut m) = picked.get_untracked()[side] {
                        match unit {
                            0 => m.hour = v,
                            1 => m.minute = v,
                            _ => m.second = v,
                        }
                        write(side, Some(m));
                    }
                })
                .child(format!("{v:02}"))
                .into_any()
        })
        .collect();
    div()
        .class("dt-col")
        .child(div().class("dt-wheel-label").child(label))
        .child(
            div()
                .class("dt-wheel")
                .attr("role", "listbox")
                .attr("aria-label", label)
                .child(items),
        )
        .into_any()
}

/// The date-time picker component. Called from `picker_` when the kind is `DateTime`.
pub fn datetime_(
    accrete: Picker,
    ctx: &Ctx,
    lang: DateTimeLang,
    range: bool,
    precision: DateTimePrecision,
) -> AnyView {
    let ctx = ctx.clone();
    let tag = accrete.tag.clone().filter(|t| !t.is_empty());
    let field = tag
        .as_ref()
        .and_then(|t| ctx.loom.as_ref().and_then(|b| b.field(t)));

    let initial = match field {
        Some(sig) => sig.get_untracked(),
        None => use_source_untracked(&ctx, &accrete).unwrap_or(Value::Null),
    };
    let init_pair = parse_value(&initial, range, precision);
    let picked = RwSignal::new(init_pair);
    let seed = init_pair[0].unwrap_or_else(now_local);
    let seed2 = init_pair[1].unwrap_or(seed);
    let views = [
        RwSignal::new((seed.year, seed.month)),
        RwSignal::new((seed2.year, seed2.month)),
    ];
    let time_open = [RwSignal::new(false), RwSignal::new(false)];
    let open = RwSignal::new(false);

    if let Some(sig) = field {
        Effect::new(move |_| {
            picked.set(parse_value(&sig.get(), range, precision));
        });
    } else if tag.is_none() {
        let src = accrete.source.clone();
        let ctx2 = ctx.clone();
        Effect::new(move |_| {
            if let Some(v) = value_of(&ctx2, src.as_ref(), true) {
                picked.set(parse_value(&v, range, precision));
            }
        });
    }

    let write: WriteFn = {
        let ctx = ctx.clone();
        let tag = tag.clone();
        Arc::new(move |side, value| {
            if locked(ctx.loom.as_ref()) {
                return;
            }
            let side = if range { side.min(1) } else { 0 };
            let mut next = picked.get_untracked();
            next[side] = value;
            picked.set(next);
            if let (Some(sig), Some(name)) = (field, tag.clone())
                && let Some(packed) = pack_value(next, range, precision)
            {
                sig.set(packed);
                field_changed(&ctx, ctx.loom.as_ref(), &name, Some(Emit::IMMEDIATE));
                if !range && precision == DateTimePrecision::Date {
                    open.set(false);
                }
            }
        })
    };

    let css = {
        let mut internal: Vec<String> = vec!["picker".into(), "datetime".into(), "flex".into()];
        common_internal(&accrete, &mut internal);
        component_class("picker", &internal.join(" "), &external_classes(&accrete))
    };
    let anchor = next_anchor_name("picker");
    let pop_ref = NodeRef::<Div>::new();
    let scrim_ref = NodeRef::<Div>::new();

    let toggle = {
        let ctx = ctx.clone();
        move |_ev: web_sys::MouseEvent| {
            if !locked(ctx.loom.as_ref()) {
                open.set(!open.get_untracked());
            }
        }
    };
    let close = move |_ev: web_sys::MouseEvent| open.set(false);

    {
        Effect::new(move |_| {
            if open.get() {
                if let Some(el) = scrim_ref.get() {
                    top_layer_show(&el);
                }
                if let Some(el) = pop_ref.get() {
                    top_layer_show(&el);
                }
            } else {
                if let Some(el) = pop_ref.get() {
                    top_layer_hide(&el);
                }
                if let Some(el) = scrim_ref.get() {
                    top_layer_hide(&el);
                }
                time_open[0].set(false);
                time_open[1].set(false);
            }
        });
    }
    let esc = window_event_listener(ev::keydown, move |ev| {
        if ev.key() == "Escape" && open.get_untracked() {
            open.set(false);
        }
    });
    on_cleanup(move || esc.remove());

    let side_panel: Arc<dyn Fn(usize) -> AnyView + Send + Sync> = {
        let ctx = ctx.clone();
        let write = write.clone();
        Arc::new(move |side: usize| {
            let w = words(lang);
            let view_sig = views[side];

            let nav = |icon: &'static str, dy: i32, dm: i32, aria: &'static str| -> AnyView {
                // Year arrows are a doubled chevron, month arrows a single chevron (`《` / `<`);
                // both are inline SVG strokes at the same ~120° vertex angle (wide like 《) so the
                // shape does not depend on a font. The right-side arrows mirror with `scaleX(-1)` in CSS.
                let (view_box, path_d, width) = if icon.contains("year") {
                    (
                        "0 0 14 16",
                        "M 6.5 2 L 3 8 L 6.5 14 M 12 2 L 8.5 8 L 12 14",
                        "12",
                    )
                } else {
                    ("0 0 8 16", "M 6 2 L 2.5 8 L 6 14", "7")
                };
                button()
                    .r#type("button")
                    .class("dt-nav")
                    .attr("aria-label", aria)
                    .attr("title", aria)
                    .on(ev::click, move |ev: web_sys::MouseEvent| {
                        ev.stop_propagation();
                        let (y, m) = view_sig.get_untracked();
                        let (ny, nm) = if dy != 0 {
                            ((y + dy).clamp(1, 9999), m)
                        } else {
                            shift_month(y, m, dm)
                        };
                        view_sig.set((ny, nm));
                    })
                    .child(
                        leptos::svg::svg()
                            .class(format!("dt-icon {icon}"))
                            .attr("viewBox", view_box)
                            .attr("width", width)
                            .attr("height", "14")
                            .attr("aria-hidden", "true")
                            .child(leptos::svg::path().attr("d", path_d)),
                    )
                    .into_any()
            };

            let head = div()
                .class("dt-head")
                .child(nav("prev-year", -1, 0, "previous year"))
                .child(nav("prev-month", 0, -1, "previous month"))
                .child(
                    div()
                        .class("dt-title")
                        .child(move || {
                            let (y, m) = view_sig.get();
                            month_title(y, m, lang)
                        }),
                )
                .child(nav("next-month", 0, 1, "next month"))
                .child(nav("next-year", 1, 0, "next year"));

            let now_line = div().class("dt-now").child(move || {
                let current = picked.get()[side].unwrap_or_else(now_local);
                date_words(current, lang)
            });

            let weekdays = div().class("dt-weekdays").child(
                w.weekdays_short
                    .iter()
                    .map(|d| div().class("dt-weekday").child(*d).into_any())
                    .collect::<Vec<_>>(),
            );

            let grid_write = write.clone();
            let grid_ctx = ctx.clone();
            let grid = div().class("dt-grid").child(move || {
                let (vyear, vmonth) = view_sig.get();
                let pair = picked.get();
                let selected = pair[side];
                let today = now_local();
                let first_wd = i64::from(weekday(vyear, vmonth, 1));
                let first_day = days_from_civil(vyear, vmonth, 1);
                let month_end = days_from_civil(vyear, vmonth, days_in_month(vyear, vmonth));
                let start_days = pair[0].map(|s| days_from_civil(s.year, s.month, s.day));
                let end_days = pair[1].map(|e| days_from_civil(e.year, e.month, e.day));
                let highlight = if range {
                    match side {
                        0 => pair[0].map(|s| {
                            let lo = days_from_civil(s.year, s.month, s.day);
                            let hi = pair[1]
                                .map(|e| days_from_civil(e.year, e.month, e.day))
                                .unwrap_or(i64::MAX)
                                .min(month_end);
                            (lo, hi)
                        }),
                        _ => pair[1].map(|e| {
                            let hi = days_from_civil(e.year, e.month, e.day);
                            let lo = pair[0]
                                .map(|s| days_from_civil(s.year, s.month, s.day))
                                .unwrap_or(i64::MIN)
                                .max(first_day);
                            (lo, hi)
                        }),
                    }
                } else {
                    None
                };
                (0..42)
                    .map(|i| {
                        let cell_days = first_day - first_wd + i;
                        let (cy, cm, cd) = civil_from_days(cell_days);
                        let outside = cy != vyear || cm != vmonth;
                        let is_today = cy == today.year && cm == today.month && cd == today.day;
                        let is_selected = selected
                            .is_some_and(|m| m.year == cy && m.month == cm && m.day == cd);
                        let in_range = highlight
                            .is_some_and(|(lo, hi)| lo <= hi && cell_days >= lo && cell_days <= hi);
                        let is_disabled = range
                            && match side {
                                0 => end_days.is_some_and(|e| cell_days > e),
                                _ => start_days.is_some_and(|s| cell_days < s),
                            };
                        let write = grid_write.clone();
                        let lock_ctx = grid_ctx.clone();
                        let time_sig = time_open[side];
                        button()
                            .r#type("button")
                            .class("dt-day")
                            .class(("outside", outside))
                            .class(("today", is_today))
                            .class(("in-range", in_range))
                            .class(("selected", is_selected))
                            .attr("disabled", is_disabled.then_some(""))
                            .attr(
                                "aria-pressed",
                                if is_selected { "true" } else { "false" },
                            )
                            .on(ev::click, move |ev: web_sys::MouseEvent| {
                                ev.stop_propagation();
                                if is_disabled || locked(lock_ctx.loom.as_ref()) {
                                    return;
                                }
                                let base = picked.get_untracked()[side]
                                    .unwrap_or_else(|| Moment::date(cy, cm, cd));
                                let m = Moment {
                                    year: cy,
                                    month: cm,
                                    day: cd,
                                    hour: if precision == DateTimePrecision::Date {
                                        0
                                    } else {
                                        base.hour
                                    },
                                    minute: if matches!(
                                        precision,
                                        DateTimePrecision::Date | DateTimePrecision::Hour
                                    ) {
                                        0
                                    } else {
                                        base.minute
                                    },
                                    second: if precision == DateTimePrecision::Second {
                                        base.second
                                    } else {
                                        0
                                    },
                                    offset: base.offset,
                                };
                                write(side, Some(m));
                                if precision.has_time() {
                                    time_sig.set(true);
                                }
                            })
                            .child(cd.to_string())
                            .into_any()
                    })
                    .collect::<Vec<_>>()
            });

            let time_write = write.clone();
            let time_area = div().class("dt-time-host").child(move || {
                if !precision.has_time() || !time_open[side].get() {
                    return None;
                }
                let mut cols: Vec<AnyView> = vec![wheel_col(
                    w.hour,
                    (0..24).collect(),
                    0,
                    side,
                    picked,
                    time_write.clone(),
                )];
                if matches!(
                    precision,
                    DateTimePrecision::Minute | DateTimePrecision::Second
                ) {
                    cols.push(wheel_col(
                        w.minute,
                        (0..60).collect(),
                        1,
                        side,
                        picked,
                        time_write.clone(),
                    ));
                }
                if precision == DateTimePrecision::Second {
                    cols.push(wheel_col(
                        w.second,
                        (0..60).collect(),
                        2,
                        side,
                        picked,
                        time_write.clone(),
                    ));
                }
                Some(
                    div()
                        .class("dt-time")
                        .attr("role", "group")
                        .child(cols)
                        .into_any(),
                )
            });

            let mut parts: Vec<AnyView> = Vec::new();
            if range {
                parts.push(
                    div()
                        .class("dt-side-label")
                        .child(if side == 0 { w.range_start } else { w.range_end })
                        .into_any(),
                );
            }
            parts.push(head.into_any());
            parts.push(now_line.into_any());
            parts.push(weekdays.into_any());
            parts.push(grid.into_any());
            parts.push(time_area.into_any());
            div().class("dt-side").child(parts).into_any()
        })
    };

    let trigger_text = move || {
        let pair = picked.get();
        let w = words(lang);
        match (range, pair[0], pair[1]) {
            (false, Some(m), _) => display_value(m, precision, lang).into_any(),
            (false, None, _) => {
                let placeholder = if precision.has_time() {
                    w.placeholder_time
                } else {
                    w.placeholder
                };
                span().class("muted").child(placeholder).into_any()
            }
            (true, a, b) => {
                let left = a
                    .map(|m| display_value(m, precision, lang))
                    .unwrap_or_else(|| w.range_start.to_string());
                let right = b
                    .map(|m| display_value(m, precision, lang))
                    .unwrap_or_else(|| w.range_end.to_string());
                span()
                    .class("dt-range-text")
                    .child(format!("{left} – {right}"))
                    .into_any()
            }
        }
    };

    let popup = {
        let side_panel = side_panel.clone();
        let ctx_box = ctx.clone();
        let anchor = anchor.clone();
        move || {
            open.get().then(|| {
                let place = format!(
                    "position: fixed; inset: auto; position-anchor: {anchor}; position-area: bottom span-left; \
                     margin: 4px 0 0 0; padding: 0; border: 0; background: transparent; overflow: visible;"
                );
                let mut sides: Vec<AnyView> = vec![side_panel(0)];
                if range {
                    sides.push(div().class("dt-sep").into_any());
                    sides.push(side_panel(1));
                }
                div()
                    .class("dt-pop")
                    .attr("popover", "manual")
                    .attr("role", "dialog")
                    .style(place)
                    .node_ref(pop_ref)
                    .child(
                        div()
                            .class("dt-panel is-border is-shadow")
                            .child(div().class("dt-sides").child(sides))
                            .child(rough::drawn_border(&ctx_box, None)),
                    )
                    .into_any()
            })
        }
    };

    let is_locked = {
        let ctx = ctx.clone();
        move || locked(ctx.loom.as_ref()).then_some("")
    };
    let layer = rough::drawn_border(&ctx, accrete.id.as_deref());
    let node_id = node_id(&accrete);

    div()
        .class(css)
        .attr("id", node_id)
        .attr("aria-disabled", is_locked)
        .style(format!(
            "position: relative; anchor-name: {anchor}; flex-direction: row; align-items: center;"
        ))
        .child(
            div()
                .class("dt-trigger flex row as-stretch")
                .style("align-items: center; gap: 6px; cursor: pointer;")
                .on(ev::click, toggle)
                .child(trigger_text)
                .child(span().class("muted").child("▾")),
        )
        .child(move || {
            open.get().then(|| {
                div()
                    .class("dt-scrim")
                    .attr("popover", "manual")
                    .style(
                        "position: fixed; inset: 0; width: 100vw; height: 100vh; margin: 0; \
                         padding: 0; border: 0; background: transparent; overflow: visible;",
                    )
                    .node_ref(scrim_ref)
                    .on(ev::click, close)
                    .into_any()
            })
        })
        .child(popup)
        .child(layer)
        .into_any()
}

#[cfg(test)]
mod datetime_tests {
    use super::*;

    #[test]
    fn parses_rfc3339_text_and_rejects_near_misses() {
        let m = parse_rfc3339("2026-12-23T14:30:05+08:00").unwrap();
        assert_eq!(
            (m.year, m.month, m.day, m.hour, m.minute, m.second, m.offset),
            (2026, 12, 23, 14, 30, 5, 480)
        );
        assert_eq!(parse_rfc3339("2026-12-23").unwrap().hour, 0);
        assert_eq!(parse_rfc3339("2026-12-23T14:30:05.125Z").unwrap().second, 5);
        assert!(parse_rfc3339("2026-12-23 14:30:05Z").is_none());
        assert!(parse_rfc3339("2026-02-30T00:00:00Z").is_none());
        assert!(parse_rfc3339("2026-12-23T24:00:00Z").is_none());
        assert!(parse_rfc3339("not a date").is_none());
        assert!(parse_rfc3339("2026-12-23T14:30:05").is_none());
    }

    #[test]
    fn precision_truncates_what_it_writes() {
        let m = parse_rfc3339("2026-12-23T14:30:05+08:00").unwrap();
        assert_eq!(format_value(m, DateTimePrecision::Date), "2026-12-23");
        assert_eq!(
            format_value(m, DateTimePrecision::Hour),
            "2026-12-23T14:00:00+08:00"
        );
        assert_eq!(
            format_value(m, DateTimePrecision::Minute),
            "2026-12-23T14:30:00+08:00"
        );
        assert_eq!(
            format_value(m, DateTimePrecision::Second),
            "2026-12-23T14:30:05+08:00"
        );
    }

    #[test]
    fn calendar_arithmetic_matches_known_dates() {
        assert_eq!(weekday(1970, 1, 1), 4, "1970-01-01 was a Thursday");
        assert_eq!(weekday(2026, 12, 23), 3, "2026-12-23 is a Wednesday");
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2026, 2), 28);
        assert_eq!(shift_month(2026, 12, 1), (2027, 1));
        assert_eq!(shift_month(2026, 1, -1), (2025, 12));
        let (y, m, d) = civil_from_days(days_from_civil(2026, 12, 23));
        assert_eq!((y, m, d), (2026, 12, 23));
    }

    #[test]
    fn range_is_a_two_string_pair_and_must_be_complete() {
        let a = parse_rfc3339("2026-12-23").unwrap();
        let b = parse_rfc3339("2026-12-24").unwrap();
        let packed = pack_value([Some(a), Some(b)], true, DateTimePrecision::Date).unwrap();
        assert_eq!(packed, serde_json::json!(["2026-12-23", "2026-12-24"]));
        assert!(pack_value([Some(a), None], true, DateTimePrecision::Date).is_none());
        let decoded = parse_value(&packed, true, DateTimePrecision::Date);
        assert_eq!(decoded[0].unwrap().day, 23);
        assert_eq!(decoded[1].unwrap().day, 24);
        let bad = parse_value(
            &serde_json::json!(["2026-12-23", "nope"]),
            true,
            DateTimePrecision::Date,
        );
        assert!(bad[0].is_none() && bad[1].is_none());
    }
}
