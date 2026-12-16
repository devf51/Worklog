CREATE TABLE departments (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    name text NOT NULL UNIQUE,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE users (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    email text NOT NULL UNIQUE,
    name text NOT NULL,
    password_hash text NOT NULL,
    role text NOT NULL CHECK (role IN ('employee', 'hr')),
    manager_id uuid NULL REFERENCES users (id) CHECK (manager_id <> id),
    department_id uuid NULL REFERENCES departments (id) ON DELETE RESTRICT,
    must_change_password boolean NOT NULL DEFAULT true,
    active boolean NOT NULL DEFAULT true,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE sessions (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL REFERENCES users (id),
    token_hash text NOT NULL UNIQUE,
    expires_at timestamptz NOT NULL
);

CREATE TABLE login_failures (
    email text PRIMARY KEY,
    count integer NOT NULL,
    locked_until timestamptz NULL
);

CREATE TABLE reports (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    owner_id uuid NOT NULL REFERENCES users (id),
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE report_versions (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    report_id uuid NOT NULL REFERENCES reports (id),
    version_no integer NOT NULL,
    file_name text NOT NULL,
    file_bytes bytea NOT NULL,
    sha256 text NOT NULL,
    status text NOT NULL CHECK (status IN ('pending', 'confirmed', 'rejected', 'withdrawn')),
    uploaded_at timestamptz NOT NULL DEFAULT now(),
    reviewed_by uuid NULL REFERENCES users (id),
    reviewed_at timestamptz NULL,
    review_comment text NULL,
    UNIQUE (report_id, version_no)
);

CREATE TABLE audit_log (
    id bigserial PRIMARY KEY,
    at timestamptz NOT NULL DEFAULT now(),
    actor_id uuid NOT NULL,
    action text NOT NULL,
    version_id uuid NULL,
    detail jsonb NULL
);

CREATE INDEX report_versions_status_uploaded ON report_versions (status, uploaded_at);
CREATE INDEX report_versions_report_version ON report_versions (report_id, version_no DESC);

CREATE FUNCTION report_versions_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF OLD.status <> 'pending' THEN
        RAISE EXCEPTION 'report_versions row is frozen once status is %', OLD.status;
    END IF;
    IF (NEW.id, NEW.report_id, NEW.version_no, NEW.file_name, NEW.file_bytes, NEW.sha256, NEW.uploaded_at)
       IS DISTINCT FROM
       (OLD.id, OLD.report_id, OLD.version_no, OLD.file_name, OLD.file_bytes, OLD.sha256, OLD.uploaded_at) THEN
        RAISE EXCEPTION 'only status, reviewed_by, reviewed_at, review_comment may change';
    END IF;
    RETURN NEW;
END $$;

CREATE TRIGGER report_versions_guard BEFORE UPDATE ON report_versions
    FOR EACH ROW EXECUTE FUNCTION report_versions_guard();

CREATE FUNCTION forbid_change() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION '% on % is not allowed', TG_OP, TG_TABLE_NAME;
END $$;

CREATE TRIGGER report_versions_no_delete BEFORE DELETE ON report_versions
    FOR EACH ROW EXECUTE FUNCTION forbid_change();
CREATE TRIGGER audit_log_append_only BEFORE UPDATE OR DELETE ON audit_log
    FOR EACH ROW EXECUTE FUNCTION forbid_change();
