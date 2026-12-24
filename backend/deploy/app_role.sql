-- Run as a superuser, once per database, after the owner has run the migrations:
--   psql -U postgres -d worklog -f backend/deploy/app_role.sql
-- then, inside psql: \password worklog_app
-- The app then uses DATABASE_URL=...worklog_app... with RUN_MIGRATIONS=false and never holds the owner's password.
\set ON_ERROR_STOP on
BEGIN;
DO $$ BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'worklog_app') THEN
        CREATE ROLE worklog_app LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE;
    END IF;
END $$;
-- Tables added by later migrations belong to the owner of these ones.
SELECT tableowner AS owner FROM pg_tables WHERE schemaname = 'public' AND tablename = 'users' \gset
GRANT USAGE ON SCHEMA public TO worklog_app;
GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO worklog_app;
GRANT USAGE ON ALL SEQUENCES IN SCHEMA public TO worklog_app;
ALTER DEFAULT PRIVILEGES FOR ROLE :"owner" IN SCHEMA public GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO worklog_app;
ALTER DEFAULT PRIVILEGES FOR ROLE :"owner" IN SCHEMA public GRANT USAGE ON SEQUENCES TO worklog_app;
-- History the app only ever adds to. (A migration that adds such a table must revoke here too.)
REVOKE UPDATE, DELETE ON audit_log FROM worklog_app;
REVOKE DELETE ON report_versions, reports, users FROM worklog_app;
REVOKE INSERT, UPDATE, DELETE ON _sqlx_migrations FROM worklog_app;
COMMIT;
