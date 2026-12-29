DELETE FROM role_bindings WHERE role_id IN (SELECT id FROM roles WHERE system = 'admin');
DELETE FROM roles WHERE system = 'admin';
DELETE FROM permissions WHERE app <> 'entracte' AND (key = 'admin' OR key LIKE 'admin.%');
DELETE FROM apps a WHERE a.key IN ('aegis', 'regie', 'vigie', 'grenier', 'sentinelle')
    AND NOT EXISTS (SELECT 1 FROM permissions p WHERE p.app = a.key);
