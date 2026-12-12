-- Dossiers de la page Documents : les personnes qui voient le dossier (grade,
-- rôle ou pôle coché, ou tout le monde s'il est ouvert) peuvent en modifier le
-- contenu (ajouter, renommer, déplacer, supprimer). Désactivé par défaut.
ALTER TABLE document_folders ADD COLUMN IF NOT EXISTS members_can_edit BOOLEAN NOT NULL DEFAULT FALSE;
