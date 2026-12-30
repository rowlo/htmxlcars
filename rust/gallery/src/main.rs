//! Serves the gallery with live htmx round trips: gallery [port]

mod calculator;
mod clock;
#[rustfmt::skip]
mod generated;
mod manual;
mod schedule;
mod theme;

use axum::Router;
use axum::body::Bytes;
use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use generated::*;
use htmxlcars::Asset;

/// The parameters of a request, each with all of its values.
type Query<'a> = &'a [(&'a str, &'a [&'a str])];
type Render = fn(Query, &mut String);

const HTML: &str = "text/html; charset=utf-8";

const PAGES: &[(&str, Render)] = &[
    ("/analytical.html", |query, out| pages::Analytical::new(query).render(out)),
    ("/blocks.html", |query, out| pages::Blocks::new(query).render(out)),
    ("/buttons.html", |query, out| pages::Buttons::new(query).render(out)),
    ("/feedback.html", |query, out| pages::Feedback::new(query).render(out)),
    ("/forms.html", |query, out| pages::Forms::new(query).render(out)),
    ("/guide.html", |query, out| pages::Guide::new(query).render(out)),
    ("/index.html", |query, out| pages::Index::new(query).render(out)),
    ("/live.html", |query, out| pages::Live::new(query).render(out)),
    ("/message.html", |query, out| pages::Message::new(query).render(out)),
    ("/slide.html", |query, out| pages::Slide::new(query).render(out)),
    ("/text.html", |query, out| pages::Text::new(query).render(out)),
    ("/themes.html", |query, out| pages::Themes::new(query).render(out)),
];

const ENDPOINTS: &[(&str, Render)] = &[
    ("/api/calculator", |query, out| manual::Calculator::new(query).render(out)),
    ("/api/clock", |query, out| api::Clock::new(query).render(out)),
    ("/api/control", |query, out| api::Control::new(query).render(out)),
    ("/api/crew", |query, out| manual::Crew::new(query).render(out)),
    ("/api/dial", |query, out| manual::Dial::new(query).render(out)),
    ("/api/stardate", |query, out| api::Stardate::new(query).render(out)),
    ("/api/tabs", |query, out| api::Tabs::new(query).render(out)),
    ("/api/theme", |query, out| api::Theme::new(query).render(out)),
];

const ASSETS: &[Asset] = &[
    Asset {
        path: "/css/gallery.css",
        content_type: "text/css; charset=utf-8",
        bytes: include_bytes!("../../../gallery/static/css/gallery.css"),
    },
    Asset {
        path: "/js/htmx.min-4.0.2.js",
        content_type: "text/javascript; charset=utf-8",
        bytes: include_bytes!("../../../gallery/static/js/htmx.min-4.0.2.js"),
    },
];

async fn answer(uri: Uri, headers: HeaderMap, body: Bytes) -> Response {
    let path = if uri.path() == "/" { "/index.html" } else { uri.path() };
    if let Some((_, render)) = PAGES.iter().find(|page| page.0 == path) {
        return html(&headers, |out| render(&[], out));
    }
    if let Some((_, render)) = ENDPOINTS.iter().find(|endpoint| endpoint.0 == path) {
        return html(&headers, |out| with_query(&[uri.query().unwrap_or("").as_bytes(), &body], |query| render(query, out)));
    }
    match ASSETS.iter().chain(htmxlcars::ASSETS).find(|asset| asset.path == path) {
        Some(asset) => ([(header::CONTENT_TYPE, asset.content_type)], asset.bytes).into_response(),
        None => (StatusCode::NOT_FOUND, [(header::CONTENT_TYPE, "text/plain")], "not found").into_response(),
    }
}

fn html(headers: &HeaderMap, render: impl FnOnce(&mut String)) -> Response {
    let cookie = theme::recognize(headers);
    let mut out = String::new();
    render(&mut out);
    let mut response = ([(header::CONTENT_TYPE, HTML)], out).into_response();
    if let Some(cookie) = cookie.and_then(|cookie| cookie.parse().ok()) {
        response.headers_mut().insert(header::SET_COOKIE, cookie);
    }
    response
}

/// Reads the parameters in the order in which they came, and groups the values by name.
fn with_query(encoded: &[&[u8]], work: impl FnOnce(Query)) {
    let pairs: Vec<_> = encoded.iter().flat_map(|part| form_urlencoded::parse(part)).collect();
    let mut groups: Vec<(&str, Vec<&str>)> = Vec::new();
    for (name, value) in &pairs {
        match groups.iter_mut().find(|(known, _)| known == name) {
            Some((_, values)) => values.push(value),
            None => groups.push((name, vec![value])),
        }
    }
    let query: Vec<(&str, &[&str])> = groups.iter().map(|(name, values)| (*name, &values[..])).collect();
    work(&query);
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let port: u16 = std::env::args().nth(1).map_or(Ok(8080), |port| port.parse())?;
    tokio::runtime::Builder::new_multi_thread().enable_io().build()?.block_on(async {
        let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
        println!("gallery on http://localhost:{port}");
        axum::serve(listener, Router::new().fallback(answer)).await?;
        Ok(())
    })
}
