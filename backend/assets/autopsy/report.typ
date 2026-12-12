// Rapport d'autopsie BCES (A4), d'après le modèle Google Doc d'origine.
//
// Compilé par le serveur (`services::autopsy::pdf`) avec des fichiers
// virtuels : `data.json` (données déjà mises en forme : dates en
// « JJ/MM/AAAA », phrases du bilan…), `logo.png`, `stamp.png`, `body.png`
// (schéma du corps) et la capture de la carte (`data.map`, facultative).
// Le contenu saisi n'est jamais écrit dans ce fichier : il est lu depuis le
// JSON et affiché comme du texte.

#let data = json("data.json")

// --- Charte ----------------------------------------------------------------

#let green = rgb("#2F7D55")
#let green-soft = rgb("#EAF4EE")
#let ink = rgb("#1F2933")
#let muted = rgb("#6B7785")
#let rule = rgb("#D5DBE1")
#let panel = rgb("#F5F7F9")
#let wound-red = rgb("#D32F2F")

#set document(title: "Rapport d’autopsie", author: "BCES")
#set text(font: "Carlito", size: 10.5pt, fill: ink, lang: "fr", region: "FR")
#set par(justify: false, leading: 0.62em, spacing: 0.9em)
#set page(
  paper: "a4",
  margin: (top: 3.3cm, bottom: 2.1cm, x: 1.9cm),
  header: {
    grid(
      columns: (auto, 1fr, auto),
      column-gutter: 10pt,
      align: (left + horizon, left + horizon, right + horizon),
      image("logo.png", width: 1.55cm),
      [
        #text(weight: "bold", size: 11.5pt)[Blaine County Emergency Services] \
        #text(fill: muted, size: 9pt)[Service médico-légal · Morgue]
      ],
      box(
        fill: green,
        radius: 3pt,
        inset: (x: 9pt, y: 5pt),
        text(fill: white, weight: "bold", size: 9.5pt, tracking: 0.06em)[RAPPORT D’AUTOPSIE],
      ),
    )
    v(-2pt)
    line(length: 100%, stroke: 1.2pt + green)
  },
  header-ascent: 22%,
  footer: context {
    line(length: 100%, stroke: 0.5pt + rule)
    v(-4pt)
    grid(
      columns: (1fr, auto),
      text(size: 8pt, fill: muted)[
        BCES · Rapport d’autopsie#if data.patient != "" [ · #data.patient] · Document médico-légal confidentiel
      ],
      text(size: 8pt, fill: muted, weight: "bold", counter(page).display("1 / 1", both: true)),
    )
  },
)

// --- Briques ---------------------------------------------------------------

// Texte saisi : vide, un tiret cadratin.
#let value(s) = if s.trim() == "" { text(fill: muted)[—] } else { s }

// Titre de partie numéroté, collé au bloc suivant (jamais seul en bas de page).
#let section-counter = counter("section")
#let section(title) = block(above: 1.7em, below: 0.9em, sticky: true, {
  section-counter.step()
  grid(
    columns: (auto, 1fr),
    column-gutter: 8pt,
    align: horizon,
    box(
      fill: green,
      radius: 2pt,
      inset: (x: 5pt, y: 3pt),
      text(fill: white, weight: "bold", size: 9pt, context section-counter.display()),
    ),
    text(fill: green, weight: "bold", size: 13.5pt, title),
  )
  v(-5pt)
  line(length: 100%, stroke: 0.6pt + rule)
})

#let subsection(title) = block(above: 1.3em, below: 0.55em, sticky: true)[
  #text(weight: "bold", size: 11pt, fill: ink, title)
]

// Tableau « libellé | valeur », lignes séparées d'un trait fin.
#let fields(..rows, label-width: 5.2cm) = table(
  columns: (label-width, 1fr),
  stroke: (x, y) => (bottom: 0.4pt + rule),
  inset: (x: 0pt, y: 6pt),
  align: (left + top, left + top),
  ..rows.pos().map(((label, s)) => (text(fill: muted, weight: "bold", size: 9.5pt, label), value(s))).flatten(),
)

// Encadré gris clair (bloc d'identité, carte…).
#let card(body, fill: panel) = block(
  width: 100%,
  fill: fill,
  radius: 4pt,
  inset: (x: 12pt, y: 10pt),
  body,
)

// Texte long : rien s'il est vide.
#let long(s) = if s.trim() != "" { block(spacing: 0.9em, s) }

// --- Identification ----------------------------------------------------------

#card({
  grid(
    columns: (1fr, 1fr),
    column-gutter: 18pt,
    [
      #text(fill: muted, weight: "bold", size: 8pt, tracking: 0.08em)[DÉFUNT]
      #v(-2pt)
      #text(weight: "bold", size: 14pt, value(data.patient))
      #v(2pt)
      #text(fill: muted, size: 9pt)[Autopsie : ] #value(data.autopsy_at)
    ],
    [
      #set text(size: 9.5pt)
      #table(
        columns: (2.6cm, 1fr),
        stroke: none,
        inset: (x: 0pt, y: 2.5pt),
        text(fill: muted)[Date], value(data.report_date),
        text(fill: muted)[Émetteur], value(data.examiner_name),
        text(fill: muted)[Destinataire], [Forces de l’Ordre & Bureau des Juges],
        text(fill: muted)[Service], [BCES],
        text(fill: muted)[Objet], [Rapport d’autopsie],
      )
    ],
  )
})

#v(0.5em)
#text(fill: muted, weight: "bold", size: 9.5pt)[Personnel intervenant]
#v(-0.3em)
#if data.staff.len() == 0 {
  text(fill: muted)[—]
} else {
  grid(
    columns: (1fr, 1fr),
    column-gutter: 10pt,
    row-gutter: 5pt,
    ..data.staff.map(member => box(
      width: 100%,
      stroke: 0.5pt + rule,
      radius: 3pt,
      inset: (x: 8pt, y: 5pt),
      member,
    )),
  )
}

// --- Intervention ------------------------------------------------------------

#section[Rapport d’intervention]

#if data.beacon_line != "" {
  block(spacing: 0.9em, box(
    fill: green-soft,
    radius: 3pt,
    inset: (x: 8pt, y: 4pt),
    text(fill: green, weight: "bold", size: 9.5pt, data.beacon_line),
  ))
}

#if data.map != none {
  block(spacing: 1em, align(center, box(
    stroke: 0.6pt + rule,
    radius: 3pt,
    inset: 4pt,
    clip: true,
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

// Schéma du corps (face à gauche, dos à droite) et blessures numérotées à la
// position relative de chacun de leurs points dans l'image.
#let body-width = 10.5cm
#let body-height = body-width * 800 / 818
#let dot = 1.25mm
#align(center, block(
  stroke: 0.5pt + rule,
  radius: 4pt,
  inset: (x: 10pt, top: 8pt, bottom: 6pt),
  breakable: false,
  {
    box(width: body-width, height: body-height, {
      image("body.png", width: body-width, height: body-height)
      // Blessures à plusieurs points, sous les pastilles : chaque point relié par
      // un trait au point central (milieu de ses points).
      for wound in data.wounds {
        let count = wound.points.len()
        if count > 1 {
          let hx = wound.points.map(p => p.x).sum() / count * body-width
          let hy = wound.points.map(p => p.y).sum() / count * body-height
          for point in wound.points {
            place(top + left, line(
              start: (point.x * body-width, point.y * body-height),
              end: (hx, hy),
              stroke: (paint: wound-red, thickness: 0.8pt, cap: "round"),
            ))
          }
          place(top + left, dx: hx - 0.8 * dot, dy: hy - 0.8 * dot,
            circle(radius: 0.8 * dot, fill: wound-red, stroke: white + 0.6pt))
        }
      }
      for (index, wound) in data.wounds.enumerate() {
        // Tous les points d'une blessure portent son numéro.
        for point in wound.points {
          let x = point.x * body-width
          let y = point.y * body-height
          place(top + left, dx: x - dot, dy: y - dot, circle(radius: dot, fill: wound-red, stroke: none))
          place(top + left, dx: x + dot + 1pt, dy: y - 2.2 * dot - 1pt,
            text(fill: wound-red, weight: "bold", size: 10pt, str(index + 1)))
        }
      }
    })
    grid(
      columns: (1fr, 1fr),
      align: center,
      text(fill: muted, size: 8pt, weight: "bold", tracking: 0.1em)[FACE],
      text(fill: muted, size: 8pt, weight: "bold", tracking: 0.1em)[DOS],
    )
  },
))

#subsection[Blessures]
#for (index, wound) in data.wounds.enumerate() {
  block(spacing: 0.55em)[
    Blessure #(index + 1)#if wound.description != "" [ — #text(weight: "bold", wound.description)]
  ]
}
// Toujours présente, en dernier et sans point sur le schéma : traces de la
// réanimation (défibrillateur, adrénaline).
#block(spacing: 0.55em)[
  #text(fill: luma(150), weight: "bold")[Blessures X — Brûlures légères défibrillateur. Injection d’adrénaline]
]

#subsection[Examen externe]
#fields(
  ("Au niveau des yeux", data.external.eyes),
  ("Au niveau narines et oreilles", data.external.nose_ears),
  ("Mobilité du cou", data.external.neck_mobility),
  ("Traces de lutte", data.external.struggle_marks),
  ("Traces sous les ongles", data.external.under_nails),
  ("Après analyse de la peau", data.external.skin),
)

#subsection[Prélèvement sanguin]
#fields(
  ("Groupe sanguin", data.blood.group),
  ("Toxicologie", data.blood.toxicology),
  ("Médicaments", data.blood.medication),
  ("Alcoolémie", data.blood.alcohol),
)

#subsection[Contrôles internes]
#fields(
  label-width: 6.4cm,
  ("Système cérébral (incision et trépanation)", data.systems.brain),
  ("Système respiratoire (incision au niveau poumons et trachée)", data.systems.respiratory),
  ("Système cardio-vasculaire (incision au niveau du cœur)", data.systems.cardiovascular),
  ("Système digestif (incision le long du thorax)", data.systems.digestive),
  ("Actes post-autopsie (thanatopraxie)", data.post_autopsy),
)

// --- Bilan -------------------------------------------------------------------

#section[Bilan autopsie]

#block(
  width: 100%,
  stroke: (left: 3pt + green),
  fill: green-soft,
  inset: (x: 12pt, y: 9pt),
  radius: (right: 4pt),
  [
    #text(fill: green, weight: "bold", size: 8.5pt, tracking: 0.08em)[CAUSE DU DÉCÈS] \
    #text(weight: "bold", size: 11.5pt, value(data.death_cause))
  ],
)

#if data.manner != "" or data.medical_error != "" {
  v(0.3em)
  if data.manner != "" { block(spacing: 0.6em)[• #data.manner] }
  if data.medical_error != "" { block(spacing: 0.6em)[• #data.medical_error] }
}

#subsection[Historique probable des évènements]
#block(spacing: 0.9em, value(data.events_history))

#if data.death_at != "" {
  block(above: 1.2em, below: 0.9em)[
    #text(weight: "bold")[Le patient est déclaré décédé, le #data.death_at.]
  ]
}

// Signature manuscrite et tampon, en bas à droite.
#v(1fr, weak: true)
#align(right, block(breakable: false, above: 1.5em, {
  set align(left)
  grid(
    columns: (auto, auto),
    column-gutter: 14pt,
    align: horizon,
    box(width: 6cm, {
      text(fill: muted, size: 9pt)[Le médecin légiste]
      v(-4pt)
      box(height: 2.2cm, width: 100%, align(horizon, text(font: "Kristi", size: 28pt, data.signature)))
      v(-8pt)
      line(length: 100%, stroke: 0.5pt + rule)
      v(-4pt)
      text(size: 9pt, value(data.examiner_name))
    }),
    image("stamp.png", width: 2.8cm),
  )
}))
