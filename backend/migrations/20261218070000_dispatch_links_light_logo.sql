-- Logo des liens pour les thèmes clairs. `logo` sert aux thèmes sombres, et à
-- tous quand `logo_light` est NULL (même logo partout).
ALTER TABLE dispatch_links ADD COLUMN IF NOT EXISTS logo_light BYTEA;
