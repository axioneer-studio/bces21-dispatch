//! PDF du rapport d'autopsie, composé par Typst utilisé comme bibliothèque.
//!
//! Tout est embarqué dans le binaire : le modèle `assets/autopsy/report.typ`,
//! les polices (Carlito pour le texte, Kristi pour la signature), le logo, le
//! tampon et les schémas du corps. Aucun accès disque ni réseau, aucun paquet
//! Typst : le modèle ne voit que des fichiers virtuels, dont `data.json`,
//! seul porteur du contenu saisi (jamais inséré dans le source Typst).

use std::sync::LazyLock;

use chrono::NaiveDate;
use serde::Serialize;
use typst::diag::{FileError, FileResult, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;

use crate::errors::{AppError, AppResult};
use crate::models::autopsy::{
    AutopsyBlood, AutopsyExternal, AutopsyReportData, AutopsySystems, parse_date,
    parse_datetime,
};

const TEMPLATE: &str = include_str!("../../../assets/autopsy/report.typ");
const LOGO: &[u8] = include_bytes!("../../../assets/autopsy/logo.png");
const STAMP: &[u8] = include_bytes!("../../../assets/autopsy/stamp.png");
const BODY_MALE: &[u8] = include_bytes!("../../../assets/autopsy/body-male.png");
const BODY_FEMALE: &[u8] = include_bytes!("../../../assets/autopsy/body-female.png");
const FONTS: [&[u8]; 5] = [
    include_bytes!("../../../assets/autopsy/fonts/Carlito-Regular.ttf"),
    include_bytes!("../../../assets/autopsy/fonts/Carlito-Bold.ttf"),
    include_bytes!("../../../assets/autopsy/fonts/Carlito-Italic.ttf"),
    include_bytes!("../../../assets/autopsy/fonts/Carlito-BoldItalic.ttf"),
    include_bytes!("../../../assets/autopsy/fonts/Kristi-Regular.ttf"),
];

/// Capture de la carte jointe au rapport.
pub struct MapImage {
    pub data: Vec<u8>,
    /// Extension du fichier virtuel (`png`, `jpg`, `webp`).
    pub extension: &'static str,
}

// --- Mise en forme des données ----------------------------------------------

/// `2026-08-30` → `30/08/2026` ; texte illisible : tel quel.
pub fn format_date(text: &str) -> String {
    match parse_date(text) {
        Some(day) => day.format("%d/%m/%Y").to_string(),
        None => text.trim().to_owned(),
    }
}

/// `2026-08-30T15:00` → `30/08/2026 à 15h00` ; texte illisible : tel quel.
pub fn format_datetime(text: &str) -> String {
    match parse_datetime(text) {
        Some(moment) => moment.format("%d/%m/%Y à %Hh%M").to_string(),
        None => text.trim().to_owned(),
    }
}

/// Nom du PDF : `BCES Rapport d'autopsie Wilson Aaron 30_08_2026.pdf` (date
/// du rapport, sinon `today`). `/`, `\` et caractères de contrôle retirés.
pub fn file_name(data: &AutopsyReportData, today: NaiveDate) -> String {
    let day = parse_date(&data.report_date).unwrap_or(today);
    let patient: String = data
        .patient_name
        .chars()
        .filter(|c| !c.is_control() && *c != '/' && *c != '\\')
        .collect();
    let patient = patient.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut name = String::from("BCES Rapport d'autopsie ");
    if !patient.is_empty() {
        name.push_str(&patient);
        name.push(' ');
    }
    name.push_str(&day.format("%d_%m_%Y").to_string());
    name.push_str(".pdf");
    name
}

/// Données lues par le modèle (`data.json`), déjà mises en forme.
#[derive(Serialize)]
struct Printed<'a> {
    report_date: String,
    examiner_name: &'a str,
    /// `Nom (CID)`.
    patient: String,
    autopsy_at: String,
    /// Une ligne `Nom - Rôle` par membre.
    staff: Vec<String>,
    /// `Balise 1087 le 27/08/2026 à 17h20.` ; vide sans balise ni date.
    beacon_line: String,
    /// Nom du fichier virtuel de la carte.
    map: Option<String>,
    intervention_report: &'a str,
    wounds: Vec<PrintedWound<'a>>,
    external: &'a AutopsyExternal,
    blood: &'a AutopsyBlood,
    systems: &'a AutopsySystems,
    post_autopsy: &'a str,
    death_cause: &'a str,
    /// Phrases du bilan (vides si non renseignées).
    manner: &'static str,
    medical_error: &'static str,
    events_history: &'a str,
    death_at: String,
    signature: &'a str,
}

#[derive(Serialize)]
struct PrintedWound<'a> {
    points: Vec<PrintedPoint>,
    description: &'a str,
}

#[derive(Serialize)]
struct PrintedPoint {
    x: f64,
    y: f64,
}

fn clamp_unit(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.5
    }
}

fn joined(parts: &[&str], separator: &str) -> String {
    parts
        .iter()
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(separator)
}

fn beacon_line(beacon: &str, at: &str) -> String {
    let beacon = beacon.trim();
    let at = format_datetime(at);
    match (beacon.is_empty(), at.is_empty()) {
        (true, true) => String::new(),
        (false, true) => format!("Balise {beacon}."),
        (true, false) => format!("Balise le {at}."),
        (false, false) => format!("Balise {beacon} le {at}."),
    }
}

fn printed<'a>(data: &'a AutopsyReportData, map: Option<String>) -> Printed<'a> {
    let patient = match (data.patient_name.trim(), data.patient_cid.trim()) {
        (name, "") => name.to_owned(),
        ("", cid) => format!("({cid})"),
        (name, cid) => format!("{name} ({cid})"),
    };
    Printed {
        report_date: format_date(&data.report_date),
        examiner_name: &data.examiner_name,
        patient,
        autopsy_at: format_datetime(&data.autopsy_at),
        staff: data
            .staff
            .iter()
            .map(|member| joined(&[&member.name, &member.role], " - "))
            .filter(|line| !line.is_empty())
            .collect(),
        beacon_line: beacon_line(&data.beacon, &data.beacon_at),
        map,
        intervention_report: &data.intervention_report,
        wounds: data
            .wounds
            .iter()
            .map(|wound| PrintedWound {
                points: wound
                    .points
                    .iter()
                    .map(|point| PrintedPoint {
                        x: clamp_unit(point.x),
                        y: clamp_unit(point.y),
                    })
                    .collect(),
                description: &wound.description,
            })
            .collect(),
        external: &data.external,
        blood: &data.blood,
        systems: &data.systems,
        post_autopsy: &data.post_autopsy,
        death_cause: &data.death_cause,
        manner: match data.manner.as_str() {
            "accidental" => "Les raisons du décès semblent accidentelles.",
            "criminal" => "Les raisons du décès semblent criminelles.",
            _ => "",
        },
        medical_error: match data.medical_error.as_str() {
            "excluded" => "L’autopsie écarte l’hypothèse d’une erreur médicale.",
            "revealed" => "L’autopsie révèle l’hypothèse d’une erreur médicale.",
            _ => "",
        },
        events_history: &data.events_history,
        death_at: format_datetime(&data.death_at),
        signature: &data.signature,
    }
}

// --- Monde Typst -------------------------------------------------------------

/// Bibliothèque standard et polices, préparées une fois pour toutes.
struct Resources {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
}

static RESOURCES: LazyLock<Resources> = LazyLock::new(|| {
    let fonts: Vec<Font> =
        FONTS.iter().flat_map(|data| Font::iter(Bytes::new(*data))).collect();
    Resources {
        library: LazyHash::new(Library::default()),
        book: LazyHash::new(FontBook::from_fonts(&fonts)),
        fonts,
    }
});

fn file_id(path: &str) -> FileId {
    let vpath = VirtualPath::new(path).expect("chemin virtuel valide");
    RootedPath::new(VirtualRoot::Project, vpath).intern()
}

/// Un rapport à compiler : le modèle et ses fichiers virtuels.
struct ReportWorld {
    resources: &'static Resources,
    main: Source,
    data: Bytes,
    body: Bytes,
    map: Option<(String, Bytes)>,
}

impl ReportWorld {
    fn new(data: Vec<u8>, female: bool, map: Option<(String, Vec<u8>)>) -> Self {
        Self {
            resources: &RESOURCES,
            main: Source::new(file_id("report.typ"), TEMPLATE.to_owned()),
            data: Bytes::new(data),
            body: Bytes::new(if female {
                BODY_FEMALE
            } else {
                BODY_MALE
            }),
            map: map.map(|(name, bytes)| (name, Bytes::new(bytes))),
        }
    }
}

impl World for ReportWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.resources.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.resources.book
    }

    fn main(&self) -> FileId {
        self.main.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main.id() {
            Ok(self.main.clone())
        } else {
            Err(FileError::NotSource)
        }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        let not_found = || FileError::NotFound(id.vpath().get_without_slash().into());
        if !matches!(id.root(), VirtualRoot::Project) {
            return Err(not_found());
        }
        let bytes = match id.vpath().get_without_slash() {
            "report.typ" => Bytes::new(TEMPLATE.as_bytes()),
            "data.json" => self.data.clone(),
            "logo.png" => Bytes::new(LOGO),
            "stamp.png" => Bytes::new(STAMP),
            "body.png" => self.body.clone(),
            name => match &self.map {
                Some((map_name, bytes)) if map_name == name => bytes.clone(),
                _ => return Err(not_found()),
            },
        };
        Ok(bytes)
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.resources.fonts.get(index).cloned()
    }

    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        None
    }
}

fn describe(diagnostics: &[SourceDiagnostic]) -> String {
    diagnostics
        .iter()
        .map(|diagnostic| diagnostic.message.to_string())
        .collect::<Vec<_>>()
        .join(" ; ")
}

/// Compile le rapport (appel bloquant : quelques centaines de millisecondes).
pub fn render_blocking(
    data: &AutopsyReportData,
    map: Option<MapImage>,
) -> anyhow::Result<Vec<u8>> {
    let map = map.map(|image| (format!("map.{}", image.extension), image.data));
    let printed = printed(data, map.as_ref().map(|(name, _)| name.clone()));
    let json = serde_json::to_vec(&printed)?;
    let world = ReportWorld::new(json, data.body == "female", map);
    let warned = typst::compile::<PagedDocument>(&world);
    if !warned.warnings.is_empty() {
        tracing::debug!(warnings = %describe(&warned.warnings), "rapport d'autopsie : avertissements Typst");
    }
    let result = warned
        .output
        .map_err(|errors| anyhow::anyhow!("compilation Typst : {}", describe(&errors)))
        .and_then(|document| {
            typst_pdf::pdf(&document, &typst_pdf::PdfOptions::default()).map_err(
                |errors| anyhow::anyhow!("export PDF Typst : {}", describe(&errors)),
            )
        });
    // Typst garde ses calculs en cache : on n'en conserve que les plus récents.
    typst::comemo::evict(10);
    result
}

/// Compile le rapport hors des fils de l'exécuteur ; une erreur est
/// journalisée et devient une 500.
pub async fn render(
    data: AutopsyReportData,
    map: Option<MapImage>,
) -> AppResult<Vec<u8>> {
    tokio::task::spawn_blocking(move || render_blocking(&data, map))
        .await
        .map_err(AppError::internal)?
        .map_err(|error| {
            tracing::error!(%error, "rapport d'autopsie : PDF non généré");
            AppError::internal(error)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::autopsy::{
        AutopsyPoint, AutopsyStaffMember, AutopsyWound, DEFAULT_POST_AUTOPSY,
    };

    pub fn sample() -> AutopsyReportData {
        AutopsyReportData {
            report_date: "2026-08-30".into(),
            examiner_name: "Dr. Mike SHEPARD".into(),
            patient_name: "Wilson Aaron".into(),
            patient_cid: "829-10462".into(),
            autopsy_at: "2026-08-30T15:00".into(),
            staff: vec![
                AutopsyStaffMember {
                    name: "Dr. Warren Snow Gagné".into(),
                    role: "Médecin sur intervention".into(),
                },
                AutopsyStaffMember {
                    name: "Dr. Mike SHEPARD".into(),
                    role: "Autopsie".into(),
                },
            ],
            beacon: "1087".into(),
            beacon_at: "2026-08-27T17:20".into(),
            intervention_report: "Appel reçu pour un homme au sol.\nArrivée sur place à 17h25 : \
                patient en arrêt cardio-respiratoire, réanimation sans succès.\n\n\
                Caractères #spéciaux $ * _ ` [crochets] @ref <balise> // // \\ « guillemets »."
                .into(),
            body: "male".into(),
            wounds: vec![
                AutopsyWound {
                    points: vec![
                        AutopsyPoint { x: 0.25, y: 0.2 },
                        AutopsyPoint { x: 0.75, y: 0.2 },
                    ],
                    description: "Blessure par balle non traversante".into(),
                },
                AutopsyWound {
                    points: vec![AutopsyPoint { x: 0.74, y: 0.55 }],
                    description: "Hématome dorsal".into(),
                },
                AutopsyWound {
                    points: vec![AutopsyPoint { x: 0.0, y: 1.0 }],
                    description: String::new(),
                },
            ],
            external: AutopsyExternal {
                eyes: "pétéchies conjonctivales".into(),
                nose_ears: "RAS".into(),
                neck_mobility: "normale".into(),
                struggle_marks: "aucune".into(),
                under_nails: "aucune".into(),
                skin: "lividités cadavériques fixées".into(),
            },
            blood: AutopsyBlood {
                group: "O+".into(),
                toxicology: "négative".into(),
                medication: "aucun".into(),
                alcohol: "0,2 g/L".into(),
            },
            systems: AutopsySystems {
                brain: "RAS".into(),
                respiratory: "Présence de sang dans la trachée.".into(),
                cardiovascular: "Projectile logé dans le ventricule gauche.".into(),
                digestive: "RAS".into(),
            },
            post_autopsy: DEFAULT_POST_AUTOPSY.into(),
            death_cause: "Hémorragie massive consécutive à une blessure par balle.".into(),
            manner: "criminal".into(),
            medical_error: "excluded".into(),
            events_history: "Le patient a été touché par un tir à courte distance.".into(),
            death_at: "2026-08-27T17:38".into(),
            signature: "Dr. Mike Shepard".into(),
        }
    }

    #[test]
    fn dates_are_formatted_in_french() {
        assert_eq!(format_date("2026-08-30"), "30/08/2026");
        assert_eq!(format_datetime("2026-08-27T17:38"), "27/08/2026 à 17h38");
        assert_eq!(format_datetime("2026-08-27T07:05:00"), "27/08/2026 à 07h05");
        assert_eq!(format_datetime(""), "");
        assert_eq!(format_date(" n'importe "), "n'importe");
    }

    #[test]
    fn file_name_uses_patient_and_report_date() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 11).unwrap();
        let mut data = sample();
        assert_eq!(
            file_name(&data, today),
            "BCES Rapport d'autopsie Wilson Aaron 30_08_2026.pdf"
        );
        data.patient_name = " Doe/John \\ \t X ".into();
        data.report_date = String::new();
        assert_eq!(
            file_name(&data, today),
            "BCES Rapport d'autopsie DoeJohn X 11_12_2026.pdf"
        );
        data.patient_name = String::new();
        assert_eq!(file_name(&data, today), "BCES Rapport d'autopsie 11_12_2026.pdf");
    }

    #[test]
    fn printed_lines() {
        let data = sample();
        let printed = printed(&data, None);
        assert_eq!(printed.patient, "Wilson Aaron (829-10462)");
        assert_eq!(printed.autopsy_at, "30/08/2026 à 15h00");
        assert_eq!(printed.staff[0], "Dr. Warren Snow Gagné - Médecin sur intervention");
        assert_eq!(printed.beacon_line, "Balise 1087 le 27/08/2026 à 17h20.");
        assert_eq!(printed.manner, "Les raisons du décès semblent criminelles.");
        assert_eq!(beacon_line("", ""), "");
        assert_eq!(beacon_line("12", ""), "Balise 12.");
    }

    #[test]
    fn full_and_empty_reports_compile_to_pdf() {
        let out = std::env::var_os("AUTOPSY_PDF_DIR");
        // Petite image PNG valide pour la carte.
        let mut map = Vec::new();
        image::DynamicImage::new_rgb8(64, 32)
            .write_to(&mut std::io::Cursor::new(&mut map), image::ImageFormat::Png)
            .unwrap();
        let full = render_blocking(
            &sample(),
            Some(MapImage {
                data: map,
                extension: "png",
            }),
        )
        .unwrap();
        assert!(full.starts_with(b"%PDF"));
        let mut female = AutopsyReportData {
            body: "female".into(),
            ..AutopsyReportData::default()
        };
        let empty = render_blocking(&AutopsyReportData::default(), None).unwrap();
        assert!(empty.starts_with(b"%PDF"));
        female.wounds.push(AutopsyWound {
            points: vec![AutopsyPoint {
                x: f64::NAN,
                y: 2.0,
            }],
            description: "x".into(),
        });
        assert!(render_blocking(&female, None).unwrap().starts_with(b"%PDF"));
        if let Some(dir) = out {
            let dir = std::path::PathBuf::from(dir);
            std::fs::write(dir.join("autopsy-full.pdf"), &full).unwrap();
            std::fs::write(dir.join("autopsy-empty.pdf"), &empty).unwrap();
        }
    }
}
