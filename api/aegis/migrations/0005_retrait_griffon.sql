UPDATE permissions SET obsolete_at = now() WHERE app = 'griffon' AND obsolete_at IS NULL;
DELETE FROM access_requests WHERE permission LIKE 'griffon:%';
