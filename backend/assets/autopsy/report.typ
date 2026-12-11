// Rapport d'autopsie BCES (A4), d'après le modèle Google Doc d'origine.
//
// Compilé par le serveur (`services::autopsy::pdf`) avec des fichiers
// virtuels : `data.json` (données déjà mises en forme : dates en
// « JJ/MM/AAAA », phrases du bilan…), `logo.png`, `stamp.png`, `body.png`
// (schéma du corps) et la capture de la carte (`data.map`, facultative).
// Le contenu saisi n'est jamais écrit dans ce fichier : il est lu depuis le
// JSON et affiché comme du texte.

#let data = json("data.json")

#let green = rgb("#46996D")
#let wound-red = rgb("#D32F2F")

#set document(title: "Rapport d’autopsie", author: "BCES")
#set text(font: "Carlito", size: 11pt, lang: "fr", region: "FR")
#set par(justify: false, leading: 0.6em, spacing: 0.9em)
#set page(
  paper: "a4",
  margin: (top: 3.4cm, bottom: 2cm, x: 2cm),
  header: grid(
    columns: (auto, 1fr),
    column-gutter: 10pt,
    align: (left + horizon, right + horizon),
    image("logo.png", width: 1.9cm),
    [
      #text(weight: "bold", size: 12pt)[BCES - Blaine County Emergency Services] \
      #text(fill: green, weight: "bold", size: 12pt)[Autopsie]
    ],
  ),
  header-ascent: 18%,
  footer: context align(center, text(size: 9pt, fill: luma(110))[
    #counter(page).display("1 / 1", both: true)
  ]),
)

// Texte saisi : vide, un tiret cadratin.
#let value(s) = if s.trim() == "" { [—] } else { s }

// « Libellé : valeur » sur une ligne (la valeur peut faire plusieurs lignes).
#let field(label, s) = block(spacing: 0.7em)[
  #strong(label) #value(s)
]

// Titres collés au bloc suivant (jamais seuls en bas de page).
#let section(title) = block(above: 1.6em, below: 0.9em, sticky: true)[
  #text(fill: green, weight: "bold", size: 15pt, title)
]

#let subsection(title) = block(above: 1.2em, below: 0.6em, sticky: true)[
  #text(weight: "bold", size: 12pt, title)
]

// Texte long : rien s'il est vide.
#let long(s) = if s.trim() != "" { block(spacing: 0.9em, s) }

// --- En-tête du rapport ------------------------------------------------------

#field("Date :", data.report_date)

#v(0.4em)
#table(
  columns: (3.4cm, 1fr),
  stroke: none,
  inset: (x: 0pt, y: 4pt),
  strong[Émetteur :], value(data.examiner_name),
  strong[Destinataire :], [Forces de l’Ordre & Bureau des Juges],
  strong[Service :], [BCES],
  strong[Objet :], [Rapport d’autopsie],
)
#v(0.6em)

#field("Nom du patient décédé :", data.patient)
#field("Date et heure :", data.autopsy_at)
#block(spacing: 0.7em)[
  #strong[Personnel intervenant :]
  #if data.staff.len() == 0 [ —]
]
#for member in data.staff {
  block(spacing: 0.45em, inset: (left: 1em), member)
}

// --- Intervention ------------------------------------------------------------

#section[Rapport d’intervention]

#if data.beacon_line != "" {
  block(spacing: 0.9em, data.beacon_line)
}

#if data.map != none {
  block(spacing: 1em, align(center, box(
    stroke: 0.6pt + luma(150),
    inset: 3pt,
    // Largeur de 13 cm, hauteur limitée à 10 cm (capture en hauteur).
    context {
      let wide = image(data.map, width: 13cm)
      if measure(wide).height > 10cm { image(data.map, height: 10cm) } else { wide }
    },
  )))
}

#long(data.intervention_report)

// --- Autopsie ----------------------------------------------------------------

#section[Rapport d’autopsie]

// Schéma du corps (face à gauche, dos à droite) et blessures numérotées à leur
// position relative dans l'image.
#let body-width = 11cm
#let body-height = body-width * 800 / 818
#let dot = 1.25mm
#align(center, box(width: body-width, height: body-height, {
  image("body.png", width: body-width, height: body-height)
  for (index, wound) in data.wounds.enumerate() {
    let x = wound.x * body-width
    let y = wound.y * body-height
    place(top + left, dx: x - dot, dy: y - dot, circle(radius: dot, fill: wound-red, stroke: none))
    place(top + left, dx: x + dot + 1pt, dy: y - 2.2 * dot - 1pt,
      text(fill: wound-red, weight: "bold", size: 10pt, str(index + 1)))
  }
}))

#if data.wounds.len() > 0 {
  v(0.4em)
  for (index, wound) in data.wounds.enumerate() {
    block(spacing: 0.55em)[
      #text(fill: wound-red, weight: "bold")[Blessure #(index + 1)]#if wound.description != "" [ — #wound.description]
    ]
  }
}

#subsection[Examen externe]
#field("Au niveau des yeux :", data.external.eyes)
#field("Au niveau narines et oreilles :", data.external.nose_ears)
#field("Mobilité du cou :", data.external.neck_mobility)
#field("Traces de lutte :", data.external.struggle_marks)
#field("Traces sous les ongles :", data.external.under_nails)
#field("Après analyse de la peau,", data.external.skin)

#subsection[Prélèvement sanguin :]
#block(inset: (left: 1em))[
  #field("Groupe sanguin :", data.blood.group)
  #field("Toxicologie :", data.blood.toxicology)
  #field("Médicaments :", data.blood.medication)
  #field("Alcoolémie :", data.blood.alcohol)
]

#v(0.4em)
#field("Contrôle système cérébral (incision et trépanation) :", data.systems.brain)
#field("Contrôle système respiratoire (incision au niveau poumons et trachée) :", data.systems.respiratory)
#field("Contrôle système cardio-vasculaire (incision au niveau du cœur) :", data.systems.cardiovascular)
#field("Contrôle système digestif (incision le long du thorax) :", data.systems.digestive)
#field("Actes post-autopsie (thanatopraxie) :", data.post_autopsy)

// --- Bilan -------------------------------------------------------------------

#section[Bilan autopsie]

#field("Cause du décès :", data.death_cause)
#if data.manner != "" { block(spacing: 0.7em, data.manner) }
#if data.medical_error != "" { block(spacing: 0.7em, data.medical_error) }

#block(spacing: 0.7em, strong[Historique probable des évènements :])
#block(spacing: 0.9em, value(data.events_history))

#if data.death_at != "" {
  block(above: 1.2em, below: 0.9em)[Le patient est déclaré décédé, le #data.death_at.]
}

// Signature manuscrite et tampon, en bas à droite.
#v(1fr, weak: true)
#align(right, block(breakable: false, above: 1.5em, stack(
  dir: ltr,
  spacing: 14pt,
  align(horizon, box(height: 2.8cm, align(horizon, text(font: "Kristi", size: 28pt, data.signature)))),
  image("stamp.png", width: 2.8cm),
)))
