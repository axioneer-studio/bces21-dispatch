-- Heure à laquelle le blessé a été coché « Soigné » : la durée de la crise
-- s'arrête quand tous les blessés le sont. Les blessés déjà soignés prennent
-- leur dernière modification.
ALTER TABLE crisis_victims ADD COLUMN IF NOT EXISTS cared_at TIMESTAMPTZ;
UPDATE crisis_victims SET cared_at = updated_at WHERE care_done AND cared_at IS NULL;
