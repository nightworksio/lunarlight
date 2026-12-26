CREATE TABLE tags (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
-- A tag whose name holds what ends a statement.
INSERT INTO tags (id, name) VALUES (1, 'first; and only');
