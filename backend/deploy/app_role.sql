-- Run once per database as its owner, after the first migration run:  psql -d worklog -f deploy/app_role.sql
-- then `\password worklog_app`. The app then uses DATABASE_URL=...worklog_app... and keeps the owner only in
-- MIGRATION_DATABASE_URL, so a compromised app cannot drop triggers or rewrite evidence and audit history.
DO $$ BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'worklog_app') THEN
        CREATE ROLE worklog_app LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE;
    END IF;
END $$;
GRANT USAGE ON SCHEMA public TO worklog_app;
GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO worklog_app;
GRANT USAGE ON ALL SEQUENCES IN SCHEMA public TO worklog_app;
ALTER DEFAULT PRIVILEGES IN SCHEMA public GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO worklog_app;
ALTER DEFAULT PRIVILEGES IN SCHEMA public GRANT USAGE ON SEQUENCES TO worklog_app;
REVOKE UPDATE, DELETE ON audit_log FROM worklog_app;
REVOKE DELETE ON report_versions FROM worklog_app;
REVOKE ALL ON _sqlx_migrations FROM worklog_app;
