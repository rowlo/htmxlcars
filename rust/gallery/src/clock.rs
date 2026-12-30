//! What the templates call as `LocalTime.now()` and `ZonedDateTime.now()`.

use htmxlcars::{DateTime, Time};

pub fn date_time() -> DateTime {
    DateTime::now()
}

pub fn time() -> Time {
    date_time().time()
}
