-- Every foreign key is searched by the app (and checked on delete) and needs its own index.
CREATE INDEX reports_owner ON reports (owner_id);
CREATE INDEX users_manager ON users (manager_id);
CREATE INDEX users_department ON users (department_id);
CREATE INDEX sessions_user ON sessions (user_id);
CREATE INDEX report_versions_reviewer ON report_versions (reviewed_by);
CREATE INDEX users_email_lower ON users (lower(email));
-- UNIQUE (report_id, version_no) already covers this one.
DROP INDEX report_versions_report_version;

CREATE UNIQUE INDEX report_versions_one_pending ON report_versions (report_id) WHERE status = 'pending';

-- NOT VALID: binds new and changed rows without failing on anything stored earlier.
ALTER TABLE report_versions ADD CONSTRAINT report_versions_file_name_length CHECK (char_length(file_name) <= 255) NOT VALID;
ALTER TABLE users ADD CONSTRAINT users_name_length CHECK (char_length(name) <= 200) NOT VALID;
ALTER TABLE users ADD CONSTRAINT users_email_length CHECK (char_length(email) <= 254) NOT VALID;
ALTER TABLE departments ADD CONSTRAINT departments_name_length CHECK (char_length(name) <= 200) NOT VALID;

-- Row triggers do not fire on TRUNCATE.
CREATE TRIGGER audit_log_no_truncate BEFORE TRUNCATE ON audit_log
    FOR EACH STATEMENT EXECUTE FUNCTION forbid_change();
CREATE TRIGGER report_versions_no_truncate BEFORE TRUNCATE ON report_versions
    FOR EACH STATEMENT EXECUTE FUNCTION forbid_change();
