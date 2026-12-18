//! Logo d'un site : l'icône déclarée par sa page, sinon `/favicon.ico`.
//!
//! L'adresse est saisie dans l'application : le serveur ne contacte que des
//! adresses publiques (jamais la machine ni le réseau local), redirections
//! comprises, avec une durée et une taille limitées.

use std::io::Cursor;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use futures::StreamExt;
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, ImageReader, Limits};
use regex::Regex;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::redirect::Policy;
use resvg::{tiny_skia, usvg};
use url::{Host, Url};

const TOTAL_TIMEOUT: Duration = Duration::from_secs(8);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(4);
const MAX_REDIRECTS: usize = 5;
const MAX_PAGE_BYTES: usize = 512 * 1024;
const MAX_ICON_BYTES: usize = 1024 * 1024;
const MAX_ICON_SIDE: u32 = 2048;
/// Icônes essayées avant d'abandonner.
const MAX_CANDIDATES: usize = 4;
/// Côté du logo enregistré.
const LOGO_SIDE: u32 = 64;

// --- Adresses autorisées ---

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_documentation()
        || a == 0
        || a >= 224
        || (a == 100 && (64..128).contains(&b))
        || (a == 192 && b == 0 && c == 0)
        || (a == 198 && (b == 18 || b == 19)))
}

fn is_public_v6(ip: Ipv6Addr) -> bool {
    if let Some(v4) = ip.to_ipv4_mapped() {
        return is_public_v4(v4);
    }
    let [first, second, ..] = ip.segments();
    // Seul 2000::/3 est public ; 6to4, Teredo et documentation exclus.
    (0x2000..0x4000).contains(&first)
        && first != 0x2002
        && !(first == 0x2001 && matches!(second, 0 | 0xdb8))
}

fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_public_v4(ip),
        IpAddr::V6(ip) => is_public_v6(ip),
    }
}

/// Adresse web dont l'hôte, s'il est une IP, est public. Les noms de domaine
/// sont vérifiés à la résolution ([`PublicResolver`]).
fn allowed(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
        && match url.host() {
            Some(Host::Domain(_)) => true,
            Some(Host::Ipv4(ip)) => is_public_v4(ip),
            Some(Host::Ipv6(ip)) => is_public_v6(ip),
            None => false,
        }
}

/// Résolution DNS qui écarte les adresses non publiques.
struct PublicResolver;

impl Resolve for PublicResolver {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0))
                .await?
                .filter(|address| is_public(address.ip()))
                .collect();
            if found.is_empty() {
                return Err("aucune adresse publique".into());
            }
            Ok(Box::new(found.into_iter()) as Addrs)
        })
    }
}

static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (compatible; LinkPreview/1.0)")
        .timeout(REQUEST_TIMEOUT)
        .no_proxy()
        .dns_resolver(Arc::new(PublicResolver))
        .redirect(Policy::custom(|attempt| {
            if attempt.previous().len() > MAX_REDIRECTS || !allowed(attempt.url()) {
                attempt.stop()
            } else {
                attempt.follow()
            }
        }))
        .build()
        .expect("client HTTP des logos")
});

/// Contenu et adresse finale. Au-delà de `limit` : coupé si `truncate`, sinon refusé.
async fn fetch(url: Url, limit: usize, truncate: bool) -> Option<(Vec<u8>, Url)> {
    if !allowed(&url) {
        return None;
    }
    let response = CLIENT.get(url).send().await.ok()?;
    if !response.status().is_success() {
        return None;
    }
    let address = response.url().clone();
    let mut body = Vec::new();
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        body.extend_from_slice(&chunk.ok()?);
        if body.len() > limit {
            if !truncate {
                return None;
            }
            body.truncate(limit);
            break;
        }
    }
    Some((body, address))
}

// --- Icônes déclarées par la page ---

static LINK_TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<link\s[^>]*>").unwrap());
static ATTRIBUTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)\s(rel|href|sizes)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'>]+))"#)
        .unwrap()
});

/// Plus petit = essayé d'abord : la plus petite icône assez nette, puis les trop petites.
fn preference(side: u32) -> u32 {
    if side >= LOGO_SIDE {
        side
    } else {
        u32::MAX - side
    }
}

/// Icône déclarée par une balise `<link>`, avec son rang.
fn declared_icon(tag: &str, page: &Url) -> Option<(u32, Url)> {
    let (mut rel, mut href, mut sizes) = (String::new(), String::new(), String::new());
    for found in ATTRIBUTE.captures_iter(tag) {
        let Some(value) = found.get(2).or(found.get(3)).or(found.get(4)) else {
            continue;
        };
        let value = html_escape::decode_html_entities(value.as_str()).trim().to_owned();
        match found[1].to_lowercase().as_str() {
            "rel" => rel = value.to_lowercase(),
            "href" => href = value,
            _ => sizes = value.to_lowercase(),
        }
    }
    let apple = rel.starts_with("apple-touch-icon");
    if href.is_empty() || !(apple || rel.split_whitespace().any(|word| word == "icon")) {
        return None;
    }
    let url = page.join(&href).ok()?;
    let side = if url.path().ends_with(".svg") || sizes == "any" {
        LOGO_SIDE
    } else {
        let largest = sizes
            .split_whitespace()
            .filter_map(|size| size.split_once('x')?.0.parse::<u32>().ok())
            .max();
        // Sans taille annoncée : les tailles habituelles.
        largest.unwrap_or(if apple {
            180
        } else {
            32
        })
    };
    Some((preference(side), url))
}

/// Adresses des icônes de la page, de la meilleure à la moins bonne.
fn declared_icons(html: &str, page: &Url) -> Vec<Url> {
    let mut icons: Vec<(u32, Url)> = LINK_TAG
        .find_iter(html)
        .filter_map(|tag| declared_icon(tag.as_str(), page))
        .collect();
    icons.sort_by_key(|(rank, _)| *rank);
    icons.into_iter().map(|(_, url)| url).collect()
}

// --- Image ---

fn render_svg(data: &[u8]) -> Option<DynamicImage> {
    let options = usvg::Options {
        // Jamais de fichier local ni d'image incluse lus depuis le SVG d'un site.
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..Default::default()
    };
    let tree = usvg::Tree::from_data(data, &options).ok()?;
    let (width, height) = (tree.size().width(), tree.size().height());
    let side = LOGO_SIDE as f32;
    let scale = side / width.max(height);
    let transform = tiny_skia::Transform::from_scale(scale, scale)
        .post_translate((side - width * scale) / 2.0, (side - height * scale) / 2.0);
    let mut pixmap = tiny_skia::Pixmap::new(LOGO_SIDE, LOGO_SIDE)?;
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    image::load_from_memory(&pixmap.encode_png().ok()?).ok()
}

/// Logo PNG de 64 px au plus ; `None` si le contenu n'est pas une image.
fn to_logo(data: &[u8]) -> Option<Vec<u8>> {
    let start = String::from_utf8_lossy(&data[..data.len().min(1024)]).to_lowercase();
    let image = if start.contains("<svg") && !start.contains("<html") {
        render_svg(data)?
    } else {
        let mut reader =
            ImageReader::new(Cursor::new(data)).with_guessed_format().ok()?;
        let mut limits = Limits::default();
        limits.max_image_width = Some(MAX_ICON_SIDE);
        limits.max_image_height = Some(MAX_ICON_SIDE);
        reader.limits(limits);
        reader.decode().ok()?
    };
    let image = image.to_rgba8();
    // Icône toute transparente : comme s'il n'y en avait pas.
    if image.pixels().all(|pixel| pixel.0[3] == 0) {
        return None;
    }
    let mut image = DynamicImage::ImageRgba8(image);
    if image.width() > LOGO_SIDE || image.height() > LOGO_SIDE {
        image = image.resize(LOGO_SIDE, LOGO_SIDE, FilterType::Lanczos3);
    }
    let mut png = Cursor::new(Vec::new());
    image.write_to(&mut png, ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

async fn find(url: &str) -> Option<Vec<u8>> {
    let address = Url::parse(url).ok()?;
    let favicon = address.join("/favicon.ico").ok()?;
    let mut candidates = Vec::new();
    match fetch(address.clone(), MAX_PAGE_BYTES, true).await {
        Some((html, page)) => {
            candidates = declared_icons(&String::from_utf8_lossy(&html), &page);
            candidates.truncate(MAX_CANDIDATES - 1);
            if page.host() == address.host() {
                candidates.push(favicon);
            } else {
                // Renvoyé ailleurs (connexion…) : d'abord l'icône du site demandé.
                candidates.insert(0, favicon);
            }
        }
        None => candidates.push(favicon),
    }
    for candidate in candidates {
        let Some((data, _)) = fetch(candidate, MAX_ICON_BYTES, false).await else {
            continue;
        };
        let logo = tokio::task::spawn_blocking(move || to_logo(&data)).await;
        if let Ok(Some(logo)) = logo {
            return Some(logo);
        }
    }
    None
}

/// Logo PNG du site, ou `None` s'il est introuvable ou trop lent.
pub async fn fetch_logo(url: &str) -> Option<Vec<u8>> {
    tokio::time::timeout(TOTAL_TIMEOUT, find(url)).await.ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_public_addresses_are_contacted() {
        for ip in [
            "127.0.0.1",
            "10.0.0.1",
            "172.17.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "255.255.255.255",
            "::1",
            "::ffff:127.0.0.1",
            "fe80::1",
            "fd00::1",
            "64:ff9b::7f00:1",
            "2002:7f00:1::",
        ] {
            assert!(!is_public(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["1.1.1.1", "93.184.216.34", "2606:4700:4700::1111"] {
            assert!(is_public(ip.parse().unwrap()), "{ip}");
        }
        // `2130706433` = 127.0.0.1, écrit autrement.
        for url in [
            "http://127.0.0.1:8000/",
            "http://2130706433/",
            "http://[::1]/",
            "file:///etc/passwd",
        ] {
            assert!(!allowed(&Url::parse(url).unwrap()), "{url}");
        }
    }

    #[tokio::test]
    async fn local_names_are_refused() {
        assert!(PublicResolver.resolve("localhost".parse().unwrap()).await.is_err());
    }

    #[test]
    fn the_smallest_sharp_icon_comes_first() {
        let page = Url::parse("https://example.com/wiki/page").unwrap();
        let html = r##"<link rel="stylesheet" href="/a.css">
            <LINK REL='shortcut icon' HREF='fav.ico'>
            <link rel="mask-icon" href="/mask.svg">
            <link rel="apple-touch-icon" href="/apple.png?a=1&amp;b=2">
            <link rel=icon sizes="96x96" href=//cdn.example.com/96.png>"##;
        let icons: Vec<String> =
            declared_icons(html, &page).iter().map(Url::to_string).collect();
        assert_eq!(
            icons,
            [
                "https://cdn.example.com/96.png",
                "https://example.com/apple.png?a=1&b=2",
                "https://example.com/wiki/fav.ico",
            ]
        );
    }

    #[test]
    fn images_become_small_png_logos() {
        let red = image::RgbaImage::from_pixel(256, 128, image::Rgba([200, 0, 0, 255]));
        for format in [ImageFormat::Png, ImageFormat::Ico] {
            let mut data = Cursor::new(Vec::new());
            DynamicImage::ImageRgba8(red.clone()).write_to(&mut data, format).unwrap();
            let logo = to_logo(data.get_ref()).unwrap();
            let logo = image::load_from_memory(&logo).unwrap();
            assert_eq!((logo.width(), logo.height()), (64, 32));
        }
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="#f00"/></svg>"##;
        let logo = image::load_from_memory(&to_logo(svg).unwrap()).unwrap().to_rgba8();
        assert_eq!(logo.get_pixel(32, 32).0, [255, 0, 0, 255]);
        assert!(to_logo(b"<!doctype html><html><svg></svg></html>").is_none());
        assert!(to_logo(b"").is_none());
    }
}
