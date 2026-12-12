-- Le dossier des rapports d'autopsie déjà en place : ceux qui le voient
-- (légistes, Direction…) peuvent en modifier le contenu, comme pour un
-- dossier créé par la génération d'un rapport.
UPDATE document_folders SET members_can_edit = TRUE
WHERE id = (
    SELECT value::INTEGER FROM application_settings
    WHERE key = 'autopsy_reports_folder_id' AND value ~ '^[0-9]+$'
);
