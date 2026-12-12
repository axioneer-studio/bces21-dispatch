-- Date de la dernière « répa flotte » (flotte du Dispatch vidée), affichée dans l'en-tête de la flotte.
ALTER TABLE dispatch_state ADD COLUMN IF NOT EXISTS fleet_repaired_at TIMESTAMPTZ;
