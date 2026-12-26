UPDATE apps SET name = 'Accès', description = 'Réglage des droits' WHERE key = 'aegis';
UPDATE permissions SET label = 'Administrer les accès' WHERE name = 'aegis:admin';
UPDATE roles SET name = 'Administrateur des accès', description = 'Règle les droits de tout le monde' WHERE system = 'admin';
