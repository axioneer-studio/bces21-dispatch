-- Commande : le stock n'est plus modifié à la commande, mais en un clic une
-- fois livrée (articles reçus ajoutés, poches périmées détruites retirées).
ALTER TABLE stock_company_orders ADD COLUMN IF NOT EXISTS applied_at TIMESTAMPTZ;
ALTER TABLE stock_company_orders ADD COLUMN IF NOT EXISTS applied_by TEXT;

-- Commandes existantes : leur effet (poches détruites) a déjà eu lieu.
UPDATE stock_company_orders SET applied_at = created_at, applied_by = ''
WHERE applied_at IS NULL;
