-- Centrale du LSES lue dans le Google Sheet (cellule réglable, C6 par défaut),
-- affichée dans l'en-tête du Dispatch quand le LSES est ouvert ou de nuit.
-- Migration additive et idempotente.

ALTER TABLE dispatch_state ADD COLUMN IF NOT EXISTS lses_central VARCHAR(255) NOT NULL DEFAULT '';
