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

-- Checked against stored rows too: an over-long one stops the migration here instead of failing later updates.
ALTER TABLE report_versions ADD CONSTRAINT report_versions_file_name_length CHECK (char_length(file_name) <= 255);
ALTER TABLE users ADD CONSTRAINT users_name_length CHECK (char_length(name) <= 200);
ALTER TABLE users ADD CONSTRAINT users_email_length CHECK (char_length(email) <= 254);
ALTER TABLE departments ADD CONSTRAINT departments_name_length CHECK (char_length(name) <= 200);

-- Row triggers do not fire on TRUNCATE.
CREATE TRIGGER audit_log_no_truncate BEFORE TRUNCATE ON audit_log
    FOR EACH STATEMENT EXECUTE FUNCTION forbid_change();
CREATE TRIGGER report_versions_no_truncate BEFORE TRUNCATE ON report_versions
    FOR EACH STATEMENT EXECUTE FUNCTION forbid_change();

-- A report never changes hands or disappears. (UPDATE privilege stays: SELECT ... FOR UPDATE needs it.)
CREATE TRIGGER reports_frozen BEFORE UPDATE OR DELETE ON reports
    FOR EACH ROW EXECUTE FUNCTION forbid_change();
