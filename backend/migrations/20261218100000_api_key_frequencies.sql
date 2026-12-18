-- L'accès « Statuts & fréquences » est séparé en deux : les clés qui l'avaient
-- gardent les deux.
UPDATE api_keys SET scopes = scopes || '["dispatch.frequences"]'::jsonb
WHERE scopes ? 'dispatch.etat' AND NOT scopes ? 'dispatch.frequences';
