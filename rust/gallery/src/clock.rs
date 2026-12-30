//! What the templates call as `LocalTime.now()` and `ZonedDateTime.now()`.

use htmxlcars::{LocalTime, ZonedDateTime};

pub fn zoned_date_time() -> ZonedDateTime {
    ZonedDateTime::now()
}

pub fn local_time() -> LocalTime {
    zoned_date_time().time()
}
