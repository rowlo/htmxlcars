//! LCARS components for apps with htmx 4. Every component is a struct: `new` takes the required values, all others are fields.
//!
//! ```
//! use htmxlcars::components::Button;
//!
//! let mut html = String::new();
//! Button { label: "History", href: Some("/history"), color: Some("hopbush"), ..Button::new() }.render(&mut html);
//! assert!(html.contains("href=\"/history\""));
//! ```

#[rustfmt::skip]
mod generated;
pub use generated::*;
pub use kte_runtime::{Content, LocalTime, ZonedDateTime};

/// A file that the app has to serve at `path`.
#[derive(Debug, Clone, Copy)]
pub struct Asset {
    pub path: &'static str,
    pub content_type: &'static str,
    pub bytes: &'static [u8],
}

pub const ASSETS: &[Asset] = &[
    Asset { path: "/lcars/lcars.css", content_type: "text/css; charset=utf-8", bytes: include_bytes!("../assets/lcars.css") },
    Asset {
        path: "/lcars/LCARSGTJ3.ttf",
        content_type: "font/ttf",
        bytes: include_bytes!("../../../components/font/LCARSGTJ3.ttf"),
    },
    Asset {
        path: "/lcars/js/dial-1.0.0.js",
        content_type: "text/javascript; charset=utf-8",
        bytes: include_bytes!("../../../components/js/dial-1.0.0.js"),
    },
    Asset {
        path: "/lcars/js/tooltip-1.0.0.js",
        content_type: "text/javascript; charset=utf-8",
        bytes: include_bytes!("../../../components/js/tooltip-1.0.0.js"),
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_links_only_assets_that_exist_and_all_scripts() {
        let mut html = String::new();
        layouts::Document::new("Test", &|_| {}).render(&mut html);
        let links: Vec<&str> =
            html.split('"').filter(|part| part.starts_with("/lcars/")).map(|link| link.split('?').next().unwrap()).collect();
        assert!(links.contains(&"/lcars/lcars.css"), "{html}");
        for link in &links {
            assert!(ASSETS.iter().any(|asset| asset.path == *link), "no asset {link}");
        }
        for asset in ASSETS.iter().filter(|asset| asset.path.ends_with(".js")) {
            assert!(links.contains(&asset.path), "no page loads {}", asset.path);
        }
    }
}
