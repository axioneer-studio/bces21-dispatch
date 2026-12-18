//! Logo d'un site : l'icône déclarée par sa page, sinon `/favicon.ico`.
//! Un logo par thème, sombre et clair : la version prévue par le site pour ce
//! thème passe d'abord, et un logo illisible (noir sur sombre, blanc sur clair)
//! n'est gardé que si le site n'a rien de mieux.
//!
//! L'adresse est saisie dans l'application : le serveur ne contacte que des
//! adresses publiques (jamais la machine ni le réseau local), redirections
//! comprises, avec une durée et une taille limitées.

use std::collections::HashMap;
use std::io::Cursor;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use futures::StreamExt;
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, ImageReader, Limits};
use regex::{Captures, Regex};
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Theme {
    Dark,
    Light,
}

impl Theme {
    fn name(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }
}

/// Logos PNG d'un site.
#[derive(Debug)]
pub struct SiteLogos {
    /// Pour les thèmes sombres, et pour tous si `light` manque.
    pub dark: Vec<u8>,
    /// Pour les thèmes clairs, s'il est différent.
    pub light: Option<Vec<u8>>,
}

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

/// Adresse web sur le port habituel (80 ou 443 : pas les autres services d'un
/// serveur) dont l'hôte, s'il est une IP, est public. Les noms de domaine sont
/// vérifiés à la résolution ([`PublicResolver`]).
fn allowed(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
        && url.port().is_none()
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
    Regex::new(
        r#"(?is)\s(rel|href|sizes|media)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'>]+))"#,
    )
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

struct Icon {
    url: Url,
    side: u32,
    /// Thème visé par `media`, s'il y en a un.
    theme: Option<Theme>,
}

fn media_theme(media: &str) -> Option<Theme> {
    if !media.contains("prefers-color-scheme") {
        None
    } else if media.contains("dark") {
        Some(Theme::Dark)
    } else {
        Some(Theme::Light)
    }
}

/// Icône déclarée par une balise `<link>`.
fn declared_icon(tag: &str, page: &Url) -> Option<Icon> {
    let (mut rel, mut href, mut sizes) = (String::new(), String::new(), String::new());
    let mut theme = None;
    for found in ATTRIBUTE.captures_iter(tag) {
        let Some(value) = found.get(2).or(found.get(3)).or(found.get(4)) else {
            continue;
        };
        let value = html_escape::decode_html_entities(value.as_str()).trim().to_owned();
        match found[1].to_lowercase().as_str() {
            "rel" => rel = value.to_lowercase(),
            "href" => href = value,
            "media" => theme = media_theme(&value.to_lowercase()),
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
    Some(Icon {
        url,
        side,
        theme,
    })
}

fn declared_icons(html: &str, page: &Url) -> Vec<Icon> {
    LINK_TAG.find_iter(html).filter_map(|tag| declared_icon(tag.as_str(), page)).collect()
}

/// Adresses des icônes, de la meilleure à la moins bonne pour ce thème.
fn ranked(icons: &[Icon], theme: Theme) -> Vec<Url> {
    let mut icons: Vec<&Icon> = icons.iter().collect();
    icons.sort_by_key(|icon| {
        let theme_rank = match icon.theme {
            Some(aimed) if aimed == theme => 0,
            None => 1,
            Some(_) => 2,
        };
        (theme_rank, preference(icon.side))
    });
    icons.into_iter().map(|icon| icon.url.clone()).collect()
}

/// Version voisine pour ce thème, par convention (`favicon.svg` →
/// `favicon-dark.svg`).
fn theme_variant(icon: &Url, theme: Theme) -> Option<Url> {
    let (name, extension) = icon.path().rsplit_once('.')?;
    if extension.contains('/') || name.ends_with("-dark") || name.ends_with("-light") {
        return None;
    }
    let path = format!("{name}-{}.{extension}", theme.name());
    let mut variant = icon.clone();
    variant.set_path(&path);
    Some(variant)
}

// --- Image ---

/// Le SVG tel qu'il s'affiche dans ce thème. Le moteur de rendu ignore les blocs
/// `@media (prefers-color-scheme: …)` et les variables CSS : les règles de ce
/// thème sont appliquées, celles de l'autre retirées, et `var(--…)` est remplacé
/// par sa valeur.
fn themed_svg(svg: &str, theme: Theme) -> String {
    static THEME_RULES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?is)@media[^{]*prefers-color-scheme\s*:\s*(dark|light)[^{]*\{((?:[^{}]*\{[^{}]*\})*)[^{}]*\}",
        )
        .unwrap()
    });
    static DEFINITION: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(--[\w-]+)\s*:\s*([^;{}<>]+)").unwrap());
    static USE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"var\(\s*(--[\w-]+)\s*(?:,\s*([^()]*))?\)").unwrap()
    });
    let svg = THEME_RULES.replace_all(svg, |found: &Captures| {
        if found[1].eq_ignore_ascii_case(theme.name()) {
            found[2].to_owned()
        } else {
            String::new()
        }
    });
    // La dernière définition l'emporte.
    let values: HashMap<&str, &str> = DEFINITION
        .captures_iter(&svg)
        .filter_map(|found| Some((found.get(1)?.as_str(), found.get(2)?.as_str().trim())))
        .collect();
    USE.replace_all(&svg, |found: &Captures| {
        let fallback = found.get(2).map_or("", |value| value.as_str().trim());
        values.get(&found[1]).copied().unwrap_or(fallback).to_owned()
    })
    .into_owned()
}

fn render_svg(data: &[u8], theme: Theme) -> Option<DynamicImage> {
    let options = usvg::Options {
        // Jamais de fichier local ni d'image incluse lus depuis le SVG d'un site.
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..Default::default()
    };
    let svg = themed_svg(std::str::from_utf8(data).ok()?, theme);
    let tree = usvg::Tree::from_str(&svg, &options).ok()?;
    let (width, height) = (tree.size().width(), tree.size().height());
    let side = LOGO_SIDE as f32;
    let scale = side / width.max(height);
    let transform = tiny_skia::Transform::from_scale(scale, scale)
        .post_translate((side - width * scale) / 2.0, (side - height * scale) / 2.0);
    let mut pixmap = tiny_skia::Pixmap::new(LOGO_SIDE, LOGO_SIDE)?;
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    image::load_from_memory(&pixmap.encode_png().ok()?).ok()
}

struct Logo {
    png: Vec<u8>,
    /// Se voit sur le fond de ce thème.
    readable: bool,
}

/// Faux pour un logo presque tout noir (thème sombre) ou tout blanc (thème clair).
fn is_readable(image: &image::RgbaImage, theme: Theme) -> bool {
    let (mut drawn, mut visible) = (0u32, 0u32);
    for pixel in image.pixels().filter(|pixel| pixel.0[3] >= 128) {
        drawn += 1;
        visible += u32::from(pixel.0[..3].iter().any(|channel| match theme {
            Theme::Dark => *channel >= 100,
            Theme::Light => *channel < 170,
        }));
    }
    visible * 33 >= drawn
}

/// Logo PNG de 64 px au plus ; `None` si le contenu n'est pas une image.
fn to_logo(data: &[u8], theme: Theme) -> Option<Logo> {
    let start = String::from_utf8_lossy(&data[..data.len().min(1024)]).to_lowercase();
    let image = if start.contains("<svg") && !start.contains("<html") {
        render_svg(data, theme)?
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
    let readable = is_readable(&image, theme);
    let mut image = DynamicImage::ImageRgba8(image);
    if image.width() > LOGO_SIDE || image.height() > LOGO_SIDE {
        image = image.resize(LOGO_SIDE, LOGO_SIDE, FilterType::Lanczos3);
    }
    let mut png = Cursor::new(Vec::new());
    image.write_to(&mut png, ImageFormat::Png).ok()?;
    Some(Logo {
        png: png.into_inner(),
        readable,
    })
}

/// Fichiers déjà téléchargés : la plupart servent aux deux thèmes.
#[derive(Default)]
struct Downloads(HashMap<Url, Option<Arc<Vec<u8>>>>);

impl Downloads {
    async fn logo(&mut self, icon: Url, theme: Theme) -> Option<Logo> {
        let data = match self.0.get(&icon) {
            Some(known) => known.clone(),
            None => {
                let data = fetch(icon.clone(), MAX_ICON_BYTES, false)
                    .await
                    .map(|(data, _)| Arc::new(data));
                self.0.insert(icon, data.clone());
                data
            }
        }?;
        tokio::task::spawn_blocking(move || to_logo(&data, theme)).await.ok()?
    }

    /// Met dans `found` le premier logo lisible dans ce thème. Le premier logo
    /// illisible y reste s'il n'y a pas mieux, ou si le temps manque.
    async fn find(&mut self, icons: Vec<Url>, theme: Theme, found: &mut Option<Vec<u8>>) {
        for icon in icons {
            let variant = theme_variant(&icon, theme);
            let Some(logo) = self.logo(icon, theme).await else {
                continue;
            };
            if logo.readable {
                *found = Some(logo.png);
                return;
            }
            found.get_or_insert(logo.png);
            if let Some(variant) = variant
                && let Some(logo) = self.logo(variant, theme).await
                && logo.readable
            {
                *found = Some(logo.png);
                return;
            }
        }
    }
}

async fn find(url: &str, dark: &mut Option<Vec<u8>>, light: &mut Option<Vec<u8>>) {
    let Ok(address) = Url::parse(url) else {
        return;
    };
    let Ok(favicon) = address.join("/favicon.ico") else {
        return;
    };
    let page = fetch(address.clone(), MAX_PAGE_BYTES, true).await;
    let (icons, redirected) = match &page {
        Some((html, page)) => (
            declared_icons(&String::from_utf8_lossy(html), page),
            page.host() != address.host(),
        ),
        None => (Vec::new(), false),
    };
    let mut downloads = Downloads::default();
    for (theme, found) in [(Theme::Dark, dark), (Theme::Light, light)] {
        let mut candidates = ranked(&icons, theme);
        candidates.truncate(MAX_CANDIDATES - 1);
        // Renvoyé ailleurs (connexion…) : d'abord l'icône du site demandé.
        let place = if redirected {
            0
        } else {
            candidates.len()
        };
        candidates.insert(place, favicon.clone());
        downloads.find(candidates, theme, found).await;
    }
}

/// Logos PNG du site, ou `None` s'ils sont introuvables ou trop lents.
pub async fn fetch_logos(url: &str) -> Option<SiteLogos> {
    let (mut dark, mut light) = (None, None);
    // Temps écoulé : on garde ce qui a déjà été trouvé.
    let _ = tokio::time::timeout(TOTAL_TIMEOUT, find(url, &mut dark, &mut light)).await;
    let dark = dark.or_else(|| light.clone())?;
    let light = light.filter(|light| *light != dark);
    Some(SiteLogos {
        dark,
        light,
    })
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
            "http://1.1.1.1:5432/",
            "https://example.com:8000/",
            "file:///etc/passwd",
        ] {
            assert!(!allowed(&Url::parse(url).unwrap()), "{url}");
        }
        for url in ["https://example.com/", "https://example.com:443/", "http://1.1.1.1/"]
        {
            assert!(allowed(&Url::parse(url).unwrap()), "{url}");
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
        let icons: Vec<String> = ranked(&declared_icons(html, &page), Theme::Dark)
            .iter()
            .map(Url::to_string)
            .collect();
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
            let logo = to_logo(data.get_ref(), Theme::Dark).unwrap().png;
            let logo = image::load_from_memory(&logo).unwrap();
            assert_eq!((logo.width(), logo.height()), (64, 32));
        }
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="#f00"/></svg>"##;
        let logo = image::load_from_memory(&to_logo(svg, Theme::Dark).unwrap().png)
            .unwrap()
            .to_rgba8();
        assert_eq!(logo.get_pixel(32, 32).0, [255, 0, 0, 255]);
        assert!(
            to_logo(b"<!doctype html><html><svg></svg></html>", Theme::Dark).is_none()
        );
        assert!(to_logo(b"", Theme::Dark).is_none());
    }

    #[test]
    fn each_theme_gets_its_own_icons() {
        let page = Url::parse("https://example.com/").unwrap();
        let html = r#"<link rel="icon" media="(prefers-color-scheme: light)" href="/noir.svg">
            <link rel="icon" sizes="64x64" href="/normal.png">
            <link rel="icon" media="(prefers-color-scheme: dark)" href="/blanc.png">"#;
        let icons = declared_icons(html, &page);
        let paths = |theme| -> Vec<String> {
            ranked(&icons, theme).iter().map(|url| url.path().to_owned()).collect()
        };
        assert_eq!(paths(Theme::Dark), ["/blanc.png", "/normal.png", "/noir.svg"]);
        assert_eq!(paths(Theme::Light), ["/noir.svg", "/normal.png", "/blanc.png"]);

        let variant = |url: &str| theme_variant(&Url::parse(url).unwrap(), Theme::Dark);
        assert_eq!(
            variant("https://a.fr/i/favicon.svg?v=1").unwrap().as_str(),
            "https://a.fr/i/favicon-dark.svg?v=1"
        );
        assert!(variant("https://a.fr/i/favicon-dark.svg").is_none());
        assert!(variant("https://a.fr/v1.2/icon").is_none());
    }

    #[test]
    fn unreadable_logos_are_spotted_in_each_theme() {
        let readable = |style: &str| {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><style>{style}</style><path d="M0 0h10v10H0z"/></svg>"#
            );
            [Theme::Dark, Theme::Light]
                .map(|theme| to_logo(svg.as_bytes(), theme).unwrap().readable)
        };
        assert_eq!(readable("path{fill:#111}"), [false, true]);
        assert_eq!(readable("path{fill:#fff}"), [true, false]);
        assert_eq!(readable("path{fill:#e50914}"), [true, true]);
        // Le SVG change de couleur selon le thème.
        let dark = "@media (prefers-color-scheme: dark) { path { fill: #fff } }";
        assert_eq!(readable(&format!("path{{fill:#111}} {dark}")), [true, true]);
        let light = "@media (prefers-color-scheme:light){path{fill:#111}}";
        assert_eq!(readable(&format!("path{{fill:#fff}} {light}")), [true, true]);
        // Couleurs en variables CSS.
        let variables = ":root{--ink:#111} @media (prefers-color-scheme: dark) { :root { --ink: #fff; } } path{fill:var(--ink)}";
        assert_eq!(readable(variables), [true, true]);
        assert_eq!(readable("path{fill:var(--rien, #fff)}"), [true, false]);
    }
}
