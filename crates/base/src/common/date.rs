// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/date.ts.

use std::time::{SystemTime, UNIX_EPOCH};

const MINUTE: i64 = 60;
const HOUR: i64 = MINUTE * 60;
const DAY: i64 = HOUR * 24;
const WEEK: i64 = DAY * 7;
const MONTH: i64 = DAY * 30;
const YEAR: i64 = DAY * 365;

pub fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn get_expiration_time(expires_in: Option<i64>, now: Option<i64>) -> Option<i64> {
    let now = now.unwrap_or_else(now_millis);
    expires_in.map(|v| now + v * 1000)
}

pub fn is_expired(expires_at: Option<i64>, now: Option<i64>) -> bool {
    let now = now.unwrap_or_else(now_millis);
    expires_at.map(|v| v <= now).unwrap_or(false)
}

pub fn get_remaining_time_in_seconds(expires_at: Option<i64>, now: Option<i64>) -> Option<i64> {
    let now = now.unwrap_or_else(now_millis);
    expires_at.map(|expires_at| {
        let remaining = ((expires_at - now) as f64 / 1000.0).ceil() as i64;
        if remaining > 0 {
            Some(remaining)
        } else {
            None
        }
    })?
}

pub fn from_now(
    date: i64,
    append_ago_label: bool,
    use_full_time_words: bool,
    disallow_now: bool,
    now_override: Option<i64>,
) -> String {
    let now = now_override.unwrap_or_else(now_millis);
    let seconds = ((now - date) as f64 / 1000.0).round() as i64;

    if seconds < -30 {
        // in X
        let inner = from_now(now + seconds * 1000, false, use_full_time_words, disallow_now, Some(now));
        return format!("in {}", inner);
    }

    if !disallow_now && seconds < 30 {
        return "now".to_string();
    }

    let mut value: i64;
    if seconds < MINUTE {
        value = seconds;
        if append_ago_label {
            if value == 1 {
                return if use_full_time_words {
                    format!("{} second ago", value)
                } else {
                    format!("{} sec ago", value)
                };
            } else {
                return if use_full_time_words {
                    format!("{} seconds ago", value)
                } else {
                    format!("{} secs ago", value)
                };
            }
        } else {
            if value == 1 {
                return if use_full_time_words {
                    format!("{} second", value)
                } else {
                    format!("{} sec", value)
                };
            } else {
                return if use_full_time_words {
                    format!("{} seconds", value)
                } else {
                    format!("{} secs", value)
                };
            }
        }
    }

    if seconds < HOUR {
        value = (seconds as f64 / MINUTE as f64).round() as i64;
        if append_ago_label {
            if value == 1 {
                return if use_full_time_words {
                    format!("{} minute ago", value)
                } else {
                    format!("{} min ago", value)
                };
            } else {
                return if use_full_time_words {
                    format!("{} minutes ago", value)
                } else {
                    format!("{} mins ago", value)
                };
            }
        } else {
            if value == 1 {
                return if use_full_time_words {
                    format!("{} minute", value)
                } else {
                    format!("{} min", value)
                };
            } else {
                return if use_full_time_words {
                    format!("{} minutes", value)
                } else {
                    format!("{} mins", value)
                };
            }
        }
    }

    if seconds < DAY {
        value = (seconds as f64 / HOUR as f64).round() as i64;
        if append_ago_label {
            if value == 1 {
                return if use_full_time_words {
                    format!("{} hour ago", value)
                } else {
                    format!("{} hr ago", value)
                };
            } else {
                return if use_full_time_words {
                    format!("{} hours ago", value)
                } else {
                    format!("{} hrs ago", value)
                };
            }
        } else {
            if value == 1 {
                return if use_full_time_words {
                    format!("{} hour", value)
                } else {
                    format!("{} hr", value)
                };
            } else {
                return if use_full_time_words {
                    format!("{} hours", value)
                } else {
                    format!("{} hrs", value)
                };
            }
        }
    }

    if seconds < WEEK {
        value = (seconds as f64 / DAY as f64).round() as i64;
        if append_ago_label {
            return if value == 1 {
                format!("{} day ago", value)
            } else {
                format!("{} days ago", value)
            };
        } else {
            return if value == 1 {
                format!("{} day", value)
            } else {
                format!("{} days", value)
            };
        }
    }

    if seconds < MONTH {
        value = (seconds as f64 / WEEK as f64).round() as i64;
        if append_ago_label {
            if value == 1 {
                return if use_full_time_words {
                    format!("{} week ago", value)
                } else {
                    format!("{} wk ago", value)
                };
            } else {
                return if use_full_time_words {
                    format!("{} weeks ago", value)
                } else {
                    format!("{} wks ago", value)
                };
            }
        } else {
            if value == 1 {
                return if use_full_time_words {
                    format!("{} week", value)
                } else {
                    format!("{} wk", value)
                };
            } else {
                return if use_full_time_words {
                    format!("{} weeks", value)
                } else {
                    format!("{} wks", value)
                };
            }
        }
    }

    if seconds < YEAR {
        value = (seconds as f64 / MONTH as f64).round() as i64;
        if append_ago_label {
            if value == 1 {
                return if use_full_time_words {
                    format!("{} month ago", value)
                } else {
                    format!("{} mo ago", value)
                };
            } else {
                return if use_full_time_words {
                    format!("{} months ago", value)
                } else {
                    format!("{} mos ago", value)
                };
            }
        } else {
            if value == 1 {
                return if use_full_time_words {
                    format!("{} month", value)
                } else {
                    format!("{} mo", value)
                };
            } else {
                return if use_full_time_words {
                    format!("{} months", value)
                } else {
                    format!("{} mos", value)
                };
            }
        }
    }

    value = (seconds as f64 / YEAR as f64).round() as i64;
    if append_ago_label {
        if value == 1 {
            return if use_full_time_words {
                format!("{} year ago", value)
            } else {
                format!("{} yr ago", value)
            };
        } else {
            return if use_full_time_words {
                format!("{} years ago", value)
            } else {
                format!("{} yrs ago", value)
            };
        }
    } else {
        if value == 1 {
            return if use_full_time_words {
                format!("{} year", value)
            } else {
                format!("{} yr", value)
            };
        } else {
            return if use_full_time_words {
                format!("{} years", value)
            } else {
                format!("{} yrs", value)
            };
        }
    }
}

pub fn from_now_by_day(date: i64, append_ago_label: bool, use_full_time_words: bool) -> String {
    // UTC midnight today/yesterday approximation.
    let now = now_millis();
    let today_midnight = now - (now % (DAY as i64 * 1000));
    let yesterday_midnight = today_midnight - DAY as i64 * 1000;

    if date > today_midnight {
        return "Today".to_string();
    }
    if date > yesterday_midnight {
        return "Yesterday".to_string();
    }
    from_now(date, append_ago_label, use_full_time_words, false, None)
}

pub fn get_duration_string(ms: i64, use_full_time_words: bool) -> String {
    let seconds = (ms as f64 / 1000.0).abs();
    if seconds < 1.0 {
        return if use_full_time_words {
            format!("{} milliseconds", ms)
        } else {
            format!("{}ms", ms)
        };
    }
    let minute = MINUTE as f64;
    let hour = HOUR as f64;
    let day = DAY as f64;
    if seconds < minute {
        let val = (ms as f64 / 1000.0).round() / 1.0;
        return if use_full_time_words {
            format!("{} seconds", (ms as f64 / 1000.0).round() as i64)
        } else {
            format!("{}s", (ms as f64 / 1000.0).round() as i64)
        };
    }
    if seconds < hour {
        let val = (ms as f64 / (1000.0 * minute)).round() as i64;
        return if use_full_time_words {
            format!("{} minutes", val)
        } else {
            format!("{} mins", val)
        };
    }
    if seconds < day {
        let val = (ms as f64 / (1000.0 * hour)).round() as i64;
        return if use_full_time_words {
            format!("{} hours", val)
        } else {
            format!("{} hrs", val)
        };
    }
    let val = (ms as f64 / (1000.0 * day)).round() as i64;
    format!("{} days", val)
}

pub fn to_local_iso_string(date_ms: i64) -> String {
    // Use UTC fields.
    // Convert ms to seconds.
    let secs = date_ms / 1000;
    let millis = (date_ms % 1000 + 1000) % 1000;
    // Use chrono? Not available. Implement simple UTC conversion.
    // We'll use time crate? Not available. Use manual days algorithm.
    let (y, m, d, hh, mm, ss) = utc_components(secs);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        y, m, d, hh, mm, ss, millis
    )
}

fn utc_components(mut secs: i64) -> (i64, i64, i64, i64, i64, i64) {
    if secs < 0 {
        secs = 0;
    }
    let mut days = secs / 86400;
    let rem = secs % 86400;
    let hh = rem / 3600;
    let mm = (rem % 3600) / 60;
    let ss = rem % 60;

    // Convert days since epoch to Y/M/D (civil calendar algorithm).
    // Based on Howard Hinnant's days_from_civil inverse.
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d, hh, mm, ss)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expiration_helpers() {
        assert_eq!(get_expiration_time(Some(2), Some(1000)), Some(3000));
        assert!(is_expired(Some(500), Some(1000)));
        assert_eq!(get_remaining_time_in_seconds(Some(3000), Some(1000)), Some(2));
    }

    #[test]
    fn duration_string() {
        assert_eq!(get_duration_string(500, false), "500ms");
    }
}