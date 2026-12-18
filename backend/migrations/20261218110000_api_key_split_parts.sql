-- Les parties des clés API sont découpées plus finement : chaque clé garde ce
-- qu'elle lisait. Les catégories entières et « tout » ne changent pas.
WITH split (old, new) AS (VALUES
    ('dispatch.tuiles', ARRAY['dispatch.tuiles', 'dispatch.ordre', 'dispatch.inter', 'dispatch.salles', 'dispatch.emojis', 'dispatch.alertes']::text[]),
    ('dispatch.radios', ARRAY['dispatch.radios', 'dispatch.porteurs']::text[]),
    ('dispatch.etat', ARRAY['dispatch.hopital', 'dispatch.lses', 'dispatch.lses-centrale', 'dispatch.safd']::text[]),
    ('dispatch.frequences', ARRAY['dispatch.freq-bces', 'dispatch.freq-commune', 'dispatch.codes', 'dispatch.limites']::text[]),
    ('dispatch.flotte', ARRAY['dispatch.flotte', 'dispatch.vehicules', 'dispatch.places', 'dispatch.repa', 'dispatch.reparateurs']::text[]),
    ('dispatch.liens', ARRAY['dispatch.liens', 'dispatch.logos']::text[]),
    ('service.presence', ARRAY['service.nombre', 'service.centrale', 'service.interventions', 'service.hopital', 'service.astreinte', 'service.astreinte-fin', 'service.conges', 'service.ipt', 'service.pause']::text[]),
    ('service.comptes', ARRAY['service.actifs', 'service.discord', 'service.telephones', 'service.competences', 'service.photos']::text[]),
    ('service.jeux', ARRAY[]::text[]),
    ('hopital.chambres', ARRAY['hopital.chambres', 'hopital.patients', 'hopital.placeurs', 'hopital.accidents', 'hopital.motifs', 'hopital.arrivees', 'hopital.soins', 'hopital.police']::text[]),
    ('hopital.morgue', ARRAY['hopital.morgue', 'hopital.morgue-groupes', 'hopital.deces', 'hopital.cid', 'hopital.contacts', 'hopital.corps', 'hopital.partage', 'hopital.autopsies', 'hopital.legistes']::text[]),
    ('hopital.autopsies', ARRAY['hopital.rapport', 'hopital.rapport-corps', 'hopital.rapport-plaies', 'hopital.rapport-sang', 'hopital.rapport-organes', 'hopital.rapport-conclusion']::text[]),
    ('crise.blesses', ARRAY['crise.blesses', 'crise.etat', 'crise.blessures', 'crise.rapatriement', 'crise.medecins', 'crise.soins', 'crise.lits', 'crise.groupes']::text[]),
    ('crise.equipe', ARRAY['crise.primo', 'crise.renforts', 'crise.employes']::text[]),
    ('crise.zip', ARRAY['crise.zip', 'crise.encours']::text[]),
    ('agenda.evenements', ARRAY['agenda.evenements', 'agenda.anniversaires', 'agenda.employes']::text[]),
    ('documents.liste', ARRAY['documents.dossiers', 'documents.droits', 'documents.fichiers']::text[]),
    ('documents.contenu', ARRAY['documents.contenu', 'documents.zip', 'documents.recherche']::text[]),
    ('stock.produits', ARRAY['stock.produits', 'stock.quantites', 'stock.prix', 'stock.entreprises', 'stock.emplacements', 'stock.retard']::text[]),
    ('stock.sang', ARRAY['stock.sang', 'stock.sang-reglages', 'stock.sang-destructions']::text[]),
    ('stock.flotte', ARRAY['stock.repas', 'stock.vehicules']::text[]),
    ('formation.poles', ARRAY['formation.poles', 'formation.specialites', 'formation.membres', 'formation.telephones', 'formation.competences', 'formation.droits']::text[]),
    ('formation.internes', ARRAY['formation.internes', 'formation.residents', 'formation.termines', 'formation.formateurs', 'formation.modules', 'formation.questions', 'formation.criteres', 'formation.criteres-residents', 'formation.grades', 'formation.seuils']::text[]),
    ('rh.employes', ARRAY['rh.noms', 'rh.telephones', 'rh.emails', 'rh.naissances', 'rh.genres', 'rh.arrivees', 'rh.grades-employes', 'rh.droits', 'rh.competences', 'rh.diplomes', 'rh.bateau', 'rh.helico', 'rh.astreintes', 'rh.comptes-employes']::text[]),
    ('rh.profils', ARRAY['rh.noms', 'rh.telephones', 'rh.naissances', 'rh.grades-employes', 'rh.competences', 'rh.astreintes', 'rh.formations', 'rh.photos', 'rh.messages']::text[]),
    ('direction.grades', ARRAY['direction.grades', 'direction.droits', 'direction.effectifs']::text[]),
    ('direction.radios', ARRAY['direction.radios', 'direction.porteurs']::text[]),
    ('direction.frequences', ARRAY['direction.freq-bces', 'direction.freq-commune']::text[]),
    ('administration.comptes', ARRAY['administration.comptes', 'administration.comptes-roles', 'administration.comptes-admins', 'administration.inscriptions']::text[]),
    ('administration.roles', ARRAY['administration.roles', 'administration.droits']::text[]),
    ('administration.statuts', ARRAY['administration.statuts', 'administration.ordre']::text[]),
    ('administration.vehicules', ARRAY['administration.vehicules', 'administration.places']::text[]),
    ('administration.reglages', ARRAY['administration.ouverture', 'administration.alertes', 'administration.tempete']::text[]),
    ('administration.sheets', ARRAY['administration.sheets', 'administration.sheet-sang']::text[]),
    ('logs.interventions', ARRAY['logs.interventions', 'logs.centrale', 'logs.hopital']::text[]),
    ('logs.activite', ARRAY['logs.radios', 'logs.note', 'logs.flotte', 'logs.patients', 'logs.crise', 'logs.documents', 'logs.stock', 'logs.poles', 'logs.formation', 'logs.rh', 'logs.direction', 'logs.administration', 'logs.calendriers']::text[])
)
UPDATE api_keys SET scopes = (
    SELECT COALESCE(jsonb_agg(DISTINCT part.key), '[]'::jsonb)
    FROM jsonb_array_elements_text(api_keys.scopes) AS chosen (key)
    LEFT JOIN split ON split.old = chosen.key
    CROSS JOIN LATERAL unnest(COALESCE(split.new, ARRAY[chosen.key])) AS part (key)
);
