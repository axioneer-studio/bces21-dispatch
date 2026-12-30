-- Couleurs d'un grade pour les daltoniens, réglées à la main dans Direction.
-- NULL : couleur calculée par le site à partir de `color`.
ALTER TABLE grades ADD COLUMN IF NOT EXISTS color_protanopia VARCHAR(7);
ALTER TABLE grades ADD COLUMN IF NOT EXISTS color_deuteranopia VARCHAR(7);
ALTER TABLE grades ADD COLUMN IF NOT EXISTS color_tritanopia VARCHAR(7);
