-- Downloads read file_bytes in chunks; an uncompressed value lets substring() fetch only the chunk asked for.
-- Applies to files stored from now on.
ALTER TABLE report_versions ALTER COLUMN file_bytes SET STORAGE EXTERNAL;
