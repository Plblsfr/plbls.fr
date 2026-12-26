UPDATE badges SET description = replace(replace(description, 'd''Estompe', 'de Plbls'), 'Estompe', 'Plbls')
WHERE description IN ('A participé à la création d''Estompe', 'A testé Estompe avant son ouverture', 'A contribué à améliorer Estompe');
